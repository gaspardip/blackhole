use super::ava_contexts::contexts;
use super::no_skipped_tests::stopped;
use super::test_context::{callback_kind, parameters, test_file_path};
use super::values::site;
use crate::engine::{self, DiffCtx, DiffFindings, Family, Finding, Gate, Rule, Run};
use crate::git::{Batch, Tree};
use crate::packs::boundary;
use oxc::{span::SourceType, syntax::node::NodeId};
use std::{
    collections::{BTreeSet, HashSet},
    io,
};

pub(crate) const RULE: Rule = Rule {
    id: "ts/no-test-removal",
    family: Family::Tests,
    gate: Gate::Blocking,
    provenance: "Agents delete failing tests or their assertions and report green.",
    fix: "Put the test back where it runs, with the condition its skip had, the helpers it called and no condition or `try` that can switch its assertions off, and make it pass. If the behaviour it covered is gone on purpose, or a test moved between files, a person approves the removal.",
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

pub(crate) fn holds_a_case(path: &str, kind: SourceType, bytes: &[u8]) -> io::Result<bool> {
    engine::parser_thread(|| {
        engine::test_counts(path, bytes, kind, |ts| {
            !super::no_assertionless_tests::inventory(ts)
                .cases
                .is_empty()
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
        let (parsed, diagnostics) = engine::parser_thread(|| {
            let count = |ts: &engine::TsCtx<'_>, known: Option<&HashSet<u64>>| {
                (Counts::read(ts, known), boundary::runtime_specifiers(ts))
            };
            let base = before
                .as_deref()
                .map(|bytes| engine::test_counts(old, bytes, kind, |ts| count(ts, None)).0);
            let (head, diagnostics) = engine::test_counts(new, &after, resolved, |ts| {
                base.as_ref().map_or_else(Default::default, |(before, _)| {
                    count(ts, Some(&before.conditions))
                })
            });
            (base.map(|base| (base, head)), diagnostics)
        })?
        .map_err(|_| panicked(new))?;
        if let Some(((base_counts, base_imports), (head_counts, head_imports))) = parsed {
            let mut notes = compare(&base_counts, &head_counts);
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

#[derive(Default)]
struct Counts {
    cases: usize,
    running: usize,
    skips: usize,
    conditions: HashSet<u64>,
    sometimes: usize,
    assertions: usize,
    steady: usize,
    calls: usize,
}

impl Counts {
    // `known` holds the conditions of the base's skips, where this is the head.
    fn read(ctx: &engine::TsCtx<'_>, known: Option<&HashSet<u64>>) -> Self {
        let inventory = super::no_assertionless_tests::inventory(ctx);
        let mut cases = inventory.cases.clone();
        let mut skips = engine::Findings::default();
        let stops = super::no_skipped_tests::report(ctx, &mut skips);
        let under = super::skip_conditions::conditions(ctx, &stops);
        let conditions = under.iter().flatten().copied().collect::<HashSet<_>>();
        let known = known.unwrap_or(&conditions);
        let changed = |condition: &Option<u64>| condition.is_none_or(|c| !known.contains(&c));
        let always = stops.iter().zip(&under).filter(|(_, c)| changed(c));
        let always = stopped(ctx, always.map(|(stop, _)| stop));
        let skipped = stopped(ctx, stops.iter());
        let assertions = inventory.assertions();
        let unreached = super::unreached::unreached(ctx);
        let conditional = super::unreached::conditional(ctx);
        let picked = ctx
            .counted(stops.iter())
            .filter(|stop| stop.picked_case(ctx));
        let picked = picked.map(|stop| stop.skip.0);
        cases.extend(picked.filter(|id| !unreached[id.index()]));
        let running = |skipped: &HashSet<NodeId>| {
            let stopped = |id: NodeId| skipped.contains(&id) || unreached[id.index()];
            let times = contexts(ctx).running(ctx, stopped, &cases);
            times.iter().flatten().count()
        };
        let steady = contexts(ctx).running(ctx, |id| conditional[id.index()] > 0, &assertions);
        let reached = assertions.iter().zip(&steady);
        let reached = reached.filter_map(|(&id, &times)| Some((id, times?)));
        let mut asserting = HashSet::new();
        for (id, _) in reached.clone() {
            let around = ctx.ancestors(id);
            for function in around.filter(|node| parameters(node.kind()).is_some()) {
                if !asserting.insert(function.id()) {
                    break;
                }
            }
        }
        // `expectOk(...)` is an assertion, and so is what the file's own `expectOk` runs.
        let helper = |id: NodeId| {
            site(ctx, ctx.semantic.nodes().kind(id))
                .and_then(|site| callback_kind(ctx, site.call.callee))
                .is_some_and(|function| asserting.contains(&function.node_id()))
        };
        let calls = reached.filter(|&(id, _)| !helper(id));
        let calls = calls.fold(0, |sum: usize, (_, times)| sum.saturating_add(times));
        Self {
            cases: cases.len(),
            running: running(&skipped),
            sometimes: running(&always),
            conditions,
            skips: skips.count(),
            steady: steady.iter().flatten().count(),
            calls,
            assertions: assertions.len(),
        }
    }
}

fn compare(before: &Counts, after: &Counts) -> Vec<String> {
    // A removed test has its own note, and each further skip is a finding of ts/no-skipped-tests.
    let explained =
        before.cases.saturating_sub(after.cases) + after.skips.saturating_sub(before.skips);
    [
        ("test cases", before.cases, after.cases, 0),
        (
            "tests outside a skip",
            before.running,
            after.running,
            explained,
        ),
        (
            "tests outside a plain or changed skip",
            before.sometimes,
            after.sometimes,
            explained.max(before.running.saturating_sub(after.running)),
        ),
        ("assertions", before.assertions, after.assertions, 0),
        (
            "assertions that always run",
            before.steady,
            after.steady,
            before.assertions.saturating_sub(after.assertions),
        ),
        (
            "assertions per call of their helper",
            before.calls,
            after.calls,
            before.steady.saturating_sub(after.steady),
        ),
    ]
    .into_iter()
    .filter(|&(_, from, to, explained)| to.saturating_add(explained) < from)
    .map(|(label, from, to, _)| format!("{label} {from} -> {to}"))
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
