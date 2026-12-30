"""Exercise the fork backtest CLI with local Git repositories and stub services."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from backtest import environment, git


SCRIPT = Path(__file__).with_name("fork_backtest.py").resolve()

BLACKHOLE = """
import json
import os
import subprocess
import sys
from pathlib import Path

assert not (Path(os.environ['HOME']) / 'operator').exists()
if sys.argv[1:] == ['--version']:
    print('blackhole 0.0.0')
elif sys.argv[1:] == ['init']:
    assert 'remote "origin"' not in Path('.git/config').read_text()
    for settings in ['.claude/settings.json', '.codex/hooks.json']:
        if subprocess.run(['git', 'check-ignore', '--', settings]).returncode != 1:
            sys.exit(2)
        Path(settings).parent.mkdir()
        Path(settings).write_text('hooks\\n')
    workflow = Path('.github/workflows/blackhole.yml')
    workflow.parent.mkdir(parents=True, exist_ok=True)
    Path('.blackhole').mkdir(exist_ok=True)
    Path('.blackhole/ledger').write_text('')
    workflow.write_text('judge\\n')
    print('not guarded: no GitHub origin')
    sys.exit(1)
elif sys.argv[1:] == ['ledger']:
    # The replay stages each change before it lets the ledger follow it.
    staged = subprocess.run(['git', 'diff', '--cached', '--name-only'], capture_output=True, text=True, check=True)
    if os.environ.get('LEDGER_GONE'):
        # A change that deletes the ledger stages its deletion before the ledger runs.
        subprocess.run(['git', 'rm', '-q', '--', '.blackhole/ledger'], check=True)
        if os.environ['LEDGER_GONE'] == 'link':
            # A directory link in its place still shows a ledger file through it.
            Path('elsewhere').mkdir()
            Path('elsewhere/ledger').write_text('')
            # git rm took the emptied directory with it.
            assert not Path('.blackhole').exists()
            Path('.blackhole').symlink_to('elsewhere')
        sys.exit(0)
    Path('.blackhole/ledger').write_text(f'followed {staged.stdout.split()}\\n')
    print(os.environ.get('LEDGER_SAYS', 'a.ts:1:1\\tts/no-comments'))
    sys.exit(int(os.environ.get('LEDGER_CODE', '0')))
elif sys.argv[1] == 'ci':
    args = sys.argv[2:]
    cases = json.loads(Path(JUDGE).read_text())
    head = args[args.index('--head') + 1]
    # A local run knows its heads only after replaying, so its cases are keyed by the replay subject.
    case = cases.get(head) or cases[subprocess.run(
        ['git', 'log', '-1', '--format=%s', head], capture_output=True, text=True, check=True).stdout.strip()]
    # Without a verdict, ci exits before it writes the findings file.
    if 'raw' in case:
        Path(args[args.index('--findings') + 1]).write_bytes(bytes.fromhex(case['raw']))
    elif case['records'] is not None:
        Path(args[args.index('--findings') + 1]).write_text(
            ''.join(f'{rule}\\t{path}\\t{line}\\n' for rule, path, line in case['records']))
    with Path(JUDGE).with_name('ledgers').open('a') as log:
        log.write(subprocess.run(['git', 'show', f'{head}:.blackhole/ledger'],
                                 capture_output=True, text=True).stdout)
    print('ts/no-comments fix the comment')
    print(case['local'])
    sys.exit(case['code'])
else:
    raise AssertionError(sys.argv)
"""

GH = """
import json
import sys
from pathlib import Path

args = sys.argv[1:]
if args[:3] == ['api', '-X', 'PUT'] or args[:2] == ['pr', 'create']:
    with Path(REQUESTS).open('a') as log:
        log.write(json.dumps(args) + '\\n')
if args[:3] == ['api', '-X', 'PUT']:
    sys.exit(0)
if args[0] == 'api' and args[1] == 'repos/owner/example':
    print('trunk')
    sys.exit(0)
if args[0] == 'api' and '/contents/' in args[1]:
    existing = Path(REQUESTS).with_name('workflow-sha')
    if not existing.exists():
        sys.exit('gh: Not Found (HTTP 404)')
    print(existing.read_text())
    sys.exit(0)
