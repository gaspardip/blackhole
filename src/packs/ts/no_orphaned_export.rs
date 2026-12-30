use crate::{
    config::judged,
    engine::{self, DiffCtx, DiffFindings, Family, Gate, Rule, Run, TsCtx, decode, source_type},
    packs::boundary::{relative, unresolved},
};
use oxc::{
    ast::AstKind,
    syntax::{
        identifier::is_identifier_part,
        module_record::{ExportExportName, ExportImportName, ExportLocalName, ImportImportName},
    },
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    io,
};

pub(crate) const RULE: Rule = Rule {
    id: "ts/no-orphaned-export",
    family: Family::Slop,
    gate: Gate::Blocking,
    provenance: "Diff framing from deslop-please (MIT); unused exports there are a snapshot check.",
    fix: "Delete the export, or drop only `export` when other code in its file still uses it. If it has to stay without a user, a person approves the head.",
    run: Run::Diff(check),
};

/// A name that the file `by` took from another module and no longer holds.
struct Dropped<'a> {
    name: String,
    by: &'a str,
    specifier: String,
}

/// An export that may have lost its last user, by name.
type Orphans<'n, 'a> = BTreeMap<&'n str, Orphan<'a>>;

struct Orphan<'a> {
    file: &'a str,
    id: &'a str,
    at: usize,
    by: &'a str,
}

fn check(ctx: &mut DiffCtx<'_>, findings: &mut DiffFindings) -> io::Result<()> {
    if ctx.approved {
        return Ok(());
    }
    let dropped = dropped(ctx)?;
    let mut orphans = orphans(&dropped, ctx)?;
    drop_used(&mut orphans, ctx)?;
    for Orphan { file, id, at, by } in orphans.into_values() {
        let note = format!("last imported in {by}");
        let bytes = ctx.batch.read(id)?;
        engine::locate(&RULE, file, &bytes, at, note, &mut findings.diagnostics);
    }
    Ok(())
}

fn inspect<T: Send>(
    path: &str,
    bytes: &[u8],
    inspect: impl FnOnce(&TsCtx<'_>) -> T + Send,
) -> io::Result<Option<T>> {
    let Some(kind) = source_type(path) else {
        return Ok(None);
    };
    let parsed = engine::parser_thread(|| engine::parse_module(path, bytes, kind, inspect))?;
    Ok(parsed.ok().and_then(Result::ok).map(|(read, _)| read))
}

fn holds(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        !text[..at].ends_with(is_identifier_part)
            && !text[at + word.len()..].starts_with(is_identifier_part)
    })
}

fn dropped<'a>(ctx: &mut DiffCtx<'a>) -> io::Result<Vec<Dropped<'a>>> {
    let mut dropped = Vec::new();
    for change in ctx.changes {
        let by = change.old().unwrap_or(&change.path);
        if source_type(by).is_none() {
            continue;
        }
        let Some(id) = ctx.base.historical_blob(by, ctx.batch)? else {
            continue;
        };
        let Some(taken) = inspect(by, &ctx.batch.read(id)?, taken)? else {
            continue;
        };
        let after = match ctx.head.historical_blob(&change.path, ctx.batch)? {
            Some(id) => decode(&ctx.batch.read(id)?).0,
            None => String::new(),
        };
        for (name, specifier) in taken {
            if !holds(&after, &name) {
                dropped.push(Dropped {
                    name,
                    by,
                    specifier,
                });
            }
        }
    }
    Ok(dropped)
}

/// What the file imports or re-exports by name, with the specifier it comes from.
fn taken(ts: &TsCtx<'_>) -> Vec<(String, String)> {
    let imports = ts.module_record.import_entries.iter();
    let imports = imports.filter_map(|entry| match &entry.import_name {
        ImportImportName::Name(name) => Some((name.name, entry.module_request.name)),
        _ => None,
    });
    let exports = ts.module_record.indirect_export_entries.iter();
    let exports = exports.filter_map(|entry| match (&entry.import_name, &entry.module_request) {
        (ExportImportName::Name(name), Some(module)) => Some((name.name, module.name)),
        _ => None,
    });
    imports
        .chain(exports)
        .filter(|(name, _)| name != "default")
        .map(|(name, module)| (name.to_string(), module.to_string()))
        .collect()
}

/// The exports of the head that a dropped name stood for.
fn orphans<'n, 'a>(
    dropped: &'n [Dropped<'a>],
    ctx: &mut DiffCtx<'a>,
) -> io::Result<Orphans<'n, 'a>> {
    let renames = ctx.renames.iter().map(|(&old, &new)| (new, old));
    let before = renames.collect::<HashMap<_, _>>();
    let mut orphans = Orphans::new();
    for (file, id) in ctx.head.files() {
        let before = before.get(file).unwrap_or(&file);
        let users = dropped.iter();
        let users = users.filter(|user| points(&user.specifier, user.by, before));
        let users = users.collect::<Vec<_>>();
        if users.is_empty()
            || stem(file) == "index"
            || !judged(ctx.head_excludes, file)
            || published(file, ctx)?
        {
            continue;
        }
        let found = inspect(file, &ctx.batch.read(id)?, |ts| {
            let found = users.into_iter();
            let found = found.filter_map(|user| Some((user, export(ts, &user.name)?)));
            found.collect::<Vec<_>>()
        })?;
        for (Dropped { name, by, .. }, at) in found.unwrap_or_default() {
            orphans.insert(name, Orphan { file, id, at, by });
        }
    }
    Ok(orphans)
}

