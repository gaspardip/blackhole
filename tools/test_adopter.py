import io
import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from urllib.parse import parse_qs, urlsplit

from adopter import bump, gate
from test_name_guard import git, isolated_env

ENV = {
    "GITHUB_API_URL": "https://api.github.test",
    "ADOPTER_REPO": "owner/adopter",
    "GH_TOKEN": "app-token",
}
INSTALL = "npm install --ignore-scripts --save-exact --no-audit --no-fund @gaspardip/blackhole@"


def reply(body: object) -> io.BytesIO:
    return io.BytesIO(json.dumps(body).encode())


WORKFLOW_RS = (Path(__file__).parent.parent / "src/init/workflow.rs").read_text()
# Rendered by hand from the Rust source, so the gate's own template reader is under test too.
JUDGE = WORKFLOW_RS.split('const TEMPLATE: &str = r#"')[1].split('"#;')[0].replace("@VERSION@", "1.2.3-rc.1")


UPGRADE = """#!/bin/sh
env >> "$ENV_DUMP"
case "$1" in
  upgrade) printf '%s\\n' "$NEW_JUDGE" > .github/workflows/blackhole.yml ;;
  check) echo "a.ts:1 finding"; echo "blackhole: red" >&2; exit 1 ;;
esac
"""


class Adopter(unittest.TestCase):
    def setUp(self) -> None:
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.server = self.root / "server/owner/adopter.git"
        self.server.mkdir(parents=True)
        git(self.server, "init", "-q", "--bare", "-b", "main")
        seed = self.seed = self.root / "seed"
        (seed / ".github/workflows").mkdir(parents=True)
        (seed / ".github/workflows/blackhole.yml").write_text("old\n")
        git(seed, "init", "-q", "-b", "main")
        git(seed, "add", "-A")
        git(seed, "commit", "-qm", "seed")
        git(seed, "push", "-q", str(self.server), "main")
        self.blackhole = self.root / "blackhole"
        self.blackhole.write_text(UPGRADE)
        self.blackhole.chmod(0o755)
        self.work = self.root / "work"
        self.work.mkdir()
        self.env = isolated_env(self.root) | ENV | {
            "GITHUB_SERVER_URL": f"file://{self.root}/server",
            "GITHUB_REPOSITORY": "owner/blackhole",
            "APP_SLUG": "blackhole-release",
            "NEW_JUDGE": "new",
            "ENV_DUMP": str(self.root / "env"),
        }

    def publish(self) -> None:
        git(self.seed, "add", "-A")
        git(self.seed, "commit", "-qm", "change", "--allow-empty")
        git(self.seed, "push", "-q", str(self.server), "main")


class Gate(Adopter):
    def gate(self, tag: str = "v1.2.3", candidate: str = "v1.2.3-rc.1") -> str:
        with patch.dict("os.environ", self.env, clear=True):
            return gate(tag, candidate, self.work)

    def judge(self, text: str, mode: int = 0o644) -> Path:
        path = self.seed / ".github/workflows/blackhole.yml"
        path.unlink()
        path.write_text(text)
        path.chmod(mode)
        return path

    def test_the_adopter_running_the_candidate_judge_passes(self) -> None:
        self.assertIn(f"{INSTALL}1.2.3-rc.1\n", JUDGE)
        for mode in (0o644, 0o755):
            with self.subTest(mode=oct(mode)):
                self.setUp()
                self.judge(JUDGE, mode)
                self.publish()
                self.assertEqual(self.gate(), "the adopter's default branch runs the v1.2.3-rc.1 judge")

    def test_any_other_judge_fails(self) -> None:
        unversioned = JUDGE.replace(f"{INSTALL}1.2.3-rc.1", INSTALL.removesuffix("@"))
        for text in (
            JUDGE.replace("1.2.3-rc.1", "1.2.2"),
            JUDGE.replace("1.2.3-rc.1", "1.2.3-rc.10"),
            JUDGE + "# extra\n",
            f"# {INSTALL}1.2.3-rc.1\n{unversioned}",
            f"{INSTALL}1.2.3-rc.1\n",
        ):
            with self.subTest(text=text[-80:]):
                self.setUp()
                self.judge(text)
                self.publish()
                with self.assertRaisesRegex(ValueError, "does not run the v1.2.3-rc.1 judge"):
                    self.gate()

    def test_only_a_file_at_the_judge_path_counts(self) -> None:
        def symlink() -> None:
            (self.seed / ".github/workflows/real.yml").write_text(JUDGE)
            path = self.judge("")
            path.unlink()
            path.symlink_to("real.yml")

        def linked_folder() -> None:
            self.judge(JUDGE)
            (self.seed / ".github").rename(self.seed / "real")
            (self.seed / ".github").symlink_to("real")

        def submodule() -> None:
            head = git(self.seed, "rev-parse", "HEAD")
            git(self.seed, "rm", "-q", "--cached", ".github/workflows/blackhole.yml")
            (self.seed / ".github/workflows/blackhole.yml").unlink()
            git(self.seed, "update-index", "--add", "--cacheinfo", f"160000,{head},.github/workflows/blackhole.yml")

        def missing() -> None:
            (self.seed / ".github/workflows/blackhole.yml").unlink()

        for change in (symlink, linked_folder, submodule, missing):
            with self.subTest(change=change.__name__):
                self.setUp()
                change()
                if change is submodule:
                    git(self.seed, "commit", "-qm", "submodule")
                    git(self.seed, "push", "-q", str(self.server), "main")
                else:
                    self.publish()
                with self.assertRaisesRegex(ValueError, "does not run the v1.2.3-rc.1 judge"):
                    self.gate()

    def test_a_candidate_release_needs_no_adopter(self) -> None:
        self.env["ADOPTER_REPO"] = ""
        self.assertEqual(self.gate("v1.2.3-rc.2", ""), "v1.2.3-rc.2 is a candidate; nothing to gate")
        self.assertEqual(list(self.work.iterdir()), [])

    def test_it_fails_closed(self) -> None:
        with self.assertRaisesRegex(ValueError, "names no candidate"):
            self.gate("v1.2.3", "")
        self.env["ADOPTER_REPO"] = ""
        with self.assertRaisesRegex(ValueError, "ADOPTER_REPO"):
            self.gate()
        self.env["ADOPTER_REPO"] = "owner/missing"
        with self.assertRaises(subprocess.CalledProcessError):
            self.gate()


