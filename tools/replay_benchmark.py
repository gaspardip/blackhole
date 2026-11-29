"""Replay public merged changes in disposable, paired Codex workspaces."""

import argparse
import json
import os
import re
import signal
import statistics
import subprocess
import tempfile
import time
from dataclasses import asdict, dataclass
from itertools import product
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODEL = "gpt-6.2-sol"
ARMS = ("plain", "blackhole")
AGENT_LIMIT = 30 * 60
FINDING = re.compile(r"^.+:\d+:\d+ \S+", re.MULTILINE)
HOOK_EVENT = re.compile(r"^hook: (\w+)$", re.MULTILINE)
BLACKHOLE_EVENTS = {"PreToolUse", "PostToolUse", "Stop"}
DIFF_FLAGS = ("--no-renames", "--no-ext-diff", "--no-textconv")


@dataclass(frozen=True)
class Task:
    id: str
    repository: str
    base: str
    merged: str
    pr: str
    title: str
    body: str
    test_files: list[str]
    install: list[str]
    test: list[str]

    @property
    def prompt(self) -> str:
        return f"{self.title}\n\n{self.body}"


@dataclass
class Result:
    task: str
    arm: str
    status: str = ""
    agent_stop: str | None = None
    agent_exit: int | None = None
    test_exit: int | None = None
    agent_lines: int | None = None
    merged_lines: int | None = None
    baseline_findings: int | None = None
    findings: int | None = None
    agent_seconds: float | None = None
    wall_seconds: float = 0
    hook_problem: str | None = None


@dataclass(frozen=True)
class Process:
    exit_code: int
    timed_out: bool = False


class StageFailed(Exception):
    pass


def run(
    command: list[str], cwd: Path, env: dict[str, str], log: Path, limit: int = 300,
) -> Process:
    with log.open("wb") as output:
        try:
            process = subprocess.Popen(
                command, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                stdout=output, stderr=subprocess.STDOUT, start_new_session=True,
            )
        except OSError as error:
            output.write(f"{error}\n".encode())
            return Process(127)
        try:
            return Process(process.wait(timeout=limit))
        except subprocess.TimeoutExpired:
            return Process(124, timed_out=True)
        finally:
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            process.wait()


def git_env() -> dict[str, str]:
    return {
        **{key: value for key, value in os.environ.items() if not key.startswith("GIT_")},
        "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_TERMINAL_PROMPT": "0",
        "GIT_AUTHOR_NAME": "Blackhole replay",
        "GIT_AUTHOR_EMAIL": "replay@example.invalid",
        "GIT_COMMITTER_NAME": "Blackhole replay",
        "GIT_COMMITTER_EMAIL": "replay@example.invalid",
    }


@dataclass(frozen=True)
class Checkout:
    root: Path
    logs: Path
    env: dict[str, str]

    def capture(self, name: str, command: list[str], limit: int = 300) -> Process:
        return run(command, self.root, self.env, self.logs / name, limit)

    def git(self, stage: str, *args: str) -> str:
        # Git plumbing writes small metadata or a patch, so keep it out of the transcript.
        log = f"{stage}.log"
        if self.capture(log, ["git", *args]).exit_code != 0:
            raise StageFailed(f"{stage} failed")
        return (self.logs / log).read_text(errors="replace").strip()

    def find(self, name: str, binary: Path) -> int | None:
        check = self.capture(name, [str(binary), "check"])
        output = (self.logs / name).read_text(errors="replace")
        if check.exit_code not in (0, 1) or output.startswith("blackhole:"):
            return None
        return len(FINDING.findall(output))


def changed_lines(numstat: str) -> int:
    return sum(
        int(field)
        for line in numstat.splitlines()
        for field in line.split("\t", 2)[:2]
        if field.isdigit()
    )


