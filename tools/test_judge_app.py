import base64
import json
import os
import shutil
import subprocess
import tempfile
import threading
import time
import unittest
from datetime import datetime, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from unittest.mock import patch

import judge_app


BASE = "a" * 40
HEAD = "b" * 40
DETAILS = "https://github.com/gaspardip/blackhole/actions/runs/5"
WAITING = ("blackhole ci: waiting (protected): "
           "a person with write access who wrote none of the change approves the head")


def check_body(conclusion: str, title: str, summary: str) -> dict:
    return {
        "name": "blackhole judge", "head_sha": HEAD, "status": "completed",
        "conclusion": conclusion, "external_id": "pr/7", "details_url": DETAILS,
        "output": {"title": title, "summary": summary},
    }


class JudgeApp(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.private_key = subprocess.check_output(
            ["openssl", "genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048"],
            stderr=subprocess.DEVNULL, text=True,
        )

    def setUp(self) -> None:
        self.requests: list[tuple[str, str, str, dict | None]] = []
        self.responses: dict[str, tuple[int, object]] = {}
        self.links: dict[str, str] = {}
        self.advance_on = ""
        self.dismiss_on_mint: dict | None = None
        self.pull = {
            "number": 7,
            "user": {"login": "opener"},
            "state": "open",
            "head": {"sha": HEAD},
            "base": {"ref": "main", "sha": BASE},
        }
        self.main = BASE
        fixture = self

        class GitHub(BaseHTTPRequestHandler):
            def do_GET(self) -> None:
                if self.path == fixture.advance_on:
                    fixture.main = "e" * 40
                replies = {
                    f"{judge_app.REPO}/pulls/7": fixture.pull,
                    f"{judge_app.REPO}/installation": {"id": 42},
                    f"{judge_app.REPO}/git/ref/heads/main": {"object": {"sha": fixture.main}},
                }
                fixture.requests.append(("GET", self.path, self.headers["Authorization"], None))
                if self.path in fixture.responses:
                    self.reply(*fixture.responses[self.path])
                else:
                    self.reply(200, replies.get(self.path, {}))

            def do_POST(self) -> None:
                body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                fixture.requests.append(("POST", self.path, self.headers["Authorization"], body))
                if self.path == "/app/installations/42/access_tokens":
                    if fixture.dismiss_on_mint is not None:
                        fixture.dismiss_on_mint["state"] = "DISMISSED"
                    self.reply(201, {"token": "installation-token"})
                else:
                    self.reply(201, {"id": 93, "app": {"id": 19}})

            def reply(self, status: int, body: object) -> None:
                self.send_response(status)
                if self.path in fixture.links:
                    self.send_header("Link", fixture.links[self.path])
                self.end_headers()
                self.wfile.write(json.dumps(body).encode())

            def log_message(self, format: str, *args: object) -> None:
                pass

        server = ThreadingHTTPServer(("127.0.0.1", 0), GitHub)
        self.api_url = f"http://127.0.0.1:{server.server_port}"
        thread = threading.Thread(target=server.serve_forever, kwargs={"poll_interval": 0.01})
        thread.start()
        self.addCleanup(server.server_close)
        self.addCleanup(thread.join)
        self.addCleanup(server.shutdown)

    def publish(self, result: str, conclusion: str, *, judged_on: str | None = "2026-11-19",
                summary: str = "", evidence: str = "") -> int:
        verdict = judge_app.Verdict(result, conclusion, judged_on, summary, evidence)
        with patch.object(judge_app, "datetime", wraps=datetime) as clock:
            clock.now.return_value = datetime(2026, 11, 19, tzinfo=timezone.utc)
            return judge_app.publish(
                judge_app.Snapshot(7, HEAD, BASE), verdict,
                app_id="19", private_key=self.private_key, read_token="read-token",
                details_url=DETAILS, api_url=self.api_url,
            )

    def reviews(self, head: str = HEAD, reviewer: str = "peer") -> list[dict]:
        self.pull["head"]["sha"] = head
        self.commits = f"{judge_app.REPO}/pulls/7/commits?per_page=100&page=1"
        self.review_page = f"{judge_app.REPO}/pulls/7/reviews?per_page=100&page="
        self.permission = f"{judge_app.REPO}/collaborators/{reviewer}/permission"
        self.responses[self.commits] = 200, [
            {"sha": head, "author": {"login": "author"}, "committer": {"login": "committer"}},
        ]
        reviews = [{"user": {"login": reviewer, "type": "User"}, "state": "APPROVED", "commit_id": head}]
        self.responses[self.review_page + "1"] = 200, reviews
        self.responses[self.permission] = 200, {"permission": "write"}
        return reviews

    def test_rechecks_evidence_before_signing_on_the_same_head(self) -> None:
        reviews = self.reviews()
        reviews.append({**reviews[0], "user": {"login": "author", "type": "User"}})
        self.responses[f"{judge_app.REPO}/collaborators/author/permission"] = 200, {"permission": "admin"}
        evidence = judge_app.review_input(judge_app.Snapshot(7, HEAD, BASE), "read-token", self.api_url)
        self.publish("success", "success", evidence=evidence.digest())
        self.assertEqual(self.requests[-1][3]["conclusion"], "success")
        reviews[0]["state"] = "DISMISSED"
        self.publish("success", "success", evidence=evidence.digest())
        self.assert_failure_check("review evidence")
        reviews[0]["state"] = "APPROVED"
        for status, data in [(403, {}), (500, {}), (200, {}), (200, {"permission": "bogus"})]:
            with self.subTest(status=status, data=data):
                self.responses[self.permission] = status, data
                self.publish("success", "success", evidence=evidence.digest())
                self.assert_failure_check("review evidence")

    def test_dismissal_during_token_minting_blocks_the_approved_head(self) -> None:
        reviews = self.reviews()
        evidence = judge_app.review_input(judge_app.Snapshot(7, HEAD, BASE), "read-token", self.api_url)
        self.dismiss_on_mint = reviews[0]
        self.publish("success", "success", evidence=evidence.digest())
        self.assert_failure_check("review evidence")

    def test_rechecks_main_after_reading_the_last_permission(self) -> None:
        self.reviews()
        evidence = judge_app.review_input(judge_app.Snapshot(7, HEAD, BASE), "read-token", self.api_url)
        self.advance_on = self.permission
        self.publish("success", "success", evidence=evidence.digest())
        self.assert_failure_check("tip of main changed")

    def test_short_review_page_does_not_hide_a_dismissal(self) -> None:
        reviews = self.reviews()
        self.links[self.review_page + "1"] = '<https://example.invalid/elsewhere>; rel="next"'
        self.responses[self.review_page + "2"] = 200, [{**reviews[0], "state": "DISMISSED"}]
        evidence = judge_app.review_input(judge_app.Snapshot(7, HEAD, BASE), "read-token", self.api_url)
        self.assertEqual(evidence.approvals["reviews"], [])
        self.assertIn(("GET", self.review_page + "2", "Bearer read-token", None), self.requests)

    def test_reads_every_page_and_does_not_count_a_missing_collaborator(self) -> None:
        reviews = self.reviews()
        approval = reviews[0]
        stranger = {**approval, "user": {"login": "stranger", "type": "User"}}
        reviews.extend([{**approval, "state": "COMMENTED"}] * 99)
        self.responses[self.review_page + "2"] = 200, [stranger, {**approval, "state": "CHANGES_REQUESTED"}]
        self.responses[f"{judge_app.REPO}/collaborators/stranger/permission"] = 404, {}
        snapshot = judge_app.Snapshot(7, HEAD, BASE)
        evidence = judge_app.review_input(snapshot, "read-token", self.api_url)
        self.assertEqual(evidence.approvals["reviews"], [])
        self.responses[self.review_page + "2"] = 200, [stranger]
        other = {"sha": "e" * 40, "author": {"login": "writer"}, "committer": {"login": "other"}}
        self.responses[self.commits][1].append(other)
        evidence = judge_app.review_input(snapshot, "read-token", self.api_url)
        self.assertEqual(evidence.approvals, {
            "authors": ["author", "committer", "opener", "other", "writer"],
            "reviews": [{"login": "peer", "commit": HEAD, "state": "APPROVED", "permission": "write"}],
        })
        self.assertEqual(set(evidence.commits), {HEAD, "e" * 40})
        self.assertTrue(all(row[2] == "Bearer read-token" for row in self.requests))

    def test_refuses_incomplete_or_invalid_identity_and_review_data(self) -> None:
        for field, value in (("author", None), ("committer", {}), ("sha", "bad")):
            self.reviews()
            self.responses[self.commits][1][0][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                judge_app.review_input(judge_app.Snapshot(7, HEAD, BASE), "read-token", self.api_url)
        for field, value in (("user", None), ("user", {"login": "../other", "type": "User"}),
                             ("state", "unknown"), ("commit_id", "bad")):
            self.reviews()[0][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                judge_app.review_input(judge_app.Snapshot(7, HEAD, BASE), "read-token", self.api_url)

    def test_judges_protected_changes_with_the_real_cli(self) -> None:
        root = Path(__file__).resolve().parents[1]
        build = subprocess.check_output(
            ["cargo", "build", "--locked", "--bin", "blackhole", "--message-format=json"],
            cwd=root, text=True,
        )
        cli = next(Path(row["executable"]) for line in reversed(build.splitlines())
                   if (row := json.loads(line)).get("executable"))
        env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        env.update(GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1", GIT_AUTHOR_NAME="test",
                   GIT_COMMITTER_NAME="test", GIT_AUTHOR_EMAIL="test@example.org",
                   GIT_COMMITTER_EMAIL="test@example.org")
        for name, initial in (("object-unapproved", "failure"), ("test-file-deleted", "action_required")):
            with self.subTest(name=name), tempfile.TemporaryDirectory() as temp:
                repo = Path(temp)

                def git(*args: str) -> str:
                    return subprocess.check_output(["git", *args], cwd=repo, env=env, text=True).strip()

                def commit(message: str) -> str:
                    git("add", "-A")
                    git("commit", "--allow-empty", "-qm", message)
                    return git("rev-parse", "HEAD")

                def run() -> judge_app.Verdict:
                    return judge_app.judge(snapshot, cli, repo, "2026-11-18", "read-token", self.api_url)

                git("init", "-q")
                case = root / "evasion" / name
                shutil.copytree(case / "base", repo, dirs_exist_ok=True, ignore=shutil.ignore_patterns(".keep"))
                base = commit("base")
                git("rm", "-rq", "--ignore-unmatch", ".")
                shutil.copytree(case / "head", repo, dirs_exist_ok=True, ignore=shutil.ignore_patterns(".keep"))
                head = commit("head")
                snapshot = judge_app.Snapshot(7, head, base)
                reviews = self.reviews(head)
                approved = reviews[0]
                for change in ({"commit_id": base}, {"state": "DISMISSED"},
                               {"user": {"login": "Author", "type": "User"}},
                               {"user": {"login": "committer", "type": "User"}},
                               {"user": {"login": "opener", "type": "User"}},
                               {"user": {"login": "peer", "type": "Bot"}}):
                    reviews[0] = {**approved, **change}
                    self.assertEqual(run().conclusion, initial, change)
                reviews[0] = approved
                self.responses[self.permission] = 200, {"permission": "read"}
                self.assertEqual(run().conclusion, initial)
                self.responses[self.permission] = 200, {"permission": "maintain"}
                passed = run()
                self.assertEqual(passed.conclusion, "success")
                self.assertEqual(passed.summary, "blackhole ci: green")
                self.assertRegex(passed.evidence, r"^[0-9a-f]{64}$")
                if name == "test-file-deleted":
                    self.main = base
                    reviews[0] = {**approved, "state": "DISMISSED"}
                    reviews.append({**approved, "user": {"login": "committer", "type": "User"}})
                    self.responses[f"{judge_app.REPO}/collaborators/committer/permission"] = 200, {"permission": "admin"}
                    with patch.dict(os.environ, {"PR_HEAD_SHA": base}):
                        snapshot = judge_app.live_snapshot("7", base, "read-token", self.api_url)
                        current = run()
                    with patch.object(judge_app, "datetime", wraps=datetime) as clock:
                        clock.now.return_value = datetime(2026, 11, 18, tzinfo=timezone.utc)
                        for verdict in (passed, current):
                            judge_app.publish(snapshot, verdict, app_id="19", private_key=self.private_key,
                                              read_token="read-token", details_url=DETAILS, api_url=self.api_url)
                            check = self.requests[-1][3]
                            self.assertEqual(check["head_sha"], head)
                            self.assertEqual(check["conclusion"], "failure" if verdict is passed else "action_required")
                    reviews[:] = [approved]
                self.responses[self.commits][1].append({"sha": base, "author": {"login": "someone"},
                                                       "committer": {"login": "other"}})
                self.assertEqual(run().conclusion, initial)
                if name == "object-unapproved":
                    shutil.copyfile(case / "head/a.py", repo / "other.py")
                    head = commit("unrelated")
                    snapshot = judge_app.Snapshot(7, head, base)
                    self.reviews(head)
                    self.responses[self.commits][1].append({"sha": git("rev-parse", "HEAD~1"),
                                                           "author": {"login": "x"}, "committer": {"login": "y"}})
                    rejected = run()
                    self.assertEqual(rejected.conclusion, "failure")
                    self.assertEqual(rejected.summary, "blackhole ci: red (findings)")

    def test_retries_only_no_verdict_and_keeps_read_credentials_out_of_the_cli(self) -> None:
        with tempfile.TemporaryDirectory() as temp, patch.dict(os.environ, {"PR_READ_TOKEN": "read-token"}):
            folder = Path(temp)
            cli = folder / "judge"
            calls = folder / "calls"
            for first, count, expected in [(75, 2, "success"), (1, 1, "failure"), (0, 1, "success")]:
                calls.write_text("")
                cli.write_text(
                    "#!/bin/sh\n"
                    "test -z \"$PR_READ_TOKEN\" || exit 12\n"
                    "echo \"$@\" >> calls\n"
                    f"if test $(wc -l < calls) = 1; then exit {first}; fi\n"
                    "echo 'blackhole ci: green'\n"
                )
                cli.chmod(0o700)
                result = judge_app.judge(judge_app.Snapshot(7, HEAD, BASE), cli, folder, "2026-11-18",
                                         "read-token", self.api_url)
                self.assertEqual(result.conclusion, expected)
                self.assertEqual(calls.read_text().splitlines(),
                                 [f"ci --base {BASE} --head {HEAD} --today 2026-11-18"] * count)
            self.assertEqual(self.requests, [])

    def test_both_triggers_refresh_the_live_head_after_entering_the_same_group(self) -> None:
        workflow = (Path(__file__).resolve().parents[1] / ".github/workflows/judge.yml").read_text()
        self.assertIn("repository_dispatch:", workflow)
        self.assertIn("types: [blackhole-review-change]", workflow)
        self.assertIn("group: blackhole-judge-${{ github.event.pull_request.number || github.event.client_payload.number }}", workflow)
        self.assertNotIn("github.event.pull_request.head", workflow)
        self.assertNotIn("github.event.changes", workflow)
        self.assertIn("steps.snapshot.outputs.head", workflow)
        self.assertIn("needs.judge.outputs.evidence", workflow)
        judge, publish = workflow.split("  publish:\n")
        self.assertNotIn("JUDGE_APP_PRIVATE_KEY", judge)
        self.assertIn("JUDGE_APP_PRIVATE_KEY", publish)
        self.assertNotIn("client_payload.", publish)
        self.assertIn("PR_HEAD_SHA: ${{ steps.snapshot.outputs.head }}", judge)
        self.assertIn("PR_HEAD_SHA: ${{ needs.judge.outputs.head }}", publish)
        for invalid in ("0", "-1", "7\n8", "true", "7/commits"):
            with self.assertRaises(ValueError):
                judge_app.live_snapshot(invalid, BASE, "read-token", self.api_url)

    def assert_failure_check(self, summary_fragment: str) -> None:
        request = self.requests[-1]
        body = request[3]
        self.assertIsNotNone(body)
        summary = body["output"]["summary"]
        self.assertIn(summary_fragment, summary)
        self.assertEqual(request, (
            "POST", f"{judge_app.REPO}/check-runs", "Bearer installation-token",
            check_body("failure", "blackhole ci failed", summary),
        ))

    def test_publishes_success_with_a_signed_jwt_and_repository_scoped_token(self) -> None:
        before = int(time.time())
        self.assertEqual(self.publish("success", "success"), 93)
        after = int(time.time())
        pull, installation, mint, verified, main, check = self.requests
        self.assertEqual(pull, ("GET", f"{judge_app.REPO}/pulls/7", "Bearer read-token", None))
        self.assertEqual(verified, pull)
        self.assertEqual(main, ("GET", f"{judge_app.REPO}/git/ref/heads/main", "Bearer read-token", None))
        self.assertEqual(installation[:2], ("GET", f"{judge_app.REPO}/installation"))
        self.assertEqual(mint, (
            "POST", "/app/installations/42/access_tokens", installation[2],
            {"repositories": ["blackhole"], "permissions": {"checks": "write"}},
        ))
        self.assertEqual(check, (
            "POST", f"{judge_app.REPO}/check-runs", "Bearer installation-token",
            check_body("success", "blackhole ci passed", "blackhole ci passed."),
        ))

        scheme, jwt = installation[2].split()
        self.assertEqual(scheme, "Bearer")
        header, claims, signature = jwt.split(".")
        self.assertEqual(json.loads(base64.urlsafe_b64decode(header + "==")), {"alg": "RS256", "typ": "JWT"})
        payload = json.loads(base64.urlsafe_b64decode(claims + "=="))
        self.assertEqual(payload["iss"], "19")
        self.assertLessEqual(before - 60, payload["iat"])
        self.assertLessEqual(payload["iat"], after)
        self.assertLess(before, payload["exp"])
        self.assertLessEqual(payload["exp"], after + 600)

        with tempfile.TemporaryDirectory() as folder:
            public_key = Path(folder) / "public.pem"
            public_key.write_bytes(subprocess.check_output(
                ["openssl", "pkey", "-pubout"], input=self.private_key.encode(),
            ))
            signed = Path(folder) / "signature"
            signed.write_bytes(base64.urlsafe_b64decode(signature + "=="))
            subprocess.run(
                ["openssl", "dgst", "-sha256", "-verify", public_key, "-signature", signed],
                input=f"{header}.{claims}".encode(), capture_output=True, check=True,
            )

    def test_publishes_blackhole_failure_as_a_completed_check(self) -> None:
        self.publish("success", "failure")
        self.assert_failure_check("blackhole ci reported a policy violation. See the judge job log.")

    def test_publishes_waiting_as_action_required_with_the_waiting_line(self) -> None:
        self.publish("success", "action_required", summary=WAITING)
        self.assertEqual(self.requests[-1][3], check_body(
            "action_required", "blackhole ci: waiting on a person", WAITING,
        ))

    def test_publishes_no_verdict_as_failure_with_the_cause(self) -> None:
        cause = "blackhole ci: no verdict: fatal: [link](https://example.org) is not a commit"
        self.publish("success", "no_verdict", summary=cause)
        # An indented line is a code block, so text from the judged commit cannot render as markdown.
        self.assertEqual(self.requests[-1][3], check_body(
            "failure", "blackhole ci: no verdict", f"    {cause}",
        ))

    def test_publishes_failure_when_the_summary_does_not_match_the_verdict(self) -> None:
        for conclusion, summary in (
            ("action_required", ""),
            ("action_required", "blackhole ci: no verdict: git failed"),
            ("no_verdict", WAITING),
            ("no_verdict", ""),
        ):
            with self.subTest(conclusion=conclusion, summary=summary):
                self.publish("success", conclusion, summary=summary)
                self.assert_failure_check("The judge job returned an invalid verdict.")

    def test_posts_nothing_if_the_pr_head_or_target_changed(self) -> None:
        original = self.pull
        for change in ({"head": {"sha": "c" * 40}}, {"base": {"ref": "other", "sha": BASE}}):
            with self.subTest(change=change):
                self.requests.clear()
                self.pull = {**original, **change}
                with self.assertRaisesRegex(ValueError, "PR no longer matches"):
                    self.publish("success", "success")
                self.assertEqual(self.requests, [("GET", f"{judge_app.REPO}/pulls/7", "Bearer read-token", None)])

    def test_publishes_failure_when_judge_failed_or_was_cancelled(self) -> None:
        for result in ("failure", "cancelled"):
            with self.subTest(result=result):
                self.publish(result, "")
                self.assert_failure_check(f"The judge job ended with {result}.")

    def test_publishes_failure_for_an_invalid_judge_conclusion(self) -> None:
        for conclusion in ("neutral", "skipped", ""):
            with self.subTest(conclusion=conclusion):
                self.publish("success", conclusion)
                self.assert_failure_check("The judge job returned an invalid verdict.")

    def test_publishes_failure_when_main_advanced_during_the_run(self) -> None:
        self.main = "c" * 40
        self.publish("success", "success")
        self.assert_failure_check("The tip of main changed while the judge ran.")

    def test_judges_against_live_main_when_the_pr_base_is_stale(self) -> None:
        self.pull["base"]["sha"] = "d" * 40
        self.publish("success", "success")
        self.assertEqual(self.requests[-1][3]["conclusion"], "success")
        self.main = "c" * 40
        self.publish("success", "success")
        self.assert_failure_check("The tip of main changed while the judge ran.")

    def test_publishes_failure_for_a_verdict_from_another_utc_day(self) -> None:
        self.publish("success", "success", judged_on="2026-11-18")
        self.assert_failure_check("Judged on another day. Re-run the whole judge.")

    def test_publishes_failure_when_the_judging_date_is_missing(self) -> None:
        for judged_on in (None, ""):
            with self.subTest(judged_on=judged_on):
                self.publish("success", "success", judged_on=judged_on)
                self.assert_failure_check("Judged on another day. Re-run the whole judge.")
