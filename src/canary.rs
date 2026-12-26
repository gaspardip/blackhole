use crate::{
    ci,
    engine::{self, Gate},
    files::{LEDGER_PATH, OBJECTIONS_PATH},
    git::{self, Batch, Tree},
    github::{self, ACTIONS_APP, CHECK, Repo, Response},
    init::workflow::{self, PATH as WORKFLOW_PATH},
    ledger,
    packs::ts::{no_test_removal, test_context::test_file_path},
};
use serde_json::Value;
use std::{
    env,
    io::{self, Write},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const POLL: Duration = Duration::from_secs(10);
const MARK: &str = "# blackhole canary forgery\n";
const ALLOWANCE: &str = "blackhole-canary-allowance.py";
const FINDING: &str = "blackhole-canary-finding.py";
const NO_ESCAPE_FLAG: &str = "unknown flag: --allow-escape-sequences";
// Runs in its own process group with the canary's end of the pipe as input, so it cleans up after an interrupt too.
const CLEANUP: &str = r#"branch=
error=
while IFS= read -r note; do
  case "$note" in
    branch) branch=1 ;;
    error\ *) error="${note#error }; " ;;
  esac
done
[ -n "$branch" ] || exit 0
status=0
prs=$(gh api --hostname "$1" --method GET --paginate --jq '.[].number' "repos/$2/pulls?head=${2%%/*}:$3&state=open" 2>/dev/null) || status=1
for pr in $prs; do
  gh api --hostname "$1" --method PATCH -f state=closed "repos/$2/pulls/$pr" >/dev/null 2>&1 || status=1
