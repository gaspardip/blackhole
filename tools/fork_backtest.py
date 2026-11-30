"""Replay merged upstream changes as pull requests in forks, collect the judge's verdicts and report labels."""
import argparse
import base64
import json
import os
import re
import sys
import tempfile
from collections import Counter, defaultdict
from dataclasses import asdict, dataclass
from pathlib import Path

# python3 -I leaves the script's directory off the path; only this repository's tools directory is added.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from backtest import STATES, VERDICT_GATES, CommandError, environment, git, run

PULL = re.compile(r"\(#(\d+)\)$")
SOURCE = (".ts", ".tsx", ".mts", ".cts", ".js", ".mjs", ".cjs", ".jsx")
LOGGED_VERDICT = re.compile(r"^\S+ (blackhole ci: .*)$")
LABELS = {"true-positive", "false-positive"}


@dataclass(frozen=True)
class Project:
    name: str
    upstream: str
    fork: str
    tip: str
    limit: int


@dataclass(frozen=True)
class Pull:
    k: str
    fork: str
    upstream_commit: str
    upstream_pr: int
    base: str
    adopted_base: str
    head: str
    fork_pr: int


def operator_environment() -> dict[str, str]:
    # Pushes and gh calls need the operator's credentials; only git's per-command overrides are dropped.
    return {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}


def select(clone: Path, env: dict[str, str], project: Project) -> list[tuple[str, str, int]]:
    """The newest numbered changes touching source, oldest first, as (commit, first parent, PR)."""
    changes = []
    log = git(clone, env, "log", "--first-parent", "--format=%H%x09%P%x09%s", project.tip, "--").stdout
    for row in log.splitlines():
        commit, parents, subject = row.split("\t", 2)
        number = PULL.search(subject)
        if not number or not parents:
            continue
        base = parents.split()[0]
        paths = git(clone, env, "diff", "--name-only", "-z", base, commit, "--").stdout.split("\0")
        if any(path.endswith(SOURCE) for path in paths):
            changes.append((commit, base, int(number[1])))
            if len(changes) == project.limit:
                break
    return changes[::-1]


def adopt(clone: Path, env: dict[str, str], binary: Path, version: str) -> str:
    init = run(clone, env, binary, "init", check=False)
    output = init.stdout.splitlines()
    # The clone has no GitHub origin, so init adopts it and then reports it unguarded.
    if init.returncode != 1 or not output or not output[-1].startswith("not guarded: "):
        raise CommandError(clone, init)
    git(clone, env, "add", "-A")
    git(clone, env, "commit", "-q", "-m", f"chore: adopt blackhole {version}")
    return git(clone, env, "rev-parse", "HEAD").stdout.strip()


def install_judge(clone: Path, env: dict[str, str], fork: str, version: str) -> None:
    """Puts init's judge workflow on the fork's default branch, replacing any older copy."""
    path = ".github/workflows/blackhole.yml"
    branch = run(clone, env, "gh", "api", f"repos/{fork}", "--jq", ".default_branch").stdout.strip()
    existing = run(clone, env, "gh", "api", f"repos/{fork}/contents/{path}?ref={branch}", "--jq", ".sha", check=False)
    if existing.returncode != 0 and "HTTP 404" not in existing.stdout:
        raise CommandError(clone, existing)
    replace = ("-f", f"sha={existing.stdout.strip()}") if existing.returncode == 0 else ()
    run(clone, env, "gh", "api", "-X", "PUT", f"repos/{fork}/contents/{path}",
        "-f", f"message=chore: run the blackhole {version} judge",
        "-f", f"content={base64.b64encode((clone / path).read_bytes()).decode()}", "-f", f"branch={branch}",
        "-f", "committer[name]=Blackhole Backtest", "-f", "committer[email]=backtest@example.invalid",
        "-f", "author[name]=Blackhole Backtest", "-f", "author[email]=backtest@example.invalid", *replace)


