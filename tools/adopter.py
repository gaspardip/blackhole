"""Open the adopter's upgrade pull request, and refuse to promote a candidate the adopter's judge does not run."""

import base64
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from typing import Any
from urllib.error import HTTPError
from urllib.parse import quote
from urllib.request import Request, urlopen


def adopter_repo() -> str:
    repo = os.environ.get("ADOPTER_REPO", "")
    if not re.fullmatch(r"[A-Za-z0-9-]+/[A-Za-z0-9._-]+", repo):
        raise ValueError("ADOPTER_REPO is not set to owner/name, so no adopter can take the release")
    return repo


def github(path: str, body: dict[str, str] | None = None) -> Any:
    request = Request(
        f"{os.environ['GITHUB_API_URL']}{path}",
        data=None if body is None else json.dumps(body).encode(),
        method="GET" if body is None else "POST",
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {os.environ['GH_TOKEN']}",
        },
    )
    try:
        with urlopen(request, timeout=30) as response:
            return json.load(response)
    except HTTPError as error:
        raise ValueError(f"adopter request failed (HTTP {error.code})") from error


def judge_for(version: str) -> str:
    source = (Path(__file__).parent.parent / "src/init/workflow.rs").read_text()
    _, found, rest = source.partition('const TEMPLATE: &str = r#"')
    template, closed, _ = rest.partition('"#;')
    if not found or not closed:
        raise ValueError("src/init/workflow.rs holds no judge template")
    return template.replace("@VERSION@", version)


JUDGE_PATH = ".github/workflows/blackhole.yml"


def adopter_git() -> tuple[str, dict[str, str], dict[str, str]]:
    """The adopter's clone URL, an environment without the token, and one whose git requests to that URL carry it."""
    url = f"{os.environ['GITHUB_SERVER_URL']}/{adopter_repo()}.git"
    auth = base64.b64encode(f"x-access-token:{os.environ['GH_TOKEN']}".encode()).decode()
    plain = {key: value for key, value in os.environ.items() if key != "GH_TOKEN"}
    # Only git's own requests to the adopter's URL carry the token, through the environment, never on disk.
    return url, plain, plain | {
        "GIT_CONFIG_COUNT": "1",
        "GIT_CONFIG_KEY_0": f"http.{url}.extraHeader",
        "GIT_CONFIG_VALUE_0": f"Authorization: basic {auth}",
    }


def gate(tag: str, candidate: str, workdir: Path) -> str:
    if "-rc." in tag:
        return f"{tag} is a candidate; nothing to gate"
    if not candidate:
        raise ValueError(f"{tag} names no candidate, so nothing shows the adopter ran it")
    url, plain, transport = adopter_git()
    tree = workdir / "adopter-judge"
    subprocess.run(["git", "init", "-q", "--bare", tree], env=plain, check=True)
    subprocess.run(["git", "fetch", "-q", "--depth", "1", url, "HEAD"], cwd=tree, env=transport, check=True)
    entry = subprocess.run(
        ["git", "ls-tree", "FETCH_HEAD", "--", JUDGE_PATH],
        cwd=tree, env=plain, capture_output=True, text=True, check=True,
    ).stdout
    judge = judge_for(candidate.removeprefix("v")).encode()
    # git's own tree entry, so a symlink, a submodule or one extra byte cannot pass for what `blackhole upgrade` writes.
    blob = hashlib.sha1(b"blob %d\0" % len(judge) + judge).hexdigest()
    if entry not in (f"{mode} blob {blob}\t{JUDGE_PATH}\n" for mode in ("100644", "100755")):
        raise ValueError(
            f"the adopter's default branch does not run the {candidate} judge; merge its upgrade pull request"
        )
    return f"the adopter's default branch runs the {candidate} judge"


def bump(tag: str, blackhole: Path, workdir: Path) -> str:
    repo = adopter_repo()
    version = tag.removeprefix("v")
    branch = f"blackhole/{tag}"
    title = f"chore: upgrade the blackhole judge to {version}"
    url, plain, transport = adopter_git()
    checkout = workdir / "adopter"

    def run(
        *args: str | Path, cwd: Path = checkout, check: bool = True, env: dict[str, str] = plain
    ) -> subprocess.CompletedProcess[str]:
        return subprocess.run(args, cwd=cwd, env=env, capture_output=True, text=True, check=check)

    pulls = github(f"/repos/{repo}/pulls?head={quote(repo.split('/')[0])}:{quote(branch)}&state=all")
    if pulls:
        return f"the adopter already has a pull request from {branch}"
    run("git", "clone", "-q", "--depth", "1", url, checkout, cwd=workdir, env=transport)
    run(blackhole, "upgrade")
    if not run("git", "status", "--porcelain").stdout:
        return f"the adopter already runs {version}"
    # Findings go only to the adopter's pull request, never to this repository's public log.
    check = run(blackhole, "check", check=False)
    findings = "\n".join((check.stdout + check.stderr).splitlines()[-60:])
    base = run("git", "symbolic-ref", "--short", "HEAD").stdout.strip()
    bot = f"{os.environ['APP_SLUG']}[bot]"
    email = f"{github(f'/users/{quote(bot)}')['id']}+{bot}@users.noreply.github.com"
    run("git", "add", "-A", ".github/workflows")
    run("git", "-c", f"user.name={bot}", "-c", f"user.email={email}", "commit", "-qm", title)
    # An empty lease only creates the branch, so the pull request is always this commit and nobody else's branch moves.
    lease = f"--force-with-lease=refs/heads/{branch}:"
    if run("git", "push", "-q", lease, url, f"HEAD:refs/heads/{branch}", env=transport, check=False).returncode != 0:
        raise ValueError(f"could not push {branch}; if it already exists, open its pull request by hand or delete it")
    release = f"{os.environ['GITHUB_SERVER_URL']}/{os.environ['GITHUB_REPOSITORY']}/releases/tag/{tag}"
    body = (
        f"Upgrades the blackhole judge to {version}: {release}\n\n"
        f"The judge on this pull request still runs the old version. "
        f"`blackhole check` with {version} exited {check.returncode} here:\n\n```\n{findings}\n```\n"
    )
    github(f"/repos/{repo}/pulls", {"title": title, "head": branch, "base": base, "body": body})
    return f"opened the adopter upgrade pull request for {version}"


if __name__ == "__main__":
    try:
        match sys.argv[1:]:
            case ["gate", tag, candidate, workdir]:
                print(f"adopter: {gate(tag, candidate, Path(workdir))}")
            case ["bump", tag, blackhole, workdir]:
                print(f"adopter: {bump(tag, Path(blackhole), Path(workdir))}")
            case _:
                sys.exit("usage: adopter.py gate <tag> <candidate> <workdir> | bump <tag> <blackhole> <workdir>")
    except ValueError as error:
        sys.exit(f"adopter: {error}")
    except subprocess.CalledProcessError as error:
        sys.exit(f"adopter: {Path(str(error.cmd[0])).name} {error.cmd[1]} exited {error.returncode}")
