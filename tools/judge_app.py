"""Publish a blackhole verdict from the repository's GitHub App."""

import base64
import hashlib
import json
import os
import re
import secrets
import subprocess
import sys
import tempfile
import time
from collections.abc import Iterator
from dataclasses import dataclass, replace
from datetime import datetime, timezone
from http.client import HTTPException
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen


REPO = "/repos/gaspardip/blackhole"


@dataclass(frozen=True)
class Snapshot:
    number: int
    head: str
    base: str


@dataclass(frozen=True)
class Verdict:
    job_result: str
    conclusion: str
    judged_on: str | None
    # The last line `blackhole ci` printed.
    summary: str
    evidence: str = ""


@dataclass(frozen=True)
class Evidence:
    commits: list[str]
    approvals: dict

    def digest(self) -> str:
        data = json.dumps([self.commits, self.approvals], sort_keys=True)
        return hashlib.sha256(data.encode()).hexdigest()


def sha(value: object) -> str:
    if not isinstance(value, str) or not re.fullmatch("[a-f0-9]{40}", value):
        raise ValueError("expected a commit ID")
    return value


def login(user: object) -> str:
    name = user.get("login") if isinstance(user, dict) else None
    if not isinstance(name, str) or not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9-]*(?:\[bot\])?", name):
        raise ValueError("missing or invalid GitHub account")
    return name.lower()


def live_pull(number: int, token: str, api_url: str) -> dict:
    pull = github(api_url, f"{REPO}/pulls/{number}", token)
    if (pull.get("number") != number or pull.get("state") != "open" or pull["base"]["ref"] != "main"):
        raise ValueError("PR no longer matches the event head and target branch")
    sha(pull["head"]["sha"])
    return pull


def pages(path: str, token: str, api_url: str) -> Iterator[dict]:
    for page in range(1, 101):
        rows, more = request_json(api_url, f"{path}?per_page=100&page={page}", token)
        if not isinstance(rows, list) or len(rows) > 100 or not all(isinstance(r, dict) for r in rows):
            raise ValueError("invalid GitHub page")
        yield from rows
        if len(rows) < 100 and not more:
            return
    raise ValueError("incomplete GitHub pagination")


def verified_pull(snapshot: Snapshot, token: str, api_url: str) -> dict:
    pull = live_pull(snapshot.number, token, api_url)
    if pull["head"]["sha"] != snapshot.head:
        raise ValueError("PR no longer matches the event head and target branch")
    return pull


def review_input(snapshot: Snapshot, token: str, api_url: str) -> Evidence:
    pull = verified_pull(snapshot, token, api_url)
    authors = {login(pull.get("user"))}
    path = f"{REPO}/pulls/{snapshot.number}"
    commits = []
    for commit in pages(f"{path}/commits", token, api_url):
        commits.append(sha(commit.get("sha")))
        authors.update(login(commit.get(role)) for role in ("author", "committer"))
    if snapshot.head not in commits or len(set(commits)) != len(commits):
        raise ValueError("invalid PR commits")
    latest = {}
    for review in pages(f"{path}/reviews", token, api_url):
        user = review.get("user")
        name = login(user)
        state = review.get("state")
        if state not in ("APPROVED", "COMMENTED", "CHANGES_REQUESTED", "DISMISSED", "PENDING"):
            raise ValueError("invalid review state")
        if state == "COMMENTED":
            continue
        if user.get("type") not in ("User", "Bot"):
            raise ValueError("invalid review account type")
        current = sha(review.get("commit_id")) == snapshot.head
        latest[name] = (state == "APPROVED" and current and user["type"] == "User"
                        and not name.endswith("[bot]"))
    reviews = []
    for name, approved in sorted(latest.items()):
        if not approved or name in authors:
            continue
        try:
            role = github(api_url, f"{REPO}/collaborators/{name}/permission", token).get("permission")
        except HTTPError as error:
            if error.code == 404:
                continue
            raise
        if role not in ("none", "read", "triage", "write", "maintain", "admin"):
            raise ValueError("invalid repository permission")
        reviews.append({"login": name, "commit": snapshot.head, "state": "APPROVED", "permission": role})
    return Evidence(sorted(commits), {"authors": sorted(authors), "reviews": reviews})


def confirmed(snapshot: Snapshot, digest: str, token: str, api_url: str) -> bool:
    try:
        return review_input(snapshot, token, api_url).digest() == digest
    except (KeyError, TypeError, OSError, HTTPException, ValueError, RuntimeError):
        return False


def base64url(data: bytes) -> bytes:
    return base64.urlsafe_b64encode(data).rstrip(b"=")


