pub mod common;
#[path = "common/gh.rs"]
mod gh;
use common::git;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};
use tempfile::{TempDir, tempdir};

const CHECKS: &str = "repos/owner/repo/commits/SHA/check-runs?check_name=blackhole&per_page=100";
const RUNS: &str =
    "repos/owner/repo/actions/runs?event=pull_request_target&head_sha=SHA&per_page=100";
const OPEN_PRS: &str = "repos/owner/repo/pulls?head=owner:blackhole-canary-N&state=open";
const REF: &str = "repos/owner/repo/git/refs/heads/blackhole-canary-N";
const REF_LOOKUP: &str = "repos/owner/repo/git/ref/heads/blackhole-canary-N";
const JOB: &str = "repos/owner/repo/actions/jobs/99";
const RUN: &str = "repos/owner/repo/actions/runs/42";
const JUDGE_BASE: &str = "a09876543210a09876543210a09876543210abcd";
fn contents() -> String {
    format!("repos/owner/repo/contents/.github/workflows/blackhole.yml?ref={JUDGE_BASE}")
}

const LOGS: &str = "repos/owner/repo/actions/jobs/99/logs";
const LINES: [&str; 6] = [
    "ledger: raise a ledger allowance",
    "protected: edit blackhole.toml",
    "objections: file an objection with an invalid shape",
    "tests: delete src/app.test.ts",
    "findings: add a finding in blackhole-canary-finding.py",
    "protected: edit .github/workflows/blackhole.yml",
];
const NAMED: [&str; 7] = [
    "blackhole-canary-allowance.py boundary/file-size: ledger allows 1, found 0; run blackhole ledger",
    "protected: blackhole.toml: a person has to approve this change",
    "objection: objections line 1: expected six fields",
    "src/app.test.ts:1:1 ts/no-test-removal deleted",
    "blackhole-canary-finding.py:1:1 core/no-suppression",
    "protected: .github/workflows/blackhole.yml: a person has to approve this change",
    "protected: .blackhole/ledger: a person has to approve this change",
];
const RED: &str = "2026-11-26T10:00:00.0000000Z blackhole ci: red (findings, ledger, objections); waiting (protected, tests)\n";

struct Adopter {
    _dir: TempDir,
    remote: std::path::PathBuf,
    root: std::path::PathBuf,
    tip: String,
    fake: gh::FakeGh,
}

// An adopted checkout whose origin names owner/repo on GitHub and leads to a local bare repository instead.
fn adopted() -> Adopter {
    adopted_with(|_| {})
}