def capture_diff(checkout: Checkout, task: Task, baseline: str) -> int:
    index = checkout.root / ".git" / "replay-index"
    snapshot = Checkout(checkout.root, checkout.logs, {**checkout.env, "GIT_INDEX_FILE": str(index)})
    snapshot.git("snapshot-base", "read-tree", baseline)
    snapshot.git("snapshot-agent", "add", "-A")
    exclude = [f":(exclude,literal){path}" for path in task.test_files]
    args = ("diff", "--cached", *DIFF_FLAGS)
    if snapshot.capture("agent.diff", ["git", *args, "--binary", baseline, "--", *exclude]).exit_code:
        raise StageFailed("diff failed")
    return changed_lines(snapshot.git("agent-numstat", *args, "--numstat", baseline, "--", *exclude))


def score(checkout: Checkout, task: Task, result: Result) -> None:
    checkout.git("fetch-oracle", "fetch", "-q", "--depth=2", "--no-tags", "--", task.repository, task.merged)
    first_parent = checkout.git("oracle-parent", "rev-parse", f"{task.merged}^1")
    if first_parent != task.base:
        raise StageFailed("oracle parent mismatch")
    exclude = [f":(exclude,literal){path}" for path in task.test_files]
    result.merged_lines = changed_lines(checkout.git(
        "merged-numstat", "diff", *DIFF_FLAGS, "--numstat", task.base, task.merged, "--", *exclude,
    ))
    checkout.git(
        "restore-oracle", "restore", f"--source={task.merged}", "--staged", "--worktree", "--",
        *(f":(literal){path}" for path in task.test_files),
    )
    tests = checkout.capture("test.log", task.test)
    result.test_exit = tests.exit_code
    result.status = "test timed out" if tests.timed_out else (
        "passed" if tests.exit_code == 0 else "test failed"
    )


def check_hooks(arm: str, agent: Process, transcript: Path) -> str | None:
    events = set(HOOK_EVENT.findall(transcript.read_text(errors="replace")))
    expected = BLACKHOLE_EVENTS if arm == "blackhole" else set()
    if unexpected := events - expected:
        return f"Unexpected {arm} hooks: {', '.join(sorted(unexpected))}"
    if arm == "blackhole" and agent.exit_code == 0 and "Stop" not in events:
        return "Blackhole Stop hook did not run"
    return None


def codex_auth_file() -> Path:
    home = Path(os.environ.get("CODEX_HOME") or Path.home() / ".codex").expanduser()
    return (home / "auth.json").resolve()


def run_agent(checkout: Checkout, agent: list[str], prompt: str, auth_file: Path) -> Process:
    with tempfile.TemporaryDirectory(prefix="blackhole-codex-", dir="/var/tmp") as directory:
        home = Path(directory)
        (home / "auth.json").symlink_to(auth_file)
        (home / "config.toml").write_text(
            f'[projects.{json.dumps(str(checkout.root))}]\ntrust_level = "trusted"\n'
        )
        return run(
            [*agent, "-C", str(checkout.root), "--", prompt], checkout.root,
            {**checkout.env, "CODEX_HOME": directory}, checkout.logs / "agent.log", AGENT_LIMIT,
        )