if args[0] == 'api':
    judge = json.loads(Path(JUDGE).read_text())
    path = args[-1]
    if '/check-runs' in path:
        case = judge[path.split('/commits/')[1].split('/')[0]]
        print(json.dumps({'check_runs': [{
            'id': case['job'], 'status': case.get('status', 'completed'), 'conclusion': case['conclusion'],
        }]}))
    else:
        job = int(path.split('/jobs/')[1].split('/')[0])
        case = next(case for case in judge.values() if case['job'] == job)
        # Real job logs color their echoed scripts, and gh refuses escape sequences without the flag.
        if '--allow-escape-sequences' not in args:
            sys.exit('the response contains terminal escape sequences; pass --allow-escape-sequences')
        print("2026-11-30T19:18:51.0Z \\x1b[36;1m  printf 'blackhole ci: no verdict: rerun'\\x1b[0m")
        print('2026-11-30T19:18:51.1Z ::stop-commands::marker')
        print(f"2026-11-30T19:18:51.2Z {case['github']}")
    sys.exit(0)
assert args[:2] == ['pr', 'create'], args
k = int(args[args.index('--head') + 1].split('/')[1].split('-')[0])
print(f'https://github.com/owner/example/pull/{k + 200}')
"""


class ForkBacktestTests(unittest.TestCase):
    def setUp(self) -> None:
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.out = self.root / "results"
        self.home = self.root / "home"
        self.home.mkdir()
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.env = environment(self.home)
        self.env["PATH"] = f"{self.bin}{os.pathsep}{self.env['PATH']}"
        self.fork = self.root / "fork.git"
        self.upstream = self.root / "upstream.git"
        self.work = self.root / "work"
        git(self.root, self.env, "init", "--bare", "-b", "main", self.fork)
        git(self.root, self.env, "init", "--bare", "-b", "main", self.upstream)
        git(self.root, self.env, "init", "-b", "main", self.work)
        self.original = self.commit("code.ts", "export const code = 0;\n", "Initial")
        self.old = self.commit("code.ts", "export const code = 1;\n", "Old (#1)")
        self.parent = self.commit("readme.md", "Docs\n", "Docs only (#2)")
        self.new = self.commit("code.ts", "export const code = 2;\n", "Fix by @someone (#3)")
        self.tip = self.commit("code.ts", "export const code = 3;\n", "Unnumbered")
        self.commit("code.ts", "export const code = 4;\n", "Past the pin (#4)")
        git(self.work, self.env, "push", self.upstream, "main")
        self.manifest = self.root / "manifest.json"
        self.manifest.write_text(json.dumps([{
            "name": "example", "upstream": str(self.upstream), "fork": "owner/example",
            "tip": self.tip, "limit": 2,
        }]))
        judge = repr(str(self.root / "judge.json"))
        self.stub("blackhole", f"JUDGE = {judge}\n{BLACKHOLE}")
        self.stub("gh", f"JUDGE = {judge}\nREQUESTS = {str(self.root / 'requests.jsonl')!r}\n{GH}")
        (self.home / "operator").touch()

    def stub(self, name: str, body: str) -> None:
        path = self.bin / name
        path.write_text(f"#!{sys.executable}\n{body}")
        path.chmod(0o755)

    def commit(self, path: str, text: str, subject: str) -> str:
        (self.work / path).write_text(text)
        git(self.work, self.env, "add", "--", path)
        git(self.work, self.env, "commit", "-m", subject)
        return git(self.work, self.env, "rev-parse", "HEAD").stdout.strip()

    def cli(self, *args: str | Path) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [sys.executable, "-I", SCRIPT, *args, "--out", self.out], cwd=self.root, env=self.env,
            capture_output=True, text=True,
        )

    def open_prs(self) -> subprocess.CompletedProcess[str]:
        return self.cli("open", "--binary", self.bin / "blackhole", "--manifest", self.manifest,
                        "--fork-url", f"example={self.fork}")

    def collect(self) -> subprocess.CompletedProcess[str]:
        return self.cli("collect", "--binary", self.bin / "blackhole", "--fork-url", f"example={self.fork}")

    def rows(self, filename: str) -> list[dict]:
        return [json.loads(line) for line in
                (self.out / "example" / filename).read_text().splitlines()]

    def requests(self) -> list[list[str]]:
        return [json.loads(line) for line in (self.root / "requests.jsonl").read_text().splitlines()]

    def judge(self, *cases: dict) -> None:
        heads = [row["head"] for row in self.rows("prs.jsonl")]
        (self.root / "judge.json").write_text(json.dumps(
            {head: {"job": 900 + n, **case} for n, (head, case) in enumerate(zip(heads, cases, strict=True))},
        ))

    def test_open_replays_selected_changes_and_uses_neutral_text(self) -> None:
        result = self.open_prs()
        self.assertEqual(result.returncode, 0, result.stderr)
        rows = self.rows("prs.jsonl")
        self.assertEqual(
            [(row["k"], row["upstream_commit"], row["base"], row["upstream_pr"], row["fork_pr"])
             for row in rows],
            [("01", self.old, self.original, 1, 201), ("02", self.new, self.parent, 3, 202)],
        )
        requests = self.requests()
        # pull_request_target runs the default branch's workflow, so the judge lands there before any pull request.
        self.assertEqual(requests[0], self.workflow_request())
        for row, request in zip(rows, requests[1:], strict=True):
            k = row["k"]
            self.assertEqual(request, [
                "pr", "create", "--repo", "owner/example", "--base", f"backtest/{k}-base",
                "--head", f"backtest/{k}-head", "--title", f"Backtest example {k}",
                "--body", "Replays an upstream change on its parent after adopting blackhole 0.0.0. "
                f"Upstream commit {row['upstream_commit']}, parent {row['base']}.",
            ])
            base, head = row["adopted_base"], row["head"]
            for sha, branch, parent, message in [
                (base, f"backtest/{k}-base", row["base"], "chore: adopt blackhole 0.0.0"),
                (head, f"backtest/{k}-head", base, f"Replay change {k}"),
            ]:
                self.assertEqual(git(self.fork, self.env, "rev-parse", branch).stdout.strip(), sha)
                self.assertEqual(
                    git(self.fork, self.env, "show", "-s", "--format=%P%n%an <%ae>%n%B", sha)
                    .stdout.strip(), f"{parent}\nBlackhole Backtest <backtest@example.invalid>\n{message}",
                )
            self.assertEqual(git(self.fork, self.env, "show", f"{head}:code.ts").stdout,
                             git(self.work, self.env, "show", f"{row['upstream_commit']}:code.ts").stdout)
            self.assertEqual(git(self.fork, self.env, "show",
                                 f"{head}:.github/workflows/blackhole.yml").stdout, "judge\n")
            # The published runs predate the ledger step, so open replays them unchanged.
            self.assertEqual(git(self.fork, self.env, "show", f"{head}:.blackhole/ledger").stdout, "")
        duplicate = self.open_prs()
        self.assertNotEqual(duplicate.returncode, 0)
        self.assertIn("prs.jsonl", duplicate.stderr)
        self.assertEqual(self.rows("prs.jsonl"), rows)

    def workflow_request(self, *sha: str) -> list[str]:
        return [
            "api", "-X", "PUT", "repos/owner/example/contents/.github/workflows/blackhole.yml",
            "-f", "message=chore: run the blackhole 0.0.0 judge", "-f", "content=anVkZ2UK", "-f", "branch=trunk",
            "-f", "committer[name]=Blackhole Backtest", "-f", "committer[email]=backtest@example.invalid", *sha,
        ]

    def test_open_replaces_a_judge_workflow_already_on_the_default_branch(self) -> None:
        (self.root / "workflow-sha").write_text("f00d")
        self.assertEqual(self.open_prs().returncode, 0)
        requests = self.requests()
        self.assertEqual(requests[0], self.workflow_request("-f", "sha=f00d"))

    def test_collect_groups_findings_by_path_and_rule_with_the_change(self) -> None:
        self.assertEqual(self.open_prs().returncode, 0)
        red = "blackhole ci: red (findings)"
        self.judge(
            {"conclusion": "success", "github": "blackhole ci: green", "local": "blackhole ci: green",
             "code": 0, "records": []},
            {"conclusion": "failure", "github": red, "local": red, "code": 1, "records": [
                ["ts/no-comments", "code.ts", 1], ["ts/no-comments", "code.ts", 3], ["ts/other", "code.ts", 2],
            ]},
        )
        result = self.collect()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            [(row["k"], row["state"], row["verdict"], row["gates"]) for row in self.rows("verdicts.jsonl")],
            [("01", "green", "blackhole ci: green", []), ("02", "red", red, ["findings"])],
        )
        groups = self.rows("groups.jsonl")
        head = self.rows("prs.jsonl")[1]["head"][:12]
        self.assertEqual(
            [(group["id"], group["k"], group["path"], group["rule"], group["lines"]) for group in groups],
            [(f"example-02-{head}-ts/no-comments-code.ts", "02", "code.ts", "ts/no-comments", [1, 3]),
             (f"example-02-{head}-ts/other-code.ts", "02", "code.ts", "ts/other", [2])],
        )
        self.assertIn("+export const code = 2;", groups[0]["diff"])
        self.assertNotIn("blackhole.yml", groups[0]["diff"])

    def test_collect_records_a_run_without_a_verdict(self) -> None:
        self.assertEqual(self.open_prs().returncode, 0)
        rerun = "blackhole ci: no verdict: rerun"
        self.judge(
            {"conclusion": "success", "github": "blackhole ci: green", "local": "blackhole ci: green",
             "code": 0, "records": []},
            {"conclusion": "failure", "github": rerun, "local": rerun, "code": 75, "records": None},
        )
        result = self.collect()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual([(row["k"], row["state"], row["verdict"]) for row in self.rows("verdicts.jsonl")],
                         [("01", "green", "blackhole ci: green"), ("02", "no_verdict", rerun)])
        self.assertEqual(self.rows("groups.jsonl"), [])

    def test_collect_refuses_a_local_verdict_that_differs_from_github(self) -> None:
        self.assertEqual(self.open_prs().returncode, 0)
        self.judge(
            {"conclusion": "success", "github": "blackhole ci: green", "local": "blackhole ci: green",
             "code": 0, "records": []},
            {"conclusion": "success", "github": "blackhole ci: green",
             "local": "blackhole ci: red (findings)", "code": 1, "records": [["ts/x", "code.ts", 1]]},
        )
        result = self.collect()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("change 02", result.stderr)
        self.assertFalse((self.out / "example" / "groups.jsonl").exists())

    def test_collect_refuses_a_judge_that_has_not_finished(self) -> None:
        self.assertEqual(self.open_prs().returncode, 0)
        green = {"conclusion": None, "github": "", "local": "blackhole ci: green", "code": 0, "records": []}
        self.judge({**green, "status": "in_progress"}, green)
        result = self.collect()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("not finished", result.stderr)

    def test_report_counts_false_positives_per_rule(self) -> None:
        self.assertEqual(self.open_prs().returncode, 0)
        red = "blackhole ci: red (findings)"
        waiting = "blackhole ci: red (findings); waiting (protected)"
        self.judge(
            {"conclusion": "failure", "github": waiting, "local": waiting, "code": 1,
             "records": [["ts/no-comments", "code.ts", 1]]},
            {"conclusion": "failure", "github": red, "local": red, "code": 1,
             "records": [["ts/no-comments", "code.ts", 1], ["ts/other", "code.ts", 2]]},
        )
        self.assertEqual(self.collect().returncode, 0)
        labels = self.root / "labels.json"
        first, second = (row["head"][:12] for row in self.rows("prs.jsonl"))
        partial = {
            f"example-01-{first}-ts/no-comments-code.ts": {"label": "true-positive", "reason": "adds a comment"},
            f"example-02-{second}-ts/no-comments-code.ts": {"label": "false-positive", "reason": "license header"},
        }
        labels.write_text(json.dumps(partial))
        missing = self.cli("report", "--labels", labels)
        self.assertNotEqual(missing.returncode, 0)
        self.assertIn(f"example-02-{second}-ts/other-code.ts", missing.stderr)
        labels.write_text(json.dumps({**partial, f"example-02-{second}-ts/other-code.ts": {"label": "maybe", "reason": "unsure"}}))
        self.assertNotEqual(self.cli("report", "--labels", labels).returncode, 0)
        labels.write_text(json.dumps({**partial, f"example-02-{second}-ts/other-code.ts": {"label": "true-positive", "reason": "real"}}))
        result = self.cli("report", "--labels", labels)
        self.assertEqual(result.returncode, 0, result.stderr)
        summary = json.loads((self.out / "summary.json").read_text())
        self.assertEqual(summary["projects"], {
            "example": {"judged": 2, "green": 0, "red": 2, "waiting": 0, "no verdict": 0},
        })
        self.assertEqual(summary["rules"], {
            "ts/no-comments": {"flagged": 2, "false_positives": 1, "false_positive_rate": 0.5},
            "ts/other": {"flagged": 1, "false_positives": 0, "false_positive_rate": 0.0},
        })
        self.assertEqual(summary["gates"], {"protected": 1})
        self.assertIn("| ts/no-comments | 2 | 1 | 50% |", (self.out / "report.md").read_text())


    def test_local_replays_and_judges_each_change_without_a_fork(self) -> None:
        red = "blackhole ci: red (findings)"
        (self.root / "judge.json").write_text(json.dumps({
            "Replay change 01": {"local": "blackhole ci: green", "code": 0, "records": []},
            "Replay change 02": {"local": red, "code": 1, "records": [
                ["ts/no-comments", "code.ts", 3], ["ts/no-comments", "code.ts", 1]]},
        }))
        result = self.cli("local", "--binary", self.bin / "blackhole", "--manifest", self.manifest)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse((self.root / "requests.jsonl").exists())
        self.assertEqual(git(self.fork, self.env, "for-each-ref").stdout, "")
        verdicts = self.rows("verdicts.jsonl")
        self.assertEqual([(row["k"], row["state"], row["verdict"], row["gates"]) for row in verdicts],
                         [("01", "green", "blackhole ci: green", []), ("02", "red", red, ["findings"])])
        groups = self.rows("groups.jsonl")
        head = verdicts[1]["head"][:12]
        self.assertEqual([(group["id"], group["path"], group["rule"], group["lines"]) for group in groups],
                         [(f"example-02-{head}-ts/no-comments-code.ts", "code.ts", "ts/no-comments", [1, 3])])
        self.assertIn("+export const code = 2;", groups[0]["diff"])
        self.assertNotIn("blackhole.yml", groups[0]["diff"])
        labels = self.root / "labels.json"
        labels.write_text(json.dumps({groups[0]["id"]: {"label": "true-positive", "reason": "adds comments"}}))
        report = self.cli("report", "--labels", labels)
        self.assertEqual(report.returncode, 0, report.stderr)
        self.assertIn("| ts/no-comments | 1 | 0 | 0% |", (self.out / "report.md").read_text())

    def test_open_installs_the_adopted_judge_when_the_first_change_deletes_it(self) -> None:
        (self.work / ".github" / "workflows").mkdir(parents=True)
        self.commit(".github/workflows/blackhole.yml", "judge\n", "Adopt (#5)")
        git(self.work, self.env, "rm", "-q", ".github/workflows/blackhole.yml")
        tip = self.commit("code.ts", "export const code = 5;\n", "Drop the judge (#6)")
        git(self.work, self.env, "push", self.upstream, "main")
        self.manifest.write_text(json.dumps([{
            "name": "example", "upstream": str(self.upstream), "fork": "owner/example", "tip": tip, "limit": 1,
        }]))
        result = self.open_prs()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.requests()[0], self.workflow_request())

    def test_open_adopts_a_project_that_ignores_the_agent_settings(self) -> None:
        self.commit(".gitignore", ".claude\n.codex/\n", "Ignore agent settings")
        tip = self.commit("code.ts", "export const code = 5;\n", "Change code (#5)")
        git(self.work, self.env, "push", self.upstream, "main")
        self.manifest.write_text(json.dumps([{
            "name": "example", "upstream": str(self.upstream), "fork": "owner/example", "tip": tip, "limit": 1,
        }]))
        result = self.open_prs()
        self.assertEqual(result.returncode, 0, result.stderr)
        for side in ("base", "head"):
            for path in (".claude/settings.json", ".codex/hooks.json"):
                self.assertEqual(git(self.fork, self.env, "show", f"backtest/01-{side}:{path}").stdout, "hooks\n")
        self.assertEqual(git(self.fork, self.env, "show", "backtest/01-base:.gitignore").stdout, ".claude\n.codex/\n")

    def test_local_lets_the_ledger_follow_each_change_before_committing_it(self) -> None:
        green = {"local": "blackhole ci: green", "code": 0, "records": []}
        (self.root / "judge.json").write_text(json.dumps({"Replay change 01": green, "Replay change 02": green}))
        # A ledger that refuses to shrink because the change adds findings still leaves the change to the judge.
        self.env["LEDGER_CODE"] = "1"
        result = self.cli("local", "--binary", self.bin / "blackhole", "--manifest", self.manifest)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.root / "ledgers").read_text().splitlines(),
                         ["followed ['code.ts']", "followed ['code.ts']"])

    def test_local_judges_a_change_that_deletes_the_ledger(self) -> None:
        green = {"local": "blackhole ci: green", "code": 0, "records": []}
        for gone in ["file", "link"]:
            with self.subTest(gone):
                # A local run refuses an --out that already exists.
                shutil.rmtree(self.out, ignore_errors=True)
                (self.root / "judge.json").write_text(json.dumps({"Replay change 01": green, "Replay change 02": green}))
                self.env["LEDGER_GONE"] = gone
                result = self.cli("local", "--binary", self.bin / "blackhole", "--manifest", self.manifest)
                self.assertEqual(result.returncode, 0, result.stderr)

    def test_local_fails_when_the_ledger_cannot_run(self) -> None:
        (self.root / "judge.json").write_text(json.dumps({}))
        self.env["LEDGER_CODE"] = "2"
        result = self.cli("local", "--binary", self.bin / "blackhole", "--manifest", self.manifest)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("change 01", result.stderr)

    def test_local_fails_when_the_ledger_did_not_follow_the_change(self) -> None:
        stale = {"local": "blackhole ci: red (findings, ledger)", "code": 1, "records": []}
        (self.root / "judge.json").write_text(json.dumps({"Replay change 01": stale}))
        self.env["LEDGER_CODE"] = "1"
        self.env["LEDGER_SAYS"] = "blackhole: blackhole.toml: unquoted keys cannot be empty"
        result = self.cli("local", "--binary", self.bin / "blackhole", "--manifest", self.manifest)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("change 01: the ledger did not follow the change: blackhole ci: red (findings, ledger)",
                      result.stderr)

    def test_local_keeps_going_when_an_overage_names_a_file_like_an_error(self) -> None:
        green = {"local": "blackhole ci: green", "code": 0, "records": []}
        (self.root / "judge.json").write_text(json.dumps({"Replay change 01": green, "Replay change 02": green}))
        self.env["LEDGER_CODE"] = "1"
        self.env["LEDGER_SAYS"] = "blackhole: notes.ts:1:1 ts/no-comments"
        result = self.cli("local", "--binary", self.bin / "blackhole", "--manifest", self.manifest)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_local_fails_on_a_judge_that_crashes(self) -> None:
        (self.root / "judge.json").write_text(json.dumps({
            "Replay change 01": {"local": "blackhole ci: green", "code": 0, "records": []},
            "Replay change 02": {"local": "error: unexpected argument", "code": 2, "records": None},
        }))
        result = self.cli("local", "--binary", self.bin / "blackhole", "--manifest", self.manifest)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("change 02", result.stderr)
        self.assertIn("error: unexpected argument", result.stderr)
        self.assertFalse((self.out / "example" / "verdicts.jsonl").exists())

    def test_local_names_the_change_when_a_crashed_judge_leaves_partial_findings(self) -> None:
        (self.root / "judge.json").write_text(json.dumps({
            "Replay change 01": {"local": "error: crashed", "code": 2, "records": None, "raw": "ff"},
        }))
        result = self.cli("local", "--binary", self.bin / "blackhole", "--manifest", self.manifest)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("change 01", result.stderr)

    def test_local_refuses_a_dangling_link_as_out(self) -> None:
        self.out.symlink_to(self.root / "missing")
        result = self.cli("local", "--binary", self.bin / "blackhole", "--manifest", self.manifest)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse((self.root / "missing").exists())

    def test_local_refuses_a_project_name_that_is_not_one_directory(self) -> None:
        for name in ("../outside", "org/repo", ".."):
            self.manifest.write_text(json.dumps([{
                "name": name, "upstream": str(self.upstream), "fork": "owner/example", "tip": self.tip, "limit": 2,
            }]))
            result = self.cli("local", "--binary", self.bin / "blackhole", "--manifest", self.manifest)
            self.assertNotEqual(result.returncode, 0, name)
            self.assertIn(repr(name), result.stderr)
            self.assertFalse(self.out.exists(), name)
            self.assertFalse((self.root / "outside").exists())

    def test_local_refuses_an_out_that_already_exists(self) -> None:
        (self.out / "other").mkdir(parents=True)
        (self.out / "other" / "verdicts.jsonl").write_text("")
        result = self.cli("local", "--binary", self.bin / "blackhole", "--manifest", self.manifest)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(str(self.out), result.stderr)
        self.assertFalse((self.out / "example").exists())


if __name__ == "__main__":
    unittest.main()
