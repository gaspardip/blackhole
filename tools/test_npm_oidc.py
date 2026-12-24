import io
import json
import os
import unittest
from contextlib import redirect_stderr, redirect_stdout
from http.client import HTTPResponse
from pathlib import Path
from unittest.mock import Mock, call, patch


HOST = "run.actions.githubusercontent.com"
ENV = {
    "ACTIONS_ID_TOKEN_REQUEST_URL": f"https://{HOST}/idtoken?api-version=2.0&job=private",
    "ACTIONS_ID_TOKEN_REQUEST_TOKEN": "runner-private",
}
IDENTITY = b'{"value":"github-private"}'
TOKEN = b'{"token":"npm-private"}'


def response(status: int, body: bytes, missing: int = 0) -> HTTPResponse:
    header = f"HTTP/1.1 {status} test\r\nContent-Length: {len(body) + missing}\r\n\r\n"
    socket = Mock()
    socket.makefile.return_value = io.BytesIO(header.encode() + body)
    result = HTTPResponse(socket)
    result.begin()
    return result


class PublisherCheck(unittest.TestCase):
    def test_dispatch_cannot_run_release_steps(self) -> None:
        workflow = (Path(__file__).parents[1] / ".github/workflows/release.yml").read_text()
        self.assertIn("  repository_dispatch:\n    types: [blackhole-npm-oidc-check]", workflow)
        self.assertNotIn("workflow_dispatch", workflow)
        self.assertNotIn("client_payload", workflow)
        self.assertIn("  push:\n    tags: ['v*']", workflow)
        jobs = workflow.split("\njobs:\n", 1)[1]
        diagnostic, release = jobs.split("\n  validate:\n", 1)
        self.assertIn("github.event_name == 'repository_dispatch'", diagnostic)
        self.assertIn("github.event.action == 'blackhole-npm-oidc-check'", diagnostic)
        self.assertIn("github.repository == 'gaspardip/blackhole'", diagnostic)
        self.assertIn("github.ref == 'refs/heads/main' && github.ref_protected", diagnostic)
        self.assertIn("environment: release", diagnostic)
        self.assertIn("contents: read\n      id-token: write", diagnostic)
        self.assertIn('git fetch -q --depth 1 origin "$GITHUB_SHA"', diagnostic)
        self.assertIn("python3 -I tools/npm_oidc.py", diagnostic)
        for forbidden in ("publish", "contents: write", "secrets.", "uses:", "artifact"):
            self.assertNotIn(forbidden, diagnostic)
        for job in (release, release.split("\n  publish:\n", 1)[1]):
            self.assertTrue(job.startswith("    if: github.event_name == 'push' && startsWith(github.ref, 'refs/tags/v')\n"))
        self.assertIn("python3 -I tools/release_tag.py", release)
        self.assertIn("\n  packaging:\n    needs: validate\n", release)
        self.assertIn("\n  proof:\n    needs: packaging\n", release)
        self.assertIn("\n  name-guard:\n    needs: [validate, packaging]\n", release)

    def run_check(self, expected: str, *replies: tuple[int, bytes] | HTTPResponse | Exception,
                  env: dict[str, str] = ENV) -> list[Mock]:
        import npm_oidc

        connections = []
        for reply in replies:
            connection = Mock()
            if isinstance(reply, Exception):
                connection.getresponse.side_effect = reply
            else:
                connection.getresponse.return_value = response(*reply) if isinstance(reply, tuple) else reply
            connections.append(connection)
        output = io.StringIO()
        with patch.dict(os.environ, env, clear=True), redirect_stderr(output), redirect_stdout(output), \
                patch("npm_oidc.HTTPSConnection", side_effect=connections) as connect:
            status = npm_oidc.main()
        self.assertEqual(status, 0 if expected.endswith("exchange succeeded\n") else 1)
        self.assertEqual(output.getvalue(), expected)
        self.assertEqual(connect.call_args_list, [
            call(host, timeout=10) for host in (HOST, "registry.npmjs.org")[:len(connections)]
        ])
        for connection in connections:
            connection.close.assert_called_once_with()
        return connections

    def test_only_exchange_an_identity_for_the_scoped_package(self) -> None:
        github, registry = self.run_check("GitHub identity succeeded\nnpm exchange succeeded\n",
                                         (200, IDENTITY), (201, TOKEN))
        github.request.assert_called_once_with(
            "GET", "/idtoken?api-version=2.0&job=private&audience=npm%3Aregistry.npmjs.org",
            headers={"Accept": "application/json", "Authorization": "Bearer runner-private"},
        )
        registry.request.assert_called_once_with(
            "POST", "/-/npm/v1/oidc/token/exchange/package/@gaspardip%2fblackhole",
            headers={"Accept": "application/json", "Authorization": "Bearer github-private"},
        )

    def test_truncation_after_valid_json_is_a_failed_exchange(self) -> None:
        self.run_check("GitHub identity failed\n", response(200, IDENTITY, missing=32))
        self.run_check("GitHub identity succeeded\nnpm exchange failed\n",
                       (200, IDENTITY), response(200, TOKEN, missing=32))

    def test_refuse_missing_credentials_and_untrusted_urls_before_connecting(self) -> None:
        for url in ("", "http://" + HOST, "https://fakeactions.githubusercontent.com", "https://" + HOST + "@evil.invalid",
                    "https://" + HOST + ":8443", "https://" + HOST + "/id?audience=other"):
            with self.subTest(url=url):
                self.run_check("GitHub identity failed\n", env={**ENV, "ACTIONS_ID_TOKEN_REQUEST_URL": url})
        for token in ("", " ", "private\nvalue"):
            self.run_check("GitHub identity failed\n", env={**ENV, "ACTIONS_ID_TOKEN_REQUEST_TOKEN": token})
        self.run_check("GitHub identity failed\n", env={})

    def test_fail_closed_at_the_right_stage_without_printing_credentials_or_following_redirects(self) -> None:
        for failure in (TimeoutError("private"), (200, b"private"), (200, b"[]"),
                        (200, b" " * 65536 + IDENTITY), (200, b" " * 65536 + TOKEN),
                        (302, IDENTITY), (401, TOKEN)):
            with self.subTest(failure=type(failure)):
                suffix = f" (HTTP {failure[0]})" if isinstance(failure, tuple) and failure[0] >= 300 else ""
                self.run_check(f"GitHub identity failed{suffix}\n", failure)
                self.run_check(f"GitHub identity succeeded\nnpm exchange failed{suffix}\n", (200, IDENTITY), failure)
        for value in (None, 42, "", " ", "a b", "a\nb", "a\x7fb", "a\u00a0b"):
            body = json.dumps({"value": value, "token": value}).encode()
            self.run_check("GitHub identity failed\n", (200, body))
            self.run_check("GitHub identity succeeded\nnpm exchange failed\n", (200, IDENTITY), (200, body))