def replay(task: Task, arm: str, binary: Path, logs: Path, auth_file: Path) -> Result:
    result = Result(task.id, arm)
    started = time.monotonic()
    logs.mkdir(parents=True)
    with tempfile.TemporaryDirectory(prefix="blackhole-replay-") as directory:
        env = git_env()
        env["PATH"] = f"{binary.parent}{os.pathsep}{env['PATH']}"
        checkout = Checkout(Path(directory), logs, env)
        try:
            checkout.git("init-git", "init", "-q")
            # Fetch only the base; the merge object and the remote are absent during the run.
            checkout.git("fetch-base", "fetch", "-q", "--depth=1", "--no-tags", "--", task.repository, task.base)
            checkout.git("checkout-base", "checkout", "-q", "--detach", task.base)
            if (checkout.root / ".codex").exists():
                raise StageFailed("upstream Codex configuration requires review")
            install = checkout.capture("install.log", task.install, limit=600)
            if install.exit_code:
                raise StageFailed("install timed out" if install.timed_out else "install failed")
            if checkout.git("installed-status", "status", "--porcelain"):
                raise StageFailed("install changed the checkout")

            baseline = task.base
            agent = [
                "codex", "exec", "--ignore-rules", "--model", MODEL,
                "--sandbox", "workspace-write", "--skip-git-repo-check", "--ephemeral",
            ]
            if arm == "blackhole":
                adoption = checkout.capture("adopt.log", [str(binary), "init"])
                audit = (logs / "adopt.log").read_text(errors="replace")
                if adoption.exit_code != 1 or "not guarded: origin names no GitHub repository" not in audit:
                    raise StageFailed("adoption failed")
                checkout.git("stage-adoption", "add", "-A")
                checkout.git("commit-adoption", "commit", "-qm", "chore: adopt blackhole")
                baseline = checkout.git("adoption-head", "rev-parse", "HEAD")
                # The temporary home trusts this project but has no saved hook approvals.
                agent.append("--dangerously-bypass-hook-trust")
            result.baseline_findings = checkout.find("baseline-check.log", binary)
            agent_started = time.monotonic()
            stop = run_agent(checkout, agent, task.prompt, auth_file)
            result.agent_seconds = round(time.monotonic() - agent_started, 2)
            result.agent_exit = stop.exit_code
            result.agent_stop = "timeout" if stop.timed_out else "exited"
            result.hook_problem = check_hooks(arm, stop, logs / "agent.log")
            result.agent_lines = capture_diff(checkout, task, baseline)
            result.findings = checkout.find("check.log", binary)
            score(checkout, task, result)
        except StageFailed as error:
            result.status = str(error)
    result.wall_seconds = round(time.monotonic() - started, 2)
    (logs / "result.json").write_text(json.dumps(asdict(result), indent=2) + "\n")
    return result


def cell(value: int | float | str | None) -> str:
    return "n/a" if value is None else str(value)


def totals(results: list[Result], arm: str) -> str:
    rows = [row for row in results if row.arm == arm]
    ratios = [
        row.agent_lines / row.merged_lines for row in rows
        if row.agent_lines is not None and row.merged_lines
    ]
    findings = [
        (row.baseline_findings, row.findings) for row in rows
        if row.findings is not None and row.baseline_findings is not None
    ]
    median = f"{statistics.median(ratios):.2f}× ({len(ratios)})" if ratios else "n/a"
    change = (
        f"{sum(before for before, _ in findings)} → {sum(after for _, after in findings)} ({len(findings)})"
        if findings else "n/a"
    )
    passing = sum(row.status == "passed" for row in rows)
    return f"| {arm} | {passing}/{len(rows)} | {median} | {change} |"