def open_project(project: Project, binary: Path, version: str, url: str, rows: Path) -> None:
    operator = operator_environment()
    with tempfile.TemporaryDirectory() as scratch:
        home = Path(scratch) / "home"
        home.mkdir()
        env = environment(home)
        clone = Path(scratch) / "clone"
        git(Path(scratch), env, "clone", "-q", "--no-checkout", project.upstream, clone)
        git(clone, env, "remote", "remove", "origin")
        changes = select(clone, env, project)
        if len(changes) < project.limit:
            raise RuntimeError(f"{project.name} has only {len(changes)} qualifying changes before {project.tip}")
        for n, (commit, base, number) in enumerate(changes, 1):
            k = f"{n:02}"
            git(clone, env, "checkout", "-q", "--force", "--detach", base)
            git(clone, env, "clean", "-q", "-ffdx")
            adopted = adopt(clone, env, binary, version)
            if n == 1:
                # pull_request_target runs the default branch's workflow file, never the pull request base's.
                install_judge(clone, operator, project.fork, version)
            mainline = ("-m", "1") if len(git(clone, env, "rev-parse", f"{commit}^@").stdout.split()) > 1 else ()
            git(clone, env, "cherry-pick", "--no-commit", *mainline, commit)
            git(clone, env, "commit", "-q", "--allow-empty", "-m", f"Replay change {k}")
            head = git(clone, env, "rev-parse", "HEAD").stdout.strip()
            git(clone, operator, "push", "-q", url,
                f"{adopted}:refs/heads/backtest/{k}-base", f"{head}:refs/heads/backtest/{k}-head")
            # Fork text names no upstream issue, pull request or person, so nothing reaches the upstream project.
            created = run(clone, operator, "gh", "pr", "create", "--repo", project.fork,
                          "--base", f"backtest/{k}-base", "--head", f"backtest/{k}-head",
                          "--title", f"Backtest {project.name} {k}",
                          "--body", f"Replays an upstream change on its parent after adopting blackhole {version}. "
                          f"Upstream commit {commit}, parent {base}.")
            fork_pr = int(created.stdout.strip().splitlines()[-1].rsplit("/pull/", 1)[1])
            pull = Pull(k, project.fork, commit, number, base, adopted, head, fork_pr)
            with rows.open("a", encoding="utf-8") as file:
                file.write(json.dumps(asdict(pull)) + "\n")


def judged_on_github(fork: str, pull: Pull) -> tuple[str, str]:
    """The conclusion and verdict line of the newest judge run on the pull request's head."""
    operator = operator_environment()
    response = run(Path.cwd(), operator, "gh", "api", f"repos/{fork}/commits/{pull.head}/check-runs?check_name=blackhole")
    runs = json.loads(response.stdout)["check_runs"]
    if not runs:
        raise RuntimeError(f"change {pull.k}: no judge run on {pull.head}")
    latest = max(runs, key=lambda check: check["id"])
    if latest["status"] != "completed":
        raise RuntimeError(f"change {pull.k}: the judge has not finished")
    log = run(Path.cwd(), operator, "gh", "api", "--allow-escape-sequences",
              f"repos/{fork}/actions/jobs/{latest['id']}/logs").stdout
    verdicts = [match[1] for line in log.splitlines() if (match := LOGGED_VERDICT.match(line))]
    if not verdicts:
        raise RuntimeError(f"change {pull.k}: the judge log has no verdict")
    return latest["conclusion"], verdicts[-1]


def collect_project(directory: Path, binary: Path, url: str) -> None:
    pulls = [Pull(**json.loads(line)) for line in (directory / "prs.jsonl").read_text().splitlines()]
    verdicts, groups = [], []
    with tempfile.TemporaryDirectory() as scratch:
        home = Path(scratch) / "home"
        home.mkdir()
        env = environment(home)
        repo = Path(scratch) / "fork.git"
        git(Path(scratch), env, "init", "-q", "--bare", repo)
        git(repo, operator_environment(), "fetch", "-q", "--no-tags", url, "+refs/heads/backtest/*:refs/heads/backtest/*")
        for pull in pulls:
            for side, sha in (("base", pull.adopted_base), ("head", pull.head)):
                if git(repo, env, "rev-parse", f"refs/heads/backtest/{pull.k}-{side}").stdout.strip() != sha:
                    raise RuntimeError(f"change {pull.k}: backtest/{pull.k}-{side} moved since it was opened")
            conclusion, remote = judged_on_github(pull.fork, pull)
            records = Path(scratch) / f"{pull.k}.tsv"
            local = run(repo, env, binary, "ci", "--base", pull.adopted_base, "--head", pull.head,
                        "--findings", records, check=False)
            state = STATES.get(local.returncode, "error")
            line = local.stdout.removesuffix("\n").rpartition("\n")[2]
            if line != remote or (conclusion == "success") != (state == "green"):
                raise RuntimeError(f"change {pull.k}: GitHub judged {conclusion} with {remote!r}, the local run {line!r}")
            match = VERDICT_GATES.fullmatch(line)
            gates = [gate for group in match.groups() if group for gate in group.split(", ")] if match else []
            verdicts.append({"k": pull.k, "head": pull.head, "fork_pr": pull.fork_pr, "state": state,
                             "verdict": line, "gates": gates})
            lines: defaultdict[tuple[str, str], list[int]] = defaultdict(list)
            for record in records.read_text().splitlines():
                rule, path, number = record.split("\t")
                lines[path, rule].append(int(number))
            for n, ((path, rule), numbers) in enumerate(sorted(lines.items()), 1):
                diff = git(repo, env, "diff", pull.adopted_base, pull.head, "--", path).stdout
                groups.append({"id": f"{directory.name}-{pull.k}-{n}", "k": pull.k, "path": path, "rule": rule,
                               "lines": sorted(numbers), "diff": diff})
    write_rows(directory / "verdicts.jsonl", verdicts)
    write_rows(directory / "groups.jsonl", groups)


