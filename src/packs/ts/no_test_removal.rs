use super::test_context::test_file_path;
use crate::engine::{self, DiffCtx, DiffFindings, Family, Finding, Gate, Rule, Run};
use crate::git::{Batch, Tree};
use crate::packs::boundary;
use oxc::span::SourceType;
use std::{collections::BTreeSet, io};

pub(crate) const RULE: Rule = Rule {
    id: "ts/no-test-removal",
    family: Family::Tests,
    gate: Gate::Blocking,
    provenance: "Agents delete failing tests or their assertions and report green.",
    fix: "Put the test back and make it pass. If the behaviour it covered is gone on purpose, or a test moved between files, a person approves the removal.",
    run: Run::Diff(check),
};

fn finding(path: &str, note: String) -> Finding {
    Finding {
        rule: RULE.id,
        gate: RULE.gate,
        path: path.to_owned(),
        line: 1,
        col: 1,
        note: Some(note),
    }
}

pub(crate) fn holds_a_case(path: &str, bytes: &[u8]) -> io::Result<bool> {
    let Some(kind) = engine::source_type(path) else {
        return Ok(false);
    };
    engine::parser_thread(|| {
        engine::test_counts(path, bytes, kind, |ts| {
            super::no_assertionless_tests::inventory(ts).counts().0 > 0
        })
        .0
    })?
    .map_err(|_| panicked(path))
}

fn panicked(path: &str) -> io::Error {
    io::Error::other(format!("Parser panicked while counting tests in {path:?}"))
}

fn check(ctx: &mut DiffCtx<'_>, findings: &mut DiffFindings) -> io::Result<()> {
    for old in ctx
        .base
        .paths()
        .filter(|p| test_file_path(p) && !ctx.base_excludes.is_match(p))
    {
        let new = ctx.renames.get(old).copied().unwrap_or(old);
        let old_kind = engine::source_type(old);
        let new_kind = engine::source_type(new);
        let diagnose = old != new && old_kind.is_some() && new_kind.is_none();
        if ctx.approved && !diagnose {
            continue;
        }
        let before = if ctx.approved {
            None
        } else {
            ctx.base.historical_blob(old, ctx.batch)?
        };
        if before.is_none() && !diagnose {
            continue;
        }
        let after = if ctx.head_excludes.is_match(new) {
            None
        } else {
            ctx.head.blob(new, ctx.batch)?
        };
        let Some(after) = after else {
            if before.is_some() {
                findings.removals.push(finding(old, "deleted".into()));
            }
            continue;
        };
        let Some(kind) = old_kind else { continue };
        let resolved = new_kind.unwrap_or(kind);
        // Relative imports resolve against the test's folder, so a move can change what they load.
        let moved =
            old.rsplit_once('/').map(|(dir, _)| dir) != new.rsplit_once('/').map(|(dir, _)| dir);
        let changed = before.is_some_and(|id| id != after || kind != resolved || moved);
        if !changed && !diagnose {
            continue;
        }
        let before = before
            .filter(|_| changed)
            .map(|id| ctx.batch.read(id))
            .transpose()?;
        let after = ctx.batch.read(after)?;
        let count = |ts: &engine::TsCtx<'_>| {
            (
                super::no_assertionless_tests::inventory(ts).counts(),
                boundary::runtime_specifiers(ts),
            )
        };
        let (parsed, diagnostics) = engine::parser_thread(|| {
            let (head, diagnostics) = engine::test_counts(new, &after, resolved, |ts| {
                before.as_ref().map(|_| count(ts)).unwrap_or_default()
            });
            let base = before
                .as_deref()
                .map(|bytes| engine::test_counts(old, bytes, kind, count).0);
            (base.map(|base| (base, head)), diagnostics)
        })?
        .map_err(|_| panicked(new))?;
        if let Some(((base_counts, base_imports), (head_counts, head_imports))) = parsed {
            let mut notes = compare(base_counts, head_counts);
            let kept = subjects(ctx.head, new, resolved, &head_imports, ctx.batch)?;
            for subject in subjects(ctx.base, old, kind, &base_imports, ctx.batch)? {
                let moved = ctx
                    .renames
                    .get(subject.as_str())
                    .copied()
                    .unwrap_or(&subject);
                if !kept.contains(moved) && ctx.head.historical_blob(moved, ctx.batch)?.is_some() {
                    notes.push(format!("stops importing {moved}"));
                }
            }
            if !notes.is_empty() {
                findings.removals.push(finding(new, notes.join(", ")));
            }
        }
        if diagnose {
            findings.diagnostics.extend(diagnostics);
        }
    }
    Ok(())
}

fn compare(
    (cases_before, assertions_before): (usize, usize),
    (cases_after, assertions_after): (usize, usize),
) -> Vec<String> {
    [
        ("test cases", cases_before, cases_after),
        ("assertions", assertions_before, assertions_after),
    ]
    .into_iter()
    .filter(|&(_, from, to)| to < from)
    .map(|(label, from, to)| format!("{label} {from} -> {to}"))
    .collect()
}

/// Vite's default `resolve.extensions`, which Vitest applies to JavaScript tests.
const VITE_EXTENSIONS: &[&str] = &[".mjs", ".js", ".mts", ".ts", ".jsx", ".tsx", ".json"];
/// The extensions Node's `require` tries in a JavaScript test, in its order.
const NODE_EXTENSIONS: &[&str] = &[".js", ".json", ".node"];

/// Non-test files in `tree` that the relative specifiers of the test at `path` load.
fn subjects(
    tree: &Tree,
    path: &str,
    kind: SourceType,
    specifiers: &[(String, bool)],
    batch: &mut Batch,
) -> io::Result<BTreeSet<String>> {
    let mut found = BTreeSet::new();
    for (specifier, required) in specifiers.iter().filter(|(s, _)| boundary::relative(s)) {
        // Only TypeScript reads `./x.js` as `./x.ts`; a JavaScript test resolves the way Vite or Node does.
        let (extensions, alias_table) = match (kind.is_typescript(), required) {
            (true, _) => (boundary::TS_EXTENSIONS, boundary::TS_ALIASES),
            (false, true) => (NODE_EXTENSIONS, &[][..]),
            (false, false) => (VITE_EXTENSIONS, &[][..]),
        };
        let target = boundary::unresolved(path, specifier);
        // Bundlers add the extension or `/index`.
        let aliased = alias_table.iter().find_map(|(ext, readings)| {
            let stem = target.strip_suffix(ext)?;
            Some(readings.iter().map(move |r| format!("{stem}{r}")))
        });
        let candidates = aliased
            .into_iter()
            .flatten()
            .chain(std::iter::once(target.to_string()))
            .chain(extensions.iter().map(|e| format!("{target}{e}")))
            .chain(extensions.iter().map(|e| format!("{target}/index{e}")));
        for candidate in candidates {
            if tree.historical_blob(&candidate, batch)?.is_some() {
                if !test_file_path(&candidate) {
                    found.insert(candidate);
                }
                break;
            }
        }
    }
    Ok(found)
}