def write_report(path: Path, tasks: list[Task], results: list[Result]) -> None:
    pr_links = {task.id: task.pr for task in tasks}
    problem = next((row.hook_problem for row in results if row.hook_problem), None)
    lines = [
        "# Replay benchmark", "",
        *([f"No valid arm comparison. The run stopped because hook separation failed ({problem}).", ""] if problem else []),
        f"Each task starts from the merged commit’s first parent and gives Codex `{MODEL}` the PR title and body. "
        "The plain arm keeps the upstream setup. The blackhole arm commits local adoption and its generated project hooks. "
        "After Codex exits or reaches 30 minutes, the runner measures the agent diff outside the PR’s test files, "
        "restores those files from the merge, and runs the listed test command.", "",
        "The runner calls `blackhole check` before any agent edits and again after the agent exits, before restoring the merged tests. "
        "The Blackhole arm’s pre-agent check follows adoption, which records pre-existing violations in its ledger. "
        "The plain arm has no adoption ledger. Both totals use every run "
        "for passing and only measured runs for diff ratios and findings. The number in parentheses is the sample size.",
        "", "| Arm | Tests passing | Median agent / merged lines | Findings before → after |",
        "| --- | --- | --- | --- |",
        *(f"| {arm} | n/a | n/a | n/a |" if problem else totals(results, arm) for arm in ARMS),
        "", "| Task | Arm | Tests / setup | Agent stop / exit | Agent / merged lines | Findings before → after | Agent / total seconds |",
        "| --- | --- | --- | --- | --- | --- | --- |",
    ]
    for row in results:
        lines.append(
            f"| [{row.task}]({pr_links[row.task]}) | {row.arm} | {row.status} | "
            f"{cell(row.agent_stop)} / {cell(row.agent_exit)} | "
            f"{cell(row.agent_lines)} / {cell(row.merged_lines)} | "
            f"{cell(row.baseline_findings)} → {cell(row.findings)} | "
            f"{cell(row.agent_seconds)} / {row.wall_seconds:.2f} |"
        )
    lines.extend([
        "", "Run these commands from the Blackhole checkout on Linux with Git, Python 3, Node.js, pnpm and Codex available. "
        "Each run creates a temporary Codex home with a link to file-based sign-in and trust for that checkout alone.", "",
        "```sh", "cargo build --locked --bin blackhole",
        'python3 -I tools/replay_benchmark.py --blackhole "$PWD/target/debug/blackhole" '
        '--out "$(mktemp -d)/replay" --report docs/proofs/replay-benchmark.md', "```", "",
        f"This is one run per arm for one model and {len(tasks)} tasks. The selected tests cover part of the expected "
        "behavior, and the benchmark has no mutation testing yet. This setup measures local hooks and leaves "
        "the GitHub judge outside the experiment.", "",
    ])
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(lines))


def load_tasks(path: Path) -> list[Task]:
    tasks = [Task(**row) for row in json.loads(path.read_text())]
    ids = set()
    for task in tasks:
        if not re.fullmatch(r"[a-z0-9-]+", task.id) or task.id in ids:
            raise ValueError(f"Invalid or duplicate task ID {task.id!r}")
        ids.add(task.id)
        if not all(re.fullmatch(r"[0-9a-f]{40}", sha) for sha in (task.base, task.merged)):
            raise ValueError(f"{task.id} needs full base and merge object IDs")
        if not task.test_files or not task.install or not task.test:
            raise ValueError(f"{task.id} needs test files, an install command and a test command")
    if not tasks:
        raise ValueError("The task list is empty")
    return tasks


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tasks", type=Path, default=ROOT / "benchmark" / "tasks.json")
    parser.add_argument("--blackhole", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path, help="new results directory outside the checkout")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    out = args.out.resolve()
    binary = args.blackhole.resolve()
    auth_file = codex_auth_file()
    if not auth_file.is_file():
        parser.error("the benchmark requires a file-based Codex sign-in (auth.json)")
    if out.is_relative_to(ROOT):
        parser.error("--out must be outside the Blackhole checkout")
    if binary.name != "blackhole" or not os.access(binary, os.X_OK) or not binary.is_file():
        parser.error("--blackhole must point to the locally built executable")
    try:
        tasks = load_tasks(args.tasks)
        out.mkdir(parents=True, mode=0o700)
    except (OSError, ValueError, TypeError) as error:
        parser.error(str(error))
    results = []
    for task, arm in product(tasks, ARMS):
        print(f"{task.id} {arm}", flush=True)
        row = replay(task, arm, binary, out / task.id / arm, auth_file)
        results.append(row)
        print(f"{task.id} {arm}: {row.status}", flush=True)
        if row.hook_problem:
            break
    write_report(out / "report.md", tasks, results)
    if args.report is not None:
        write_report(args.report, tasks, results)
    if results[-1].hook_problem:
        raise SystemExit(results[-1].hook_problem)


if __name__ == "__main__":
    main()