/// Drops the orphans whose name another file of the head holds, or whose file another file points at.
fn drop_used(orphans: &mut Orphans<'_, '_>, ctx: &mut DiffCtx<'_>) -> io::Result<()> {
    for (path, id) in ctx.head.files() {
        if orphans.is_empty() {
            return Ok(());
        }
        let text = decode(&ctx.batch.read(id)?).0;
        orphans.retain(|name, orphan| holds(&text, name) == (orphan.file == path));
    }
    for (path, id) in ctx.head.files() {
        let bytes = ctx.batch.read(id)?;
        let text = decode(&bytes).0;
        let named = |text: &str, file: &str| {
            file != path
                && text.contains(stem(file))
                && runs(text).any(|run| points(run, path, file))
        };
        if !orphans.values().any(|orphan| named(&text, orphan.file)) {
            continue;
        }
        let rest = if ctx.head_excludes.is_match(path) {
            None
        } else {
            inspect(path, &bytes, rest)?
        };
        let text = rest.unwrap_or(text);
        orphans.retain(|_, orphan| !named(&text, orphan.file));
    }
    Ok(())
}

/// Where the file exports `name`, unless that is a type the file mentions again.
fn export(ts: &TsCtx<'_>, name: &str) -> Option<usize> {
    let mut entries = ts.module_record.local_export_entries.iter();
    let (exported, local) =
        entries.find_map(|entry| match (&entry.export_name, &entry.local_name) {
            (ExportExportName::Name(exported), ExportLocalName::Name(local)) => {
                (exported.name == name).then_some((exported, local))
            }
            _ => None,
        })?;
    let scoping = ts.semantic.scoping();
    let symbol = scoping.get_root_binding(local.name.into());
    let mentioned = symbol.is_some_and(|symbol| {
        let mut references = scoping.get_resolved_references(symbol);
        !scoping.symbol_flags(symbol).is_value()
            && references.any(|reference| {
                let parent = ts.semantic.nodes().parent_kind(reference.node_id());
                !matches!(parent, AstKind::ExportSpecifier(_))
            })
    });
    (!mentioned).then_some(exported.span.start as usize)
}

/// The file's text without the specifiers that take only named or default members, which say what they use.
fn rest(ts: &TsCtx<'_>) -> String {
    let mut cuts = BTreeMap::new();
    for entry in &ts.module_record.indirect_export_entries {
        if let (ExportImportName::Name(_), Some(module)) =
            (&entry.import_name, &entry.module_request)
        {
            cuts.insert(module.span.start, module.span.end);
        }
    }
    for entry in &ts.module_record.import_entries {
        let span = entry.module_request.span;
        if entry.import_name.is_namespace_object() {
            cuts.remove(&span.start);
        } else {
            cuts.insert(span.start, span.end);
        }
    }
    let mut text = ts.text.to_owned();
    for (start, end) in cuts.into_iter().rev() {
        text.replace_range(start as usize..end as usize, " ");
    }
    text
}

fn runs(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || "\"'`()<>,;|=".contains(c))
}

fn bare(path: &str) -> &str {
    match path.rsplit_once('.') {
        Some((stem, extension)) if super::script_extension(extension) => stem,
        _ => path,
    }
}

fn stem(path: &str) -> &str {
    bare(path.rsplit('/').next().unwrap_or(path))
}

/// A run of text without a query or closing punctuation.
fn trimmed(run: &str) -> &str {
    let run = run.split_once('?').map_or(run, |(path, _)| path);
    run.trim_end_matches(['.', ':', '!', '\\'])
}

/// A run of text as a path: trimmed, without a script extension.
fn clean(run: &str) -> &str {
    bare(trimmed(run))
}

fn names(run: &str, file: &str) -> bool {
    let name = stem(clean(run));
    let name = name.strip_suffix(".d").unwrap_or(name);
    name.strip_prefix(['#', '~', '@']).unwrap_or(name) == stem(file)
}

/// Whether `run`, a piece of the text of the file `from`, can be a path to `file`.
fn points(run: &str, from: &str, file: &str) -> bool {
    let inner = run.trim_matches(['[', ']', '{', '}']);
    [run, inner].into_iter().any(|run| {
        if !names(run, file) || run.contains("http://") || run.contains("https://") {
            return false;
        }
        if relative(run) {
            unresolved(from, clean(run)) == bare(file)
        } else {
            run.contains('/') || run.starts_with(['#', '~', '@'])
        }
    })
}

/// Whether the package around `file` hands it on: by a wildcard, or by a path that ends in its name.
fn published(file: &str, ctx: &mut DiffCtx<'_>) -> io::Result<bool> {
    let folders = file.rmatch_indices('/').map(|(at, _)| &file[..=at]);
    for folder in folders.chain([""]) {
        let manifest = format!("{folder}package.json");
        let Some(id) = ctx.head.historical_blob(&manifest, ctx.batch)? else {
            continue;
        };
        let text = decode(&ctx.batch.read(id)?).0;
        let Ok(manifest) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}'))
        else {
            continue;
        };
        if folder.is_empty() || manifest.get("name").is_some() {
            let exports = manifest.get("exports").map(Value::to_string);
            let path = |run: &str| run.contains('/') || clean(run) != trimmed(run);
            return Ok(exports.is_some_and(|exports| exports.contains('*'))
                || runs(&text).any(|run| names(run, file) && path(run)));
        }
    }
    Ok(false)
}