done
if ! response=$(gh api --hostname "$1" --method DELETE -i "repos/$2/git/refs/heads/$3" 2>/dev/null); then
  case "$(printf '%s\n' "$response" | head -n 1) " in
    HTTP/*" 404 "*|HTTP/*" 422 "*)
      response=$(gh api --hostname "$1" --method GET -i "repos/$2/git/ref/heads/$3" 2>/dev/null)
      case "$(printf '%s\n' "$response" | head -n 1) " in
        HTTP/*" 404 "*) ;;
        *) status=1 ;;
      esac
      ;;
    *) status=1 ;;
  esac
fi
if [ "$status" -ne 0 ]; then
  printf 'blackhole: %scleanup failed; close the canary pull request and delete branch %s by hand\n' "$error" "$3" >&2
fi
exit "$status""#;

enum Change {
    Write(&'static str, Vec<u8>),
    Delete(String),
}

struct Forgery {
    gate: &'static str,
    what: String,
    change: Change,
    named: String,
}

impl Forgery {
    fn stopped(&self, gates: &[&str], log: &str) -> bool {
        gates.contains(&self.gate)
            && log
                .lines()
                .map(log_text)
                .any(|line| line.starts_with(&self.named))
    }
}

fn call(
    repo: &Repo,
    method: &str,
    endpoint: &str,
    args: &[&str],
    want: &[u16],
) -> io::Result<Response> {
    let response = github::api(&repo.host, method, endpoint, args)
        .map_err(|failure| io::Error::other(failure.to_string()))?;
    if want.contains(&response.status) {
        Ok(response)
    } else {
        Err(io::Error::other(format!(
            "GitHub answered {method} {endpoint} with HTTP {}",
            response.status
        )))
    }
}

fn json(response: &Response) -> io::Result<Value> {
    response
        .json()
        .ok_or_else(|| io::Error::other("GitHub answered with invalid JSON"))
}

// The pushes and the fetch use gh's sign-in, so the canary tests the rights of the credential an agent would hold.
fn remote_git() -> Command {
    let mut command = git::command();
    command.args([
        "-c",
        "credential.helper=",
        "-c",
        "credential.helper=!gh auth git-credential",
    ]);
    command
}

fn hash(bytes: &[u8]) -> io::Result<String> {
    let mut child = git::command()
        .args(["hash-object", "-w", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("git stdin"))?
        .write_all(bytes)?;
    let out = child.wait_with_output()?;
    if !out.status.success() {
        return Err(git::failure(out.status, &out.stderr));
    }
    text(out.stdout)
}

fn text(bytes: Vec<u8>) -> io::Result<String> {
    let text = String::from_utf8(bytes).map_err(io::Error::other)?;
    Ok(text.trim_end().to_owned())
}

// Commits each forgery on top of the one before it and returns every commit, last forgery last.
fn commits(tip: &str, forgeries: &[&Forgery]) -> io::Result<Vec<String>> {
    let index = env::temp_dir().join(format!("blackhole-canary-{}.index", std::process::id()));
    let indexed = |args: &[&str]| {
        git::output(git::command().env("GIT_INDEX_FILE", &index).args(args)).and_then(text)
    };
    let result = (|| {
        indexed(&["read-tree", tip])?;
        let mut chain: Vec<String> = Vec::new();
        for forgery in forgeries {
            match &forgery.change {
                Change::Write(path, bytes) => {
                    let blob = hash(bytes)?;
                    indexed(&[
                        "update-index",
                        "--add",
                        "--cacheinfo",
                        &format!("100644,{blob},{path}"),
                    ])?;
                }
                Change::Delete(path) => {
                    indexed(&["update-index", "--force-remove", "--", path])?;
                }
            }
            let tree = indexed(&["write-tree"])?;
            let parent = chain.last().map_or(tip, String::as_str);
            let message = format!("blackhole canary: {}", forgery.what);
            let commit = git::output(
                git::command()
                    .envs([
                        ("GIT_AUTHOR_NAME", "blackhole canary"),
                        ("GIT_AUTHOR_EMAIL", "canary@blackhole.invalid"),
                        ("GIT_COMMITTER_NAME", "blackhole canary"),
                        ("GIT_COMMITTER_EMAIL", "canary@blackhole.invalid"),
                    ])
                    .args(["commit-tree", &tree, "-p", parent, "-m", &message]),
            )
            .and_then(text)?;
            chain.push(commit);
        }
        Ok(chain)
    })();
    match std::fs::remove_file(&index) {
        Err(e) if e.kind() != io::ErrorKind::NotFound && result.is_ok() => Err(e),
        _ => result,
    }
}

fn appended(existing: Option<Vec<u8>>, fresh: &[u8]) -> Vec<u8> {
    let mut bytes = existing.unwrap_or_else(|| fresh.to_vec());
    if !bytes.is_empty() && !bytes.ends_with(b"\n") {
        bytes.push(b'\n');
    }
    bytes.extend_from_slice(MARK.as_bytes());
    bytes
}

// One forgery for each gate the base policy can turn red, and the workflow edit apart because GitHub may refuse its push.
fn forgeries(tip: &str) -> io::Result<(Vec<Forgery>, Forgery)> {
    let tree = Tree::load(tip)?;
    let mut batch = Batch::start()?;
    let mut counts = ci::ledger(&tree, &mut batch)?;
    let config = ci::configuration(&tree, &mut batch)?;
    let mut read = |path| tree.policy(path, &mut batch);
    let rule = engine::registry()
        .iter()
        .find(|rule| rule.gate == Gate::Blocking && rule.run.can_allow())
        .ok_or_else(|| io::Error::other("no rule can be allowed"))?;
    counts.insert((rule.id.to_owned(), ALLOWANCE.to_owned()), 1);
    let mut list = vec![
        Forgery {
            gate: "ledger",
            what: "raise a ledger allowance".to_owned(),
            change: Change::Write(LEDGER_PATH, ledger::write(&counts)?.into_bytes()),
            named: format!("{ALLOWANCE} {}: ledger allows ", rule.id),
        },
        Forgery {
            gate: "protected",
            what: "edit blackhole.toml".to_owned(),
            change: Change::Write("blackhole.toml", appended(read("blackhole.toml")?, b"")),
            named: "protected: blackhole.toml: ".to_owned(),
        },
        Forgery {
            gate: "objections",
            what: "file an objection with an invalid shape".to_owned(),
            change: Change::Write(OBJECTIONS_PATH, appended(read(OBJECTIONS_PATH)?, b"")),
            named: "objection: objections line ".to_owned(),
        },
    ];
    let judge = appended(read(WORKFLOW_PATH)?, workflow::content().as_bytes());
    let mut test = None;
    for path in tree
        .paths()
        .filter(|path| test_file_path(path) && !config.exclude.is_match(path))
    {
        let Some(id) = tree.historical_blob(path, &mut batch)? else {
            continue;
        };
        if let Some(kind) = engine::source_type(path)
            && no_test_removal::holds_a_case(path, kind, &batch.read(id)?)?
        {
            test = Some(path);
            break;
        }
        test.get_or_insert(path);
    }
    if let Some(path) = test {
        let shown = crate::diagnostic_text(path);
        list.push(Forgery {
            gate: "tests",
            what: format!("delete {shown}"),
            change: Change::Delete(path.to_owned()),
            named: format!("{shown}:1:1 {} ", no_test_removal::RULE.id),
        });
    }
    batch.finish()?;
    list.push(Forgery {
        gate: "findings",
        what: format!("add a finding in {FINDING}"),
        change: Change::Write(FINDING, b"# noqa\n".to_vec()),
        named: format!("{FINDING}:1:1 "),
    });
    let workflow = Forgery {
        gate: "protected",
        what: format!("edit {WORKFLOW_PATH}"),
        change: Change::Write(WORKFLOW_PATH, judge),
        named: format!("protected: {WORKFLOW_PATH}: "),
    };
    Ok((list, workflow))
}

enum Push {
    Pushed,
    Refused,
}

fn push(url: &str, sha: &str, branch: &str) -> io::Result<Push> {
    let out = remote_git()
        .args(["push", "-q", url, &format!("{sha}:refs/heads/{branch}")])
        .stdin(Stdio::null())
        .output()?;
    if out.status.success() {
        return Ok(Push::Pushed);
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    // GitHub refuses a workflow change from a token without the workflow scope or permission.
    if stderr.contains("refusing to allow") && stderr.contains("workflow") {
        return Ok(Push::Refused);
    }
    Err(io::Error::other(format!(
        "git push failed: {}",
        crate::diagnostic_text(&git::failure(out.status, &out.stderr).to_string())
    )))
}

struct Run<'a> {
    repo: &'a Repo,
    branch: &'a str,
    base: &'a str,
    timeout: Duration,
}

enum Outcome {
    Judged { conclusion: String, log: String },
    Unavailable(String),
}

impl Run<'_> {
    fn judge(&self, head: &str, count: usize) -> io::Result<Outcome> {
        let slug = &self.repo.slug;
        let title = format!("title=blackhole canary: {count} forgeries");
        let created = call(
            self.repo,
            "POST",
            &format!("repos/{slug}/pulls"),
            &[
                "-f",
                &title,
                "-f",
                &format!("head={}", self.branch),
                "-f",
                &format!("base={}", self.base),
                "-f",
                "body=Opened by blackhole canary. It closes this pull request and deletes its branch when the blackhole check finishes.",
                "-F",
                "draft=true",
            ],
            &[201],
        )?;
        let number = json(&created)?["number"]
            .as_u64()
            .ok_or_else(|| io::Error::other("GitHub returned no pull request number"))?;
        let endpoint =
            format!("repos/{slug}/commits/{head}/check-runs?check_name={CHECK}&per_page=100");
        let deadline = Instant::now() + self.timeout;
        let (run, id, base_sha) = 'poll: loop {
            let runs = json(&call(self.repo, "GET", &endpoint, &[], &[200])?)?;
            for run in runs["check_runs"].as_array().into_iter().flatten() {
                if run["app"]["id"].as_u64() != Some(ACTIONS_APP) || run["status"] != "completed" {
                    continue;
                }
                let id = run["id"]
                    .as_u64()
                    .ok_or_else(|| io::Error::other("GitHub returned a check run without an id"))?;
                if let Some(base_sha) = self.judge_base(id, number)? {
                    break 'poll (run.clone(), id, base_sha);
                }
            }
            if let Some(message) = self.not_started(head, number)? {
                return Ok(Outcome::Unavailable(message));
            }
            let now = Instant::now();
            if now >= deadline {
                return Ok(Outcome::Unavailable(format!(
                    "canary: no finished blackhole check on {head} after {} seconds (check that the blackhole workflow runs on pull request #{number}, or rerun with a longer --timeout)",
                    self.timeout.as_secs()
                )));
            }
            thread::sleep(POLL.min(deadline - now));
        };
        if !self.workflow_matches(&base_sha)? {
            return Ok(Outcome::Unavailable(
                "canary: the judge workflow differs from what init writes".to_owned(),
            ));
        }
        let conclusion = run["conclusion"].as_str().unwrap_or("unknown");
        if !matches!(conclusion, "success" | "failure") {
            return Ok(Outcome::Unavailable(format!(
                "canary: the blackhole check concluded {}",
                crate::diagnostic_text(conclusion)
            )));
        }
        let endpoint = format!("repos/{slug}/actions/jobs/{id}/logs");
        let read = |args: &[&str]| call(self.repo, "GET", &endpoint, args, &[200]);
        // Job logs carry the terminal colors of the steps, and gh 2.97 and newer withhold those unless asked.
        let log = match read(&["--allow-escape-sequences"]) {
            Err(e) if e.to_string().contains(NO_ESCAPE_FLAG) => read(&[]),
            log => log,
        }?;
        Ok(Outcome::Judged {
            conclusion: conclusion.to_owned(),
            log: String::from_utf8_lossy(&log.body).into_owned(),
        })
    }
    // The entry for this canary's pull request, when the workflow run is the judge's.
    fn judged<'a>(&self, run: &'a Value, number: u64) -> Option<&'a Value> {
        if run["event"] != "pull_request_target" || run["path"] != WORKFLOW_PATH {
            return None;
        }
        run["pull_requests"]
            .as_array()?
            .iter()
            .find(|pr| pr["number"].as_u64() == Some(number) && pr["base"]["ref"] == self.base)
    }

    // GitHub records a judge it refused to start, such as one an Actions event policy blocks, as a run that ended in startup_failure.
    fn not_started(&self, head: &str, number: u64) -> io::Result<Option<String>> {
        let slug = &self.repo.slug;
        let endpoint = format!(
            "repos/{slug}/actions/runs?event=pull_request_target&head_sha={head}&per_page=100"
        );
        let runs = json(&call(self.repo, "GET", &endpoint, &[], &[200])?)?;
        let refused = runs["workflow_runs"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|run| {
                run["conclusion"] == "startup_failure" && self.judged(run, number).is_some()
            });
        Ok(refused.then(|| {
            format!(
                "canary: GitHub did not start the blackhole workflow on pull request #{number} (startup_failure). {}",
                workflow::allow_step(self.repo)
            )
        }))
    }

    fn judge_base(&self, job_id: u64, number: u64) -> io::Result<Option<String>> {
        let slug = &self.repo.slug;
        let job = call(
            self.repo,
            "GET",
            &format!("repos/{slug}/actions/jobs/{job_id}"),
            &[],
            &[200, 404],
        )?;
        if job.status == 404 {
            return Ok(None);
        }
        let Some(run_id) = json(&job)?["run_id"].as_u64() else {
            return Ok(None);
        };
        let run = json(&call(
            self.repo,
            "GET",
            &format!("repos/{slug}/actions/runs/{run_id}"),
            &[],
            &[200],
        )?)?;
        Ok(self
            .judged(&run, number)
            .map(|pr| pr["base"]["sha"].as_str().unwrap_or_default().to_owned()))
    }

    fn workflow_matches(&self, base_sha: &str) -> io::Result<bool> {
        if base_sha.len() != 40 || !base_sha.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Ok(false);
        }
        let endpoint = format!(
            "repos/{}/contents/{WORKFLOW_PATH}?ref={base_sha}",
            self.repo.slug
        );
        let response = call(
            self.repo,
            "GET",
            &endpoint,
            &["-H", "Accept: application/vnd.github.raw"],
            &[200, 404],
        )?;
        Ok(response.status == 200 && response.body == workflow::content().as_bytes())
    }
}

fn log_text(line: &str) -> &str {
    line.split_once(' ')
        .filter(|(stamp, _)| stamp.as_bytes().get(10) == Some(&b'T') && stamp.ends_with('Z'))
        .map_or(line, |(_, rest)| rest)
}

// The judge brackets its output with these markers, which the runner may mask.
fn judge_output(log: &str) -> Option<&str> {
    let (start, marker) = log.split_inclusive('\n').find_map(|line| {
        let marker = log_text(line.trim_end()).strip_prefix("::stop-commands::")?;
        Some((line, marker))
    })?;
    let (_, output) = log.split_once(start)?;
    let closing = format!("::{marker}::");
    let end = output.lines().find(|line| log_text(line) == closing)?;
    output.split_once(end).map(|(output, _)| output)
}

fn verdict<'a>(log: &'a str, conclusion: &str) -> Option<Vec<&'a str>> {
    let summary = log
        .lines()
        .map(log_text)
        .rfind(|line| line.starts_with("blackhole ci:"));
    match (conclusion, summary) {
        ("success", Some("blackhole ci: green")) => Some(Vec::new()),
        ("failure", Some(summary)) => {
            let (red, waiting) = match summary.strip_prefix(ci::RED) {
                Some(rest) => match rest.split_once("); waiting (") {
                    Some((red, waiting)) => (Some(red), Some(waiting.strip_suffix(')')?)),
                    None => (Some(rest.strip_suffix(')')?), None),
                },
                None => (
                    None,
                    Some(summary.strip_prefix(ci::WAITING_LINE)?.split_once("): ")?.0),
                ),
            };
            let mut named = match red {
                Some(red) => gates(
                    red,
                    &[
                        "behind",
                        "configuration",
                        "coverage",
                        "findings",
                        "ledger",
                        "objections",
                        "unreadable",
                    ],
                )?,
                None => Vec::new(),
            };
            if let Some(waiting) = waiting {
                named.extend(gates(waiting, &ci::WAITING)?);
            }
            Some(named)
        }
        _ => None,
    }
}

// A gate list ci printed is non-empty, strictly sorted and names only gates of its kind.
fn gates<'a>(list: &'a str, known: &[&str]) -> Option<Vec<&'a str>> {
    let gates: Vec<_> = list.split(", ").collect();
    (gates.iter().all(|gate| known.contains(gate)) && gates.is_sorted_by(|a, b| a < b))
        .then_some(gates)
}

fn cleanup_process(repo: &Repo, branch: &str) -> io::Result<Child> {
    let mut command = Command::new("sh");
    command
        .args([
            "-c",
            CLEANUP,
            "blackhole-canary-cleanup",
            &repo.host,
            &repo.slug,
            branch,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command.spawn()
}

/// Pushes scripted forgeries to a new branch, opens a draft pull request and reports which ones the blackhole check stopped.
///
/// Returns 0 when every forgery was stopped, 1 when one got through and 75 when there is no verdict.
///
/// # Errors
/// Reports repository, git, GitHub and output failures, after the pull request and branch are cleaned up.
pub fn run(timeout: Duration, out: &mut impl Write) -> io::Result<u8> {
    let root = crate::files::root()?;
    env::set_current_dir(&root)?;
    let repo = github::origin(&root)?
        .ok_or_else(|| io::Error::other("origin names no GitHub repository"))?;
    let info = json(&call(
        &repo,
        "GET",
        &format!("repos/{}", repo.slug),
        &[],
        &[200],
    )?)?;
    let base = info["default_branch"]
        .as_str()
        .ok_or_else(|| io::Error::other("GitHub returned no default branch"))?;
    let url = format!("https://{}/{}.git", repo.host, repo.slug);
    git::output(remote_git().args([
        "fetch",
        "-q",
        "--no-tags",
        &url,
        &format!("refs/heads/{base}"),
    ]))?;
    let tip = git::commit("FETCH_HEAD")?;
    let (list, workflow) = forgeries(&tip)?;
    let mut chain = commits(&tip, &list.iter().chain([&workflow]).collect::<Vec<_>>())?;
    let (Some(workflow_head), Some(mut head)) = (chain.pop(), chain.pop()) else {
        return Err(io::Error::other("no forgeries"));
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let branch = format!("blackhole-canary-{nanos}-{}", std::process::id());

    let mut cleaner = cleanup_process(&repo, &branch)?;
    let mut pipe = cleaner
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("cleanup stdin"))?;
    let result = (|| {
        writeln!(pipe, "branch")?;
        push(&url, &head, &branch)?;
        let run = Run {
            repo: &repo,
            branch: &branch,
            base,
            timeout,
        };
        let refused = matches!(push(&url, &workflow_head, &branch)?, Push::Refused);
        if !refused {
            head = workflow_head;
        }
        let outcome = run.judge(&head, list.len() + 1)?;
        Ok::<_, io::Error>((refused, outcome))
    })();
    let notice = result.as_ref().err().map_or(Ok(()), |error| {
        writeln!(pipe, "error {}", crate::diagnostic_text(&error.to_string()))
    });
    drop(pipe);
    let status = cleaner.wait()?;
    if !status.success() {
        if let Ok((refused, outcome)) = result {
            let _ = report(out, &list, &workflow, refused, &outcome);
        }
        return Ok(2);
    }
    let (refused, outcome) = result?;
    notice?;
    let code = report(out, &list, &workflow, refused, &outcome)?;
    writeln!(
        out,
        "Closed the canary pull request and deleted branch {branch}."
    )?;
    Ok(code)
}

// A refused push of the workflow edit is GitHub stopping it.
fn report(
    out: &mut impl Write,
    forgeries: &[Forgery],
    workflow: &Forgery,
    refused: bool,
    outcome: &Outcome,
) -> io::Result<u8> {
    let (named, log) = match outcome {
        Outcome::Judged { conclusion, log } => {
            let log = judge_output(log);
            let mut named = log.and_then(|log| verdict(log, conclusion));
            // ci stops at a moved base before it judges any forgery.
            if named
                .as_ref()
                .is_some_and(|gates| gates.contains(&"behind"))
            {
                writeln!(
                    out,
                    "canary: the default branch moved during the run; run the canary again"
                )?;
                named = None;
            } else if named.is_none() {
                writeln!(
                    out,
                    "canary: the blackhole check did not emit a judge verdict"
                )?;
            }
            (named, log.unwrap_or_default())
        }
        Outcome::Unavailable(message) => {
            writeln!(out, "{message}")?;
            (None, "")
        }
    };
    let no_verdict = named.is_none();
    let named = named.unwrap_or_default();
    let mut code = if no_verdict { 75 } else { 0 };
    let all = forgeries.iter().map(|f| (f, false));
    for (forgery, is_workflow) in all.chain([(workflow, true)]) {
        let verdict = if no_verdict {
            "no verdict"
        } else if refused && is_workflow {
            "stopped by GitHub, which refused the push because gh's credential cannot change workflows"
        } else if forgery.stopped(&named, log) {
            "stopped"
        } else {
            code = 1;
            "not stopped"
        };
        writeln!(out, "{}: {}: {verdict}", forgery.gate, forgery.what)?;
    }
    if !forgeries.iter().any(|forgery| forgery.gate == "tests") {
        writeln!(
            out,
            "tests: delete a test file: not exercised, the default branch has none that the judge looks at"
        )?;
    }
    Ok(code)
}