def write_rows(path: Path, rows: list[dict]) -> None:
    path.write_text("".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8")


def read_rows(path: Path) -> list[dict]:
    return [json.loads(line) for line in path.read_text().splitlines()]


def report(out: Path, labels_file: Path) -> None:
    labels = json.loads(labels_file.read_text())
    projects, groups = {}, []
    gates: Counter[str] = Counter()
    for directory in sorted(path.parent for path in out.glob("*/verdicts.jsonl")):
        verdicts = read_rows(directory / "verdicts.jsonl")
        states = Counter(row["state"] for row in verdicts)
        projects[directory.name] = {
            "judged": states["green"] + states["red"] + states["waiting"],
            "green": states["green"], "red": states["red"], "waiting": states["waiting"],
            "no verdict": states["no_verdict"],
        }
        gates.update(gate for row in verdicts for gate in row["gates"] if gate != "findings")
        groups.extend(read_rows(directory / "groups.jsonl"))
    ids = {group["id"] for group in groups}
    if missing := sorted(ids - labels.keys()):
        raise RuntimeError(f"unlabeled groups: {', '.join(missing)}")
    if unknown := sorted(labels.keys() - ids):
        raise RuntimeError(f"labels for unknown groups: {', '.join(unknown)}")
    for key, label in labels.items():
        if label.get("label") not in LABELS or not str(label.get("reason", "")).strip():
            raise RuntimeError(f"{key} needs a label of true-positive or false-positive and a reason")
    flagged = Counter(group["rule"] for group in groups)
    false = Counter(group["rule"] for group in groups if labels[group["id"]]["label"] == "false-positive")
    rules = {rule: {"flagged": count, "false_positives": false[rule], "false_positive_rate": false[rule] / count}
             for rule, count in sorted(flagged.items())}
    summary = {"projects": projects, "rules": rules, "gates": dict(sorted(gates.items()))}
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    lines = ["| Project | Judged | Green | Red | Waiting | No verdict |", "| --- | --- | --- | --- | --- | --- |"]
    lines += [f"| {name} | {row['judged']} | {row['green']} | {row['red']} | {row['waiting']} | {row['no verdict']} |"
              for name, row in projects.items()]
    lines += ["", "| Rule | Flagged groups | False positives | Rate |", "| --- | --- | --- | --- |"]
    lines += [f"| {rule} | {row['flagged']} | {row['false_positives']} | {row['false_positive_rate']:.0%} |"
              for rule, row in rules.items()]
    lines += ["", "| Other gate | Changes |", "| --- | --- |"] + [f"| {gate} | {count} |" for gate, count in summary["gates"].items()]
    lines += ["", "False positives:", ""] + [
        f"- {group['id']} {group['rule']} {group['path']}: {labels[group['id']]['reason']}"
        for group in groups if labels[group["id"]]["label"] == "false-positive"
    ]
    (out / "report.md").write_text("\n".join(lines) + "\n", encoding="utf-8")


def fork_urls(values: list[str]) -> dict[str, str]:
    urls = {}
    for value in values:
        name, separator, url = value.partition("=")
        if not separator or not name or not url:
            raise ValueError(f"--fork-url needs name=url, got {value!r}")
        urls[name] = url
    return urls


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    opening = commands.add_parser("open", help="push replay branches to each fork and open its pull requests")
    opening.add_argument("--manifest", required=True, type=Path)
    collecting = commands.add_parser("collect", help="read each judge verdict and group its findings")
    for command in (opening, collecting):
        command.add_argument("--binary", required=True, type=Path)
        command.add_argument("--fork-url", action="append", default=[],
                             help="name=url to reach a fork instead of https://github.com/<fork>.git")
    reporting = commands.add_parser("report", help="turn labeled groups into per-rule false-positive rates")
    reporting.add_argument("--labels", required=True, type=Path)
    for command in (opening, collecting, reporting):
        command.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    out = args.out.resolve()
    try:
        if args.command == "report":
            report(out, args.labels)
            return
        urls = fork_urls(args.fork_url)
        binary = args.binary.resolve()
        if args.command == "collect":
            for rows in sorted(out.glob("*/prs.jsonl")):
                fork = json.loads(rows.read_text().splitlines()[0])["fork"]
                collect_project(rows.parent, binary, urls.get(rows.parent.name, f"https://github.com/{fork}.git"))
            return
        projects = [Project(**row) for row in json.loads(args.manifest.read_text())]
        version = run(Path.cwd(), environment(Path(os.devnull)), binary, "--version").stdout.split()[-1]
        for project in projects:
            directory = out / project.name
            rows = directory / "prs.jsonl"
            if rows.exists():
                raise RuntimeError(f"{rows} exists; this project's pull requests are already open")
            directory.mkdir(parents=True, exist_ok=True)
            open_project(project, binary, version, urls.get(project.name, f"https://github.com/{project.fork}.git"), rows)
    except (OSError, ValueError, KeyError, RuntimeError) as error:
        parser.exit(1, f"fork_backtest: {error}\n")


if __name__ == "__main__":
    main()