class Bump(Adopter):
    def bump(self, *responses: object) -> tuple[str, list]:
        with patch.dict("os.environ", self.env, clear=True), patch("adopter.urlopen") as lookup:
            lookup.return_value.__enter__.side_effect = [reply(body) for body in responses]
            result = bump("v1.2.3-rc.1", self.blackhole, self.work)
            return result, [call.args[0] for call in lookup.call_args_list]

    def test_it_pushes_the_upgrade_and_opens_the_pull_request(self) -> None:
        result, requests = self.bump([], {"id": 42}, {"number": 5})
        self.assertEqual(result, "opened the adopter upgrade pull request for 1.2.3-rc.1")
        branch = "blackhole/v1.2.3-rc.1"
        self.assertEqual(git(self.server, "show", f"{branch}:.github/workflows/blackhole.yml"), "new")
        self.assertEqual(
            git(self.server, "log", "-1", "--format=%an <%ae>|%s", branch),
            "blackhole-release[bot] <42+blackhole-release[bot]@users.noreply.github.com>"
            "|chore: upgrade the blackhole judge to 1.2.3-rc.1",
        )
        self.assertEqual(git(self.server, "rev-parse", f"{branch}~1"), git(self.server, "rev-parse", "main"))
        existing, user, pull = requests
        self.assertEqual(urlsplit(existing.full_url).path, "/repos/owner/adopter/pulls")
        self.assertEqual(
            parse_qs(urlsplit(existing.full_url).query), {"head": ["owner:blackhole/v1.2.3-rc.1"], "state": ["all"]}
        )
        self.assertEqual(urlsplit(user.full_url).path, "/users/blackhole-release%5Bbot%5D")
        self.assertEqual((pull.get_method(), urlsplit(pull.full_url).path), ("POST", "/repos/owner/adopter/pulls"))
        sent = json.loads(pull.data)
        self.assertEqual(
            {key: sent[key] for key in ("title", "head", "base")},
            {"title": "chore: upgrade the blackhole judge to 1.2.3-rc.1", "head": branch, "base": "main"},
        )
        self.assertIn(f"file://{self.root}/server/owner/blackhole/releases/tag/v1.2.3-rc.1", sent["body"])
        self.assertIn("exited 1 here:\n\n```\na.ts:1 finding\nblackhole: red\n```", sent["body"])

    def test_the_token_reaches_only_git_transport(self) -> None:
        self.bump([], {"id": 42}, {"number": 5})
        seen = (self.root / "env").read_text()
        self.assertIn("NEW_JUDGE=new", seen)
        self.assertNotIn("app-token", seen)
        self.assertNotIn("GIT_CONFIG_COUNT", seen)
        self.assertNotIn("extraHeader", seen)

    def test_an_existing_pull_request_is_left_alone(self) -> None:
        result, requests = self.bump([{"number": 3}])
        self.assertEqual(result, "the adopter already has a pull request from blackhole/v1.2.3-rc.1")
        self.assertEqual(len(requests), 1)
        self.assertFalse((self.work / "adopter").exists())

    def test_a_branch_this_run_did_not_make_is_never_moved(self) -> None:
        branch = "blackhole/v1.2.3-rc.1"

        def at_default_tip() -> None:
            git(self.seed, "push", "-q", str(self.server), f"main:refs/heads/{branch}")

        def diverged() -> None:
            git(self.seed, "checkout", "-q", "-b", branch)
            (self.seed / ".github/workflows/blackhole.yml").write_text("new\n")
            git(self.seed, "commit", "-qam", "someone else's commit")
            git(self.seed, "push", "-q", str(self.server), branch)

        for existing in (at_default_tip, diverged):
            with self.subTest(existing=existing.__name__):
                self.setUp()
                existing()
                pushed = git(self.server, "rev-parse", branch)
                with self.assertRaisesRegex(ValueError, f"could not push {branch}"):
                    self.bump([], {"id": 42})
                self.assertEqual(git(self.server, "rev-parse", branch), pushed)

    def test_nothing_to_upgrade_opens_nothing(self) -> None:
        self.env["NEW_JUDGE"] = "old"
        result, requests = self.bump([])
        self.assertEqual(result, "the adopter already runs 1.2.3-rc.1")
        self.assertEqual(len(requests), 1)
        self.assertEqual(git(self.server, "branch", "--list", "blackhole/*"), "")

    def test_an_unset_adopter_stops_before_any_git(self) -> None:
        self.env["ADOPTER_REPO"] = ""
        with self.assertRaisesRegex(ValueError, "ADOPTER_REPO"):
            self.bump()
        self.assertEqual(list(self.work.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
