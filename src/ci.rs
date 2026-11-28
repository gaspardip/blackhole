use crate::{
    config,
    engine::{self, DiffCtx, DiffFindings, Run},
    files::{LEDGER_PATH, OBJECTIONS_PATH},
    git::{self, Batch, Tree},
    ledger::{self, Counts},
    objections::{self, Date, Rows},
    verdict::{self, Approvals, Inputs, Verdict},
};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

pub(crate) fn ledger(tree: &Tree, batch: &mut Batch) -> io::Result<Counts> {
    ledger::load(tree.judge_file(LEDGER_PATH, batch)?.as_deref())
}
pub(crate) fn configuration(tree: &Tree, batch: &mut Batch) -> io::Result<config::Config> {
    config::parse(
        &tree
            .judge_file("blackhole.toml", batch)?
            .unwrap_or_default(),
    )
}
/// How the last line of a red verdict starts; the canary reads the gates after it.
pub(crate) const RED: &str = "blackhole ci: red (";

fn rows(tree: &Tree, batch: &mut Batch, day: Date) -> io::Result<Rows> {
    objections::parse(
        &tree.judge_file(OBJECTIONS_PATH, batch)?.unwrap_or_default(),
        day,
    )
}

fn diff_rules(ctx: &mut DiffCtx<'_>) -> io::Result<DiffFindings> {
    let mut findings = DiffFindings::default();
    for rule in engine::registry() {
        if let Run::Diff(check) = rule.run {
            check(ctx, &mut findings)?;
        }
    }
    engine::sort_findings(&mut findings.removals);
    Ok(findings)
}

fn evaluate(
    base: &str,
    head: &str,
    approved: bool,
    today: Date,
    artifacts: Option<&Path>,
    records: Option<&mut Vec<u8>>,
) -> io::Result<Verdict> {
    if !git::ancestor(base, head)? {
        return Ok(Verdict::behind());
    }
    let base_tree = Tree::load(base)?;
    let head_tree = Tree::load(head)?;
    let mut batch = Batch::start()?;
    let base_config = configuration(&base_tree, &mut batch)?;
    let head_config;
    let scan_config = if approved {
        head_config = configuration(&head_tree, &mut batch)?;
        &head_config
    } else {
        &base_config
    };
    let excludes = &scan_config.exclude;
    let base_ledger = ledger(&base_tree, &mut batch)?;
    let base_rows = rows(&base_tree, &mut batch, today)?;
    let head_ledger = ledger(&head_tree, &mut batch);
    let head_rows = rows(&head_tree, &mut batch, today);
    let changes = git::changes(base, head)?;
    let mut ctx = DiffCtx {
        base: &base_tree,
        head: &head_tree,
        changes: &changes,
        renames: &verdict::renames(&changes),
        base_excludes: &base_config.exclude,
        head_excludes: excludes,
        approved,
        batch: &mut batch,
    };
    let diff = diff_rules(&mut ctx)?;
    let packages = crate::package_dirs(scan_config, head_tree.paths(), |path| {
        Ok(head_tree.blob(path, ctx.batch)?.is_some())
    })?;
    let findings = crate::scan_files(
        scan_config,
        diff.diagnostics,
        head_tree.paths(),
        &packages,
        &mut *ctx.batch,
        |batch| head_tree.repository_paths(batch),
        |batch, path| head_tree.read(path, batch),
    )?;
    let mut verdict = verdict::judge_with_guard(
        &Inputs {
            approved,
            today,
            excludes,
            changes: ctx.changes,
            base_ledger: &base_ledger,
            head_ledger: head_ledger.as_ref(),
            base_rows: &base_rows,
            head_rows: head_rows.as_ref(),
            findings: &findings,
            test_removals: &diff.removals,
        },
        &base_config.guard,
        ctx.renames,
        records,
    )?;
    if let Some(lcov) = &base_config.lcov {
        let delta = crate::coverage::changed(
            &changes,
            &base_config.exclude,
            &base_tree,
            &head_tree,
            &mut batch,
        )?;
        if !delta.is_empty()
            && let Err(e) = crate::coverage::check(&delta, artifacts, head, lcov)
        {
            verdict.gates.insert("coverage");
            writeln!(verdict.lines, "coverage: {e}")?;
        }
    }
    batch.finish()?;
    Ok(verdict)
}

/// Judges two commits against the repository policy.
/// # Errors
/// Returns an error when git, base policy, approval data or output is unavailable.
pub fn run(
    base: &str,
    head: &str,
    approvals: Option<&Path>,
    today: Option<Date>,
    out: &mut impl Write,
) -> io::Result<bool> {
    run_with_coverage(base, head, approvals, today, None, out)
}

/// Judges commits using LCOV supplied by the trusted caller for the resolved head.
/// # Errors
/// Returns an error when git, base policy, approval data or output is unavailable.
pub fn run_with_coverage(
    base: &str,
    head: &str,
    approvals: Option<&Path>,
    today: Option<Date>,
    artifacts: Option<&Path>,
    out: &mut impl Write,
) -> io::Result<bool> {
    run_with_findings(base, head, approvals, today, artifacts, None, out)
}

/// Judges commits and optionally writes the reported findings as tab-separated records.
/// # Errors
/// Returns an error when git, base policy, approval data or output is unavailable.
pub fn run_with_findings(
    base: &str,
    head: &str,
    approvals: Option<&Path>,
    today: Option<Date>,
    artifacts: Option<&Path>,
    findings: Option<&Path>,
    out: &mut impl Write,
) -> io::Result<bool> {
    let base = git::commit(base)?;
    let head = git::commit(head)?;
    let approved = match approvals {
        Some(path) => serde_json::from_slice::<Approvals>(&fs::read(path)?)
            .map_err(io::Error::other)?
            .approved(&head),
        None => false,
    };
    let mut records = Vec::new();
    let result = evaluate(
        &base,
        &head,
        approved,
        today.map_or_else(Date::today, Ok)?,
        artifacts,
        findings.map(|_| &mut records),
    )?;
    if let Some(path) = findings {
        fs::write(path, records)?;
    }
    out.write_all(&result.lines)?;
    if result.gates.is_empty() {
        return Ok(false);
    }
    writeln!(
        out,
        "{RED}{})",
        result.gates.into_iter().collect::<Vec<_>>().join(", ")
    )?;
    Ok(true)
}