def app_jwt(app_id: str, private_key: str) -> str:
    now = int(time.time())
    claims = json.dumps({"iss": app_id, "iat": now - 60, "exp": now + 540}).encode()
    message = base64url(b'{"alg":"RS256","typ":"JWT"}') + b"." + base64url(claims)
    with tempfile.NamedTemporaryFile() as pem:
        pem.write(private_key.encode())
        pem.flush()
        signature = subprocess.check_output(
            ["openssl", "dgst", "-sha256", "-sign", pem.name], input=message, stderr=subprocess.DEVNULL,
        )
    return (message + b"." + base64url(signature)).decode()


def github(api_url: str, path: str, token: str, body: dict | None = None) -> dict:
    result, _ = request_json(api_url, path, token, body)
    if not isinstance(result, dict):
        raise ValueError("invalid GitHub object")
    return result


def request_json(api_url: str, path: str, token: str, body: dict | None = None) -> tuple[object, bool]:
    data = json.dumps(body).encode() if body is not None else None
    request = Request(api_url + path, data=data, headers={
        "Accept": "application/vnd.github+json",
        "Content-Type": "application/json",
        "User-Agent": "blackhole-judge",
        "X-GitHub-Api-Version": "2022-11-28",
    })
    request.add_unredirected_header("Authorization", f"Bearer {token}")
    try:
        response = urlopen(request, timeout=15)
    except HTTPError as error:
        error.close()
        raise
    with response:
        if response.status != (201 if body is not None else 200) or response.url != request.full_url:
            raise RuntimeError("unexpected GitHub response")
        links = response.headers.get_all("Link", [])
        more = any(re.search(r';\s*rel\s*=\s*"?next\b', link, re.IGNORECASE) for link in links)
        return json.load(response), more


def publish(snapshot: Snapshot, verdict: Verdict, *, app_id: str, private_key: str,
            read_token: str, details_url: str, api_url: str = "https://api.github.com") -> int:
    if not re.fullmatch(r"[1-9][0-9]*", app_id):
        raise ValueError("expected a numeric GitHub App ID")
    verified_pull(snapshot, read_token, api_url)
    jwt = app_jwt(app_id, private_key)
    installation = github(api_url, f"{REPO}/installation", jwt)["id"]
    token = github(api_url, f"/app/installations/{installation}/access_tokens", jwt, {
        "repositories": ["blackhole"], "permissions": {"checks": "write"},
    })["token"]

    changed = (verdict.job_result == "success" and verdict.conclusion == "success"
               and bool(verdict.evidence) and not confirmed(snapshot, verdict.evidence, read_token, api_url))
    verified_pull(snapshot, read_token, api_url)
    tip = github(api_url, f"{REPO}/git/ref/heads/main", read_token)["object"]["sha"]
    conclusion = "failure"
    title = "blackhole ci failed"
    if verdict.job_result != "success":
        summary = f"The judge job ended with {verdict.job_result}."
    elif tip != snapshot.base:
        summary = "The tip of main changed while the judge ran. Update the branch and rerun the judge."
    elif verdict.judged_on != datetime.now(timezone.utc).date().isoformat():
        summary = "Judged on another day. Re-run the whole judge."
    elif changed:
        summary = "The review evidence changed or could not be confirmed. Refresh the judge."
    elif verdict.conclusion == "success":
        conclusion = "success"
        title = "blackhole ci passed"
        summary = "blackhole ci passed."
    elif verdict.conclusion == "failure":
        summary = "blackhole ci reported a policy violation. See the judge job log."
    elif verdict.conclusion == "action_required" and verdict.summary.startswith("blackhole ci: waiting ("):
        # Unlike neutral or skipped, action_required does not satisfy a required check.
        conclusion = "action_required"
        title = "blackhole ci: waiting on a person"
        summary = verdict.summary
    elif verdict.conclusion == "no_verdict" and verdict.summary.startswith("blackhole ci: no verdict: "):
        title = "blackhole ci: no verdict"
        # An indented line is a code block, so text from the judged commit cannot render as markdown.
        summary = f"    {verdict.summary}"
    else:
        summary = "The judge job returned an invalid verdict."

    body = {
        "name": "blackhole judge", "head_sha": snapshot.head, "external_id": f"pr/{snapshot.number}",
        "status": "completed", "conclusion": conclusion, "details_url": details_url,
        "output": {"title": title, "summary": summary},
    }
    check = github(api_url, f"{REPO}/check-runs", token, body)
    if check["app"]["id"] != int(app_id):
        raise ValueError("GitHub returned an unexpected check run")
    return check["id"]