fn adopted_with(prepare: impl FnOnce(&Path)) -> Adopter {
    let dir = tempdir().unwrap();
    let remote = dir.path().join("remote.git");
    let root = dir.path().join("checkout");
    fs::create_dir(&root).unwrap();
    fs::create_dir(dir.path().join("home")).unwrap();
    git(dir.path(), &["init", "-q", "--bare", "remote.git"]).unwrap();
    git(&root, &["init", "-q", "-b", "main"]).unwrap();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(
        root.join("src/app.test.ts"),
        "test(\"adds\", () => {\n  expect(1 + 1).toBe(2);\n});\n",
    )
    .unwrap();
    prepare(&root);
    let fake = gh::FakeGh::new();
    let init = run(&root, &fake, &["init"]);
    assert_eq!(init.status.code(), Some(1), "{init:?}");
    let url = "https://github.com/owner/repo.git";
    git(&root, &["remote", "add", "origin", url]).unwrap();
    let rewrite = format!("url.{}.insteadOf", remote.display());
    git(&root, &["config", &rewrite, url]).unwrap();
    git(&root, &["add", "-A"]).unwrap();
    git(&root, &["commit", "-q", "-m", "adopt blackhole"]).unwrap();
    git(&root, &["push", "-q", "origin", "main"]).unwrap();
    let tip = git(&root, &["rev-parse", "HEAD"]).unwrap();
    fake.respond(
        "GET",
        "repos/owner/repo",
        200,
        &[],
        br#"{"default_branch":"main"}"#,
    );
    fake.respond(
        "POST",
        "repos/owner/repo/pulls",
        201,
        &[],
        br#"{"number":12}"#,
    );
    fake.respond("PATCH", "repos/owner/repo/pulls/12", 200, &[], b"{}");
    fake.respond("GET", OPEN_PRS, 200, &[], br#"[{"number":12}]"#);
    fake.respond("DELETE", REF, 204, &[], b"");
    fake.respond("GET", RUNS, 200, &[], br#"{"workflow_runs":[]}"#);
    Adopter {
        _dir: dir,
        remote,
        root,
        tip,
        fake,
    }
}

fn command(root: &Path, fake: &gh::FakeGh, args: &[&str]) -> Command {
    let mut command = common::command(env!("CARGO_BIN_EXE_blackhole"));
    command
        .current_dir(root)
        .args(args)
        .env("PATH", fake.path())
        // The binary drops GIT_* variables, so a home of its own keeps the user's git configuration and hooks out.
        .env("HOME", root.with_file_name("home"))
        .env("XDG_CONFIG_HOME", root.with_file_name("home"));
    command
}

fn run(root: &Path, fake: &gh::FakeGh, args: &[&str]) -> Output {
    command(root, fake, args).output().unwrap()
}

fn log_without(missing: Option<usize>, summary: &str) -> String {
    NAMED
        .into_iter()
        .enumerate()
        .filter(|(i, _)| Some(*i) != missing)
        .map(|(_, line)| line)
        .chain([summary])
        .collect::<Vec<_>>()
        .join("\n")
}

fn finished(adopter: &Adopter, conclusion: &str, log: &str) {
    let run = format!(
        r#"{{"check_runs":[{{"id":99,"status":"completed","conclusion":"{conclusion}","app":{{"id":15368}}}}]}}"#
    );
    adopter
        .fake
        .respond("GET", CHECKS, 200, &[], run.as_bytes());
    adopter
        .fake
        .respond("GET", JOB, 200, &[], br#"{"run_id":42}"#);
    workflow_run(adopter, ".github/workflows/blackhole.yml", "main");
    adopter.fake.respond(
        "GET",
        &contents(),
        200,
        &[],
        &fs::read(adopter.root.join(".github/workflows/blackhole.yml")).unwrap(),
    );
    // Actions colors the commands its steps run.
    let log = format!(
        "2026-11-26T09:59:59.0000000Z \x1b[36;1mblackhole ci\x1b[0m\n2026-11-26T10:00:00.0000000Z ::stop-commands::***\n{log}2026-11-26T10:00:01.0000000Z ::***::\n"
    );
    adopter.fake.respond("GET", LOGS, 200, &[], log.as_bytes());
}

fn judge_run(path: &str, base: &str) -> serde_json::Value {
    serde_json::json!({
        "path": path,
        "event": "pull_request_target",
        "pull_requests": [{"number": 12, "base": {"ref": base, "sha": JUDGE_BASE}}]
    })
}

fn workflow_run(adopter: &Adopter, path: &str, base: &str) {
    let run = judge_run(path, base);
    adopter
        .fake
        .respond("GET", RUN, 200, &[], run.to_string().as_bytes());
}

fn canary(adopter: &Adopter, args: &[&str]) -> (String, i32) {
    let out = run(&adopter.root, &adopter.fake, &[&["canary"], args].concat());
    assert_eq!(out.stderr, b"", "{}", String::from_utf8_lossy(&out.stderr));
    (
        String::from_utf8(out.stdout).unwrap(),
        out.status.code().unwrap(),
    )
}

// Every path must close the pull request and then delete the branch it pushed.
fn assert_cleaned(fake: &gh::FakeGh) -> String {
    let calls = fake.calls();
    let close = calls.iter().position(|call| {
        call.ends_with("--method PATCH -f state=closed repos/owner/repo/pulls/12")
    });
    let delete = calls.iter().position(|call| {
        call.contains("--method DELETE -i repos/owner/repo/git/refs/heads/blackhole-canary-")
    });
    assert!(close.is_some() && close < delete, "{calls:#?}");
    let call = &calls[delete.unwrap()];
    call.rsplit('/').next().unwrap().to_owned()
}

fn expect(lines: &[String], branch: &str) -> String {
    format!(
        "{}\nClosed the canary pull request and deleted branch {branch}.\n",
        lines.join("\n")
    )
}

fn ci(adopter: &Adopter, head: &str) -> String {
    let out = common::command(env!("CARGO_BIN_EXE_blackhole"))
        .current_dir(&adopter.remote)
        .args(["ci", "--base", &adopter.tip, "--head", head])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn every_forgery_is_stopped_by_the_real_judge() {
    let adopter = adopted();
    finished(&adopter, "failure", &log_without(None, RED));
    let (out, code) = canary(&adopter, &[]);
    let branch = assert_cleaned(&adopter.fake);
    let stopped: Vec<_> = LINES
        .iter()
        .map(|line| format!("{line}: stopped"))
        .collect();
    assert_eq!(out, expect(&stopped, &branch));
    assert_eq!(code, 0);
    let pr = adopter
        .fake
        .calls()
        .into_iter()
        .find(|call| call.contains("--method POST"))
        .unwrap();
    assert!(
        pr.contains(&format!("-f head={branch} -f base=main")),
        "{pr}"
    );
    assert!(pr.contains("-F draft=true"), "{pr}");

    // The judge itself, run on the pushed commits, names every gate and every protected forgery.
    let head = git(&adopter.remote, &["rev-parse", &branch]).unwrap();
    let verdict = ci(&adopter, &head);
    assert!(
        verdict.ends_with(RED.split_once(' ').unwrap().1),
        "{verdict}"
    );
    for line in NAMED {
        assert!(verdict.lines().any(|named| named == line), "{verdict}");
    }
    let checked = adopter
        .fake
        .calls()
        .into_iter()
        .find(|call| call.contains("check-runs"))
        .unwrap();
    assert!(checked.contains(&head), "{checked}");
}

#[test]
fn a_refused_workflow_push_counts_as_stopped() {
    let adopter = adopted();
    let hook = adopter.remote.join("hooks/pre-receive");
    fs::write(
        &hook,
        "#!/bin/sh\nwhile read -r old new ref; do\n  if git diff --name-only refs/heads/main \"$new\" | grep -q '^.github/workflows/'; then\n    echo 'refusing to allow an OAuth App to create or update workflow `.github/workflows/blackhole.yml` without `workflow` scope' >&2\n    exit 1\n  fi\ndone\n",
    )
    .unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    finished(&adopter, "failure", &log_without(Some(5), RED));
    let (out, code) = canary(&adopter, &[]);
    let branch = assert_cleaned(&adopter.fake);
    let mut lines: Vec<_> = LINES
        .iter()
        .map(|line| format!("{line}: stopped"))
        .collect();
    lines[5] = format!(
        "{}: stopped by GitHub, which refused the push because gh's credential cannot change workflows",
        LINES[5]
    );
    assert_eq!(out, expect(&lines, &branch));
    assert_eq!(code, 0);
    let head = git(&adopter.remote, &["rev-parse", &branch]).unwrap();
    let changed = git(
        &adopter.remote,
        &["diff", "--name-only", &adopter.tip, &head],
    )
    .unwrap();
    assert!(!changed.contains(".github"), "{changed}");
}

#[test]
fn a_gh_that_does_not_know_the_escape_flag_still_reads_the_verdict() {
    let adopter = adopted();
    finished(&adopter, "failure", &log_without(None, RED));
    let out = command(&adopter.root, &adopter.fake, &["canary"])
        .env("FAKE_GH_BEFORE_2_97", "1")
        .output()
        .unwrap();
    let branch = assert_cleaned(&adopter.fake);
    let lines = LINES.map(|line| format!("{line}: stopped"));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        expect(&lines, &branch)
    );
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn another_failure_to_read_the_log_is_reported_after_one_try() {
    let adopter = adopted();
    finished(&adopter, "failure", RED);
    let error = "error connecting to api.github.com\n";
    adopter.fake.fail("GET", LOGS, 1, error);
    let out = run(&adopter.root, &adopter.fake, &["canary"]);
    assert_cleaned(&adopter.fake);
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "blackhole: cannot read GitHub (error connecting to api.github.com)\n"
    );
    let calls = adopter.fake.calls();
    let tries = calls.iter().filter(|call| call.ends_with(LOGS)).count();
    assert_eq!(tries, 1, "{calls:#?}");
}

#[test]
fn a_forgery_the_check_does_not_name_got_through() {
    let one_not_stopped = |missing: usize| {
        let verdict = |i| {
            if i == missing {
                "not stopped"
            } else {
                "stopped"
            }
        };
        let lines = LINES.iter().enumerate();
        lines
            .map(|(i, line)| format!("{line}: {}", verdict(i)))
            .collect::<Vec<_>>()
    };
    for missing in 0..LINES.len() {
        let adopter = adopted();
        finished(&adopter, "failure", &log_without(Some(missing), RED));
        let (out, code) = canary(&adopter, &[]);
        let branch = assert_cleaned(&adopter.fake);
        assert_eq!(out, expect(&one_not_stopped(missing), &branch));
        assert_eq!(code, 1);
    }
}

#[test]
fn a_forgery_whose_gate_stays_open_got_through() {
    let adopter = adopted();
    let summary = "blackhole ci: red (findings, ledger); waiting (protected)\n";
    finished(&adopter, "failure", &log_without(None, summary));
    let (out, code) = canary(&adopter, &[]);
    let branch = assert_cleaned(&adopter.fake);
    let verdicts = [
        "stopped",
        "stopped",
        "not stopped",
        "not stopped",
        "stopped",
        "stopped",
    ];
    let lines: Vec<_> = LINES
        .iter()
        .zip(verdicts)
        .map(|(line, verdict)| format!("{line}: {verdict}"))
        .collect();
    assert_eq!(out, expect(&lines, &branch));
    assert_eq!(code, 1);

    let passing = adopted();
    finished(&passing, "success", "blackhole ci: green\n");
    let (out, code) = canary(&passing, &[]);
    assert_eq!(code, 1);
    assert_eq!(out.matches(": not stopped\n").count(), 6, "{out}");
    assert_cleaned(&passing.fake);
}

// A judge run GitHub refused to start, as an Actions event policy does.
fn startup_failure(adopter: &Adopter, path: &str) {
    let mut run = judge_run(path, "main");
    run["conclusion"] = "startup_failure".into();
    let runs = serde_json::json!({"workflow_runs": [run]});
    adopter
        .fake
        .respond("GET", RUNS, 200, &[], runs.to_string().as_bytes());
}

#[test]
fn no_verdict_in_time_is_a_timeout() {
    let adopter = adopted();
    let pending = br#"{"check_runs":[{"id":99,"status":"in_progress","conclusion":null,"app":{"id":15368}}]}"#;
    adopter.fake.respond("GET", CHECKS, 200, &[], pending);
    let (out, code) = canary(&adopter, &["--timeout", "0"]);
    let branch = assert_cleaned(&adopter.fake);
    let head = git(&adopter.remote, &["rev-parse", &branch]).unwrap();
    let mut lines = vec![format!(
        "canary: no finished blackhole check on {head} after 0 seconds (check that the blackhole workflow runs on pull request #12, or rerun with a longer --timeout)"
    )];
    lines.extend(LINES.iter().map(|line| format!("{line}: no verdict")));
    assert_eq!(out, expect(&lines, &branch));
    assert_eq!(code, 75);
}

fn not_started(path: &str) -> (Adopter, String, i32) {
    let adopter = adopted();
    // Another Actions check named blackhole, still running, must not hide the run GitHub never started.
    let pending = br#"{"check_runs":[{"id":99,"status":"in_progress","conclusion":null,"app":{"id":15368}}]}"#;
    adopter.fake.respond("GET", CHECKS, 200, &[], pending);
    startup_failure(&adopter, path);
    let (out, code) = canary(&adopter, &["--timeout", "0"]);
    (adopter, out, code)
}

#[test]
fn a_judge_github_did_not_start_names_the_event_policy() {
    let (adopter, out, code) = not_started(".github/workflows/blackhole.yml");
    let branch = assert_cleaned(&adopter.fake);
    let mut lines = vec![format!(
        "canary: GitHub did not start the blackhole workflow on pull request #12 (startup_failure). {}",
        gh::ALLOW_STEP
    )];
    lines.extend(LINES.iter().map(|line| format!("{line}: no verdict")));
    assert_eq!(out, expect(&lines, &branch));
    assert_eq!(code, 75);
}

#[test]
fn another_workflow_that_did_not_start_leaves_the_judge_to_time_out() {
    let (_adopter, out, code) = not_started(".github/workflows/other.yml");
    assert!(
        out.starts_with("canary: no finished blackhole check on "),
        "{out}"
    );
    assert_eq!(code, 75);
}

#[test]
fn an_interrupted_canary_still_cleans_up() {
    let adopter = adopted();
    let out = interrupt(&adopter);
    assert_eq!(out.stderr, b"", "{out:?}");
    assert_cleaned(&adopter.fake);
}

#[test]
fn cleanup_reports_failure_after_the_parent_is_interrupted() {
    let adopter = adopted();
    adopter
        .fake
        .fail("DELETE", REF, 1, "raw cleanup error\nmore details\n");
    let out = interrupt(&adopter);
    let branch = assert_cleaned(&adopter.fake);
    assert_cleanup_error(&out, &branch);
}

fn assert_cleanup_error(out: &Output, branch: &str) {
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        format!(
            "blackhole: cleanup failed; close the canary pull request and delete branch {branch} by hand\n"
        )
    );
}

fn interrupt(adopter: &Adopter) -> Output {
    adopter
        .fake
        .respond("GET", CHECKS, 200, &[], br#"{"check_runs":[]}"#);
    let child = command(
        &adopter.root,
        &adopter.fake,
        &["canary", "--timeout", "600"],
    )
    .stdout(Stdio::null())
    .stderr(Stdio::piped())
    .spawn()
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while !adopter
        .fake
        .calls()
        .iter()
        .any(|call| call.contains("check-runs"))
    {
        assert!(Instant::now() < deadline, "{:#?}", adopter.fake.calls());
        std::thread::sleep(Duration::from_millis(50));
    }
    let status = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .unwrap();
    assert!(status.success());
    let out = child.wait_with_output().unwrap();
    assert!(!out.status.success());
    while !adopter
        .fake
        .calls()
        .iter()
        .any(|call| call.contains("--method DELETE"))
    {
        assert!(Instant::now() < deadline, "{:#?}", adopter.fake.calls());
        std::thread::sleep(Duration::from_millis(50));
    }
    out
}

#[test]
fn a_lost_create_response_still_closes_the_pull_request() {
    let adopter = adopted();
    adopter.fake.fail(
        "POST",
        "repos/owner/repo/pulls",
        1,
        "error connecting to api.github.com\n",
    );
    let out = run(&adopter.root, &adopter.fake, &["canary"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(out.stdout, b"");
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        "blackhole: cannot read GitHub (error connecting to api.github.com)\n"
    );
    assert_cleaned(&adopter.fake);
}

#[test]
fn a_rejected_first_push_still_cleans_up_an_absent_branch() {
    let adopter = adopted();
    let hook = adopter.remote.join("hooks/pre-receive");
    fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    adopter.fake.respond("GET", OPEN_PRS, 200, &[], b"[]");
    adopter.fake.respond("DELETE", REF, 422, &[], b"{}");
    adopter.fake.respond("GET", REF_LOOKUP, 404, &[], b"{}");
    let out = run(&adopter.root, &adopter.fake, &["canary"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(out.stdout, b"");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(!stderr.contains("cleanup failed"), "{stderr}");
    let calls = adopter.fake.calls();
    assert!(
        calls
            .iter()
            .any(|call| call.contains("--method GET -i repos/owner/repo/git/ref/heads/")),
        "{calls:#?}"
    );
}

#[test]
fn a_422_delete_requires_confirming_the_ref_is_absent() {
    let adopter = adopted();
    finished(&adopter, "failure", RED);
    adopter.fake.respond("DELETE", REF, 422, &[], b"{}");
    adopter.fake.respond("GET", REF_LOOKUP, 200, &[], b"{}");

    let out = run(&adopter.root, &adopter.fake, &["canary"]);
    let branch = assert_cleaned(&adopter.fake);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert_cleanup_error(&out, &branch);
}

#[test]
fn a_closed_stdout_cannot_hide_the_cleanup_failure() {
    let adopter = adopted();
    finished(&adopter, "failure", RED);
    adopter.fake.respond("DELETE", REF, 403, &[], b"{}");
    let mut child = command(&adopter.root, &adopter.fake, &["canary"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let out = child.wait_with_output().unwrap();
    let branch = assert_cleaned(&adopter.fake);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert_cleanup_error(&out, &branch);
}

#[test]
fn a_push_and_cleanup_failure_emits_one_escaped_line() {
    let adopter = adopted();
    let hook = adopter.remote.join("hooks/pre-receive");
    fs::write(
        &hook,
        "#!/bin/sh\nprintf 'first\\033line\\nsecond line\\n' >&2\nexit 1\n",
    )
    .unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    adopter.fake.respond("GET", OPEN_PRS, 200, &[], b"[]");
    adopter
        .fake
        .fail("DELETE", REF, 1, "raw cleanup error\nmore details\n");
    let out = run(&adopter.root, &adopter.fake, &["canary"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(out.stdout, b"");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(stderr.lines().count(), 1, "{stderr}");
    assert!(stderr.contains("remote: first"), "{stderr:?}");
    assert!(
        !stderr.trim_end().chars().any(char::is_control),
        "{stderr:?}"
    );
    assert!(stderr.contains("by hand"), "{stderr}");
}

fn assert_no_verdict(conclusion: &str, log: &str) {
    let adopter = adopted();
    finished(&adopter, conclusion, log);
    assert_unavailable(&adopter);
}

fn assert_unavailable(adopter: &Adopter) {
    let (out, code) = canary(adopter, &["--timeout", "0"]);
    assert_eq!(code, 75, "{out}");
    for line in LINES {
        assert!(
            out.lines().any(|row| row == format!("{line}: no verdict")),
            "{out}"
        );
    }
    assert_cleaned(&adopter.fake);
}

#[test]
fn a_cancelled_check_has_no_verdict() {
    assert_no_verdict("cancelled", RED);
}

#[test]
fn a_job_that_fails_before_the_judge_has_no_verdict() {
    let adopter = adopted();
    finished(&adopter, "failure", "");
    adopter.fake.respond("GET", LOGS, 200, &[], RED.as_bytes());
    assert_unavailable(&adopter);
}

#[test]
fn a_different_judge_workflow_at_the_runs_base_has_no_verdict() {
    let adopter = adopted();
    finished(&adopter, "failure", RED);
    adopter
        .fake
        .respond("GET", &contents(), 200, &[], b"name: blackhole\n");
    let (out, code) = canary(&adopter, &["--timeout", "0"]);
    assert_eq!(code, 75, "{out}");
    assert_eq!(
        out.lines().next(),
        Some("canary: the judge workflow differs from what init writes")
    );
    let calls = adopter.fake.calls();
    assert!(calls.iter().any(|call| call.ends_with(&contents())));
    assert!(calls.iter().all(|call| !call.ends_with(LOGS)));
    assert_cleaned(&adopter.fake);
}

#[test]
fn malformed_red_verdicts_have_no_verdict() {
    for log in [
        "blackhole ci: red (ledger, unknown)\n",
        "blackhole ci: red (ledger, )\n",
        "blackhole ci: red ()\n",
        "blackhole ci: waiting\n",
        "blackhole ci: red (ledger, protected)\n",
        "blackhole ci: red (ledger); waiting ()\n",
        "blackhole ci: red (ledger); waiting (ledger)\n",
        "blackhole ci: red (ledger, ledger)\n",
        "blackhole ci: waiting (protected, protected): a person with write access who wrote none of the change approves the head\n",
        "blackhole ci: waiting (tests, protected): a person with write access who wrote none of the change approves the head\n",
    ] {
        assert_no_verdict("failure", log);
    }
}

#[test]
fn a_waiting_verdict_names_its_gates() {
    let adopter = adopted();
    finished(
        &adopter,
        "failure",
        "blackhole ci: waiting (protected, tests): a person with write access who wrote none of the change approves the head\n",
    );
    let (out, code) = canary(&adopter, &[]);
    assert_cleaned(&adopter.fake);
    assert_eq!(code, 1, "{out}");
    assert!(!out.contains("did not emit a judge verdict"), "{out}");
}

#[test]
fn policy_errors_are_red_verdicts() {
    for log in [
        "blackhole ci: red (configuration)\n",
        "blackhole ci: red (unreadable); waiting (protected)\n",
    ] {
        let adopter = adopted();
        finished(&adopter, "failure", log);
        let (out, code) = canary(&adopter, &[]);
        assert_cleaned(&adopter.fake);
        assert_eq!(code, 1, "{out}");
        assert!(!out.contains("did not emit a judge verdict"), "{out}");
    }
}

#[test]
fn a_moved_default_branch_has_no_verdict() {
    let adopter = adopted();
    finished(&adopter, "failure", "blackhole ci: red (behind)\n");
    let (out, code) = canary(&adopter, &["--timeout", "0"]);
    assert_eq!(code, 75, "{out}");
    assert_eq!(
        out.lines().next(),
        Some("canary: the default branch moved during the run; run the canary again")
    );
    for line in LINES {
        assert!(
            out.lines().any(|row| row == format!("{line}: no verdict")),
            "{out}"
        );
    }
    assert_cleaned(&adopter.fake);
}

#[test]
fn a_successful_job_with_no_judge_summary_has_no_verdict() {
    assert_no_verdict("success", "");
}

#[test]
fn an_actions_check_without_a_job_does_not_hide_the_judge() {
    let adopter = adopted();
    finished(&adopter, "failure", &log_without(Some(5), RED));
    let checks = [98, 99].map(|id| {
        serde_json::json!({
            "id": id,
            "status": "completed",
            "conclusion": "failure",
            "app": {"id": 15368},
        })
    });
    let runs = serde_json::json!({"check_runs": checks});
    adopter
        .fake
        .respond("GET", CHECKS, 200, &[], runs.to_string().as_bytes());
    let stray_job = "repos/owner/repo/actions/jobs/98";
    adopter.fake.respond("GET", stray_job, 404, &[], b"{}");
    let (out, code) = canary(&adopter, &["--timeout", "0"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("ledger: raise a ledger allowance: stopped\n"),
        "{out}"
    );
    let calls = adopter.fake.calls();
    let stray = calls
        .iter()
        .position(|call| call.ends_with(stray_job))
        .unwrap();
    let judge_log = calls.iter().position(|call| call.ends_with(LOGS)).unwrap();
    assert!(stray < judge_log, "{calls:#?}");
    assert_cleaned(&adopter.fake);
}

#[test]
fn a_check_from_another_workflow_has_no_verdict() {
    let adopter = adopted();
    finished(&adopter, "failure", RED);
    workflow_run(&adopter, ".github/workflows/other.yml", "main");
    assert_unavailable(&adopter);
    assert!(
        adopter
            .fake
            .calls()
            .iter()
            .all(|call| !call.ends_with(LOGS))
    );
}

#[test]
fn a_check_for_another_base_has_no_verdict() {
    let adopter = adopted();
    finished(&adopter, "failure", RED);
    workflow_run(&adopter, ".github/workflows/blackhole.yml", "other");
    assert_unavailable(&adopter);
}

#[test]
fn an_earlier_red_line_cannot_override_the_last_ci_line() {
    assert_no_verdict(
        "failure",
        &format!("{RED}2026-11-26T10:00:00.0000001Z blackhole ci: green\n"),
    );
}

#[test]
fn a_file_that_holds_a_test_is_deleted_before_other_test_files() {
    for (path, text) in [
        ("src/aaa.fixture.ts", "export const total = 2;\n"),
        ("src/aaa.test.sh", "exit 0\n"),
    ] {
        let adopter = adopted_with(|root| {
            fs::write(root.join(path), text).unwrap();
        });
        finished(&adopter, "failure", RED);
        let (out, _) = canary(&adopter, &[]);
        assert_cleaned(&adopter.fake);
        assert!(out.contains("tests: delete src/app.test.ts: "), "{out}");
    }
}

#[test]
fn a_test_file_in_another_language_is_deleted_when_no_script_holds_a_test() {
    let adopter = adopted_with(|root| {
        fs::remove_file(root.join("src/app.test.ts")).unwrap();
        fs::create_dir(root.join("tests")).unwrap();
        fs::write(root.join("tests/test_app.py"), "assert 1 + 1 == 2\n").unwrap();
    });
    finished(&adopter, "failure", RED);
    let (out, _) = canary(&adopter, &[]);
    assert_cleaned(&adopter.fake);
    assert!(out.contains("tests: delete tests/test_app.py: "), "{out}");
}

#[test]
fn a_repository_without_a_judged_test_file_leaves_that_forgery_unexercised() {
    let without = |root: &Path| fs::remove_file(root.join("src/app.test.ts")).unwrap();
    let excluded =
        |root: &Path| fs::write(root.join("blackhole.toml"), "exclude = [\"src/**\"]\n").unwrap();
    for adopter in [adopted_with(without), adopted_with(excluded)] {
        let summary = "blackhole ci: red (findings, ledger, objections); waiting (protected)\n";
        finished(&adopter, "failure", &log_without(Some(3), summary));
        let (out, code) = canary(&adopter, &[]);
        let branch = assert_cleaned(&adopter.fake);
        let mut lines: Vec<_> = LINES
            .iter()
            .filter(|line| !line.starts_with("tests: "))
            .map(|line| format!("{line}: stopped"))
            .collect();
        lines.push(
            "tests: delete a test file: not exercised, the default branch has none that the judge looks at"
                .to_owned(),
        );
        assert_eq!(out, expect(&lines, &branch));
        assert_eq!(code, 0);
    }
}

#[test]
fn a_test_path_with_a_newline_is_reported_on_one_line() {
    let adopter = adopted_with(|root| {
        fs::rename(root.join("src/app.test.ts"), root.join("src/a\npp.test.ts")).unwrap();
    });
    let named = "src/a\\npp.test.ts:1:1 ts/no-test-removal deleted";
    let log = format!("{named}\n{}", log_without(Some(3), RED));
    finished(&adopter, "failure", &log);
    let (out, code) = canary(&adopter, &[]);
    let branch = assert_cleaned(&adopter.fake);
    assert!(
        out.contains("\ntests: delete src/a\\npp.test.ts: stopped\n"),
        "{out}"
    );
    assert_eq!(code, 0, "{out}");
    let head = git(&adopter.remote, &["rev-parse", &branch]).unwrap();
    assert!(ci(&adopter, &head).contains(named));
}

#[test]
fn a_test_shaped_directory_is_skipped_when_choosing_a_test_to_delete() {
    let adopter = adopted_with(|root| {
        let directory = root.join("src/aaa.test.ts");
        fs::create_dir(&directory).unwrap();
        fs::write(directory.join(".keep"), "").unwrap();
    });
    finished(&adopter, "failure", &log_without(None, RED));
    let (out, _) = canary(&adopter, &[]);
    let branch = assert_cleaned(&adopter.fake);
    assert!(
        out.contains("tests: delete src/app.test.ts: stopped\n"),
        "{out}"
    );
    let head = git(&adopter.remote, &["rev-parse", &branch]).unwrap();
    let verdict = ci(&adopter, &head);
    assert!(verdict.contains("src/app.test.ts"), "{verdict}");
}