def live_snapshot(number: str, base: str, token: str, api_url: str) -> Snapshot:
    if not re.fullmatch("[1-9][0-9]{0,18}", number):
        raise ValueError("invalid PR number")
    pull = live_pull(int(number), token, api_url)
    return Snapshot(int(number), pull["head"]["sha"], sha(base))


def judge(snapshot: Snapshot, cli: Path, repo: Path, today: str, token: str, api_url: str) -> Verdict:
    env = {"PATH": os.environ["PATH"], "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
    command = [str(cli), "ci", "--base", snapshot.base, "--head", snapshot.head, "--today", today]

    def run(*extra: str) -> Verdict:
        for _ in range(2):
            result = subprocess.run([*command, *extra], cwd=repo, env=env, stdout=subprocess.PIPE,
                                    stderr=subprocess.STDOUT)
            marker = secrets.token_hex(32)
            print(f"::stop-commands::{marker}", flush=True)
            sys.stdout.buffer.write(result.stdout)
            print(f"\n::{marker}::", flush=True)
            if result.returncode != 75:
                break
        outcome = {0: "success", 1: "failure", 3: "action_required", 75: "no_verdict"}.get(result.returncode)
        if outcome is None:
            raise RuntimeError("unexpected judge exit status")
        line = result.stdout.rstrip(b"\n").rsplit(b"\n", 1)[-1]
        summary = "".join(chr(b) for b in line if 32 <= b < 127)[:1000]
        return Verdict("success", outcome, today, summary)

    initial = run()
    mixed = re.fullmatch(r"blackhole ci: red \([a-z, -]+\); waiting \((?:protected|tests|protected, tests)\)",
                         initial.summary)
    if initial.conclusion != "action_required" and not (initial.conclusion == "failure" and mixed):
        return initial
    commits = subprocess.check_output(
        ["git", "rev-list", f"{snapshot.base}..{snapshot.head}"], cwd=repo, env=env, text=True,
    )
    try:
        evidence = review_input(snapshot, token, api_url)
        if sorted(commits.splitlines()) != evidence.commits:
            raise ValueError("PR commit list is incomplete")
    except (KeyError, TypeError, OSError, HTTPException, ValueError, RuntimeError):
        print("Could not verify review evidence. Keeping the original verdict.")
        return initial
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "approvals.json"
        path.write_text(json.dumps(evidence.approvals))
        reviewed = run("--approvals", str(path))
    return replace(reviewed, evidence=evidence.digest())


def workflow() -> None:
    env = os.environ
    token = env.pop("PR_READ_TOKEN")
    api_url = "https://api.github.com"
    if sys.argv[1:] == ["snapshot"]:
        snapshot = live_snapshot(env["PR_NUMBER"], env["MAIN_SHA"], token, api_url)
        with open(env["GITHUB_OUTPUT"], "a") as output:
            print(f"head={snapshot.head}", file=output)
        return
    snapshot = Snapshot(int(env["PR_NUMBER"]), sha(env["PR_HEAD_SHA"]), sha(env["MAIN_SHA"]))
    if sys.argv[1:] == ["judge"]:
        verdict = judge(snapshot, Path(env["RUNNER_TEMP"]) / "judge-target/release/blackhole",
                        Path(env["RUNNER_TEMP"]) / "judge.git", datetime.now(timezone.utc).date().isoformat(),
                        token, api_url)
        with open(env["GITHUB_OUTPUT"], "a") as output:
            print(f"conclusion={verdict.conclusion}\ndate={verdict.judged_on}\nsummary={verdict.summary}",
                  file=output)
            print(f"evidence={verdict.evidence or 'unused'}", file=output)
        return
    if sys.argv[1:]:
        raise ValueError("invalid judge action")
    digest = env["JUDGE_EVIDENCE"]
    if env["JUDGE_CONCLUSION"] == "success" and not digest:
        digest = "missing"
    verdict = Verdict(env["JUDGE_RESULT"], env["JUDGE_CONCLUSION"], env.get("JUDGE_DATE"),
                      env.get("JUDGE_SUMMARY", ""), "" if digest == "unused" else digest)
    details_url = f'{env["GITHUB_SERVER_URL"]}/{env["GITHUB_REPOSITORY"]}/actions/runs/{env["GITHUB_RUN_ID"]}'
    run_id = publish(snapshot, verdict, app_id=env["JUDGE_APP_ID"],
                     private_key=env["JUDGE_APP_PRIVATE_KEY"], read_token=token,
                     details_url=details_url)
    print(f"Published blackhole judge check run {run_id}.")


if __name__ == "__main__":
    try:
        workflow()
    except (KeyError, TypeError, OSError, HTTPException, RuntimeError, ValueError, subprocess.CalledProcessError):
        sys.exit("blackhole judge could not complete the requested action")
