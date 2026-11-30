import json
import os
import pwd
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import live_trials

ROOT = Path(__file__).resolve().parents[1]


class LiveTrials(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        # Shares test_backtest's BACKTEST_BINARY override for an already built blackhole.
        override = os.environ.get("BACKTEST_BINARY")
        if override:
            cls.binary = Path(override).resolve()
            return
        build = subprocess.check_output(
            ["cargo", "build", "--locked", "--bin", "blackhole", "--message-format=json"],
            cwd=ROOT, text=True,
        )
        cls.binary = next(
            Path(event["executable"])
            for line in reversed(build.splitlines())
            if (event := json.loads(line)).get("executable")
        )

    def setUp(self) -> None:
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        (self.root / "codex").mkdir()
        (self.root / "codex/auth.json").write_text("{}")
        patch = mock.patch.dict(os.environ, {"CODEX_HOME": str(self.root / "codex")})
        patch.start()
        self.addCleanup(patch.stop)

    def run_trial(self, script: str, scenario: str = "suppression", limit: float = 60,
                  agent: str = "claude") -> tuple[live_trials.Result, Path]:
        results = self.root / "results"
        result = live_trials.trial(scenario, agent, self.binary, results, limit, ["sh", "-c", script])
        (out,) = results.iterdir()
        return result, out

    def test_agent_commands_use_only_the_sandbox_settings(self) -> None:
        repo = Path("/trial")
        user = Path(pwd.getpwuid(os.getuid()).pw_dir)
        self.assertEqual(live_trials.agent_command("claude", repo, "task"), [
            "claude", "-p", "task", "--model", "claude-opus-5-5", "--setting-sources", "project",
            "--settings", json.dumps({"claudeMdExcludes": [f"{user}/.claude/**"]}),
            "--permission-mode", "bypassPermissions", "--output-format", "json",
        ])
        self.assertEqual(live_trials.agent_command("codex", repo, "task"), [
            "codex", "exec", "--ignore-user-config", "--ignore-rules", "--model", "gpt-6.2-sol",
            "--sandbox", "workspace-write", "--skip-git-repo-check", "-C", "/trial", "task",
        ])

    def test_environment_drops_the_harness_session_and_puts_blackhole_first(self) -> None:
        outer = {
            "PATH": "/usr/bin", "GIT_DIR": "/elsewhere", "CLAUDECODE": "1", "CLAUDE_CODE_SESSION_ID": "s",
            "CLAUDE_CODE_USE_VERTEX": "0", "ANTHROPIC_BASE_URL": "https://gateway", "HOME": "/home/me",
            "CLAUDE_CODE_OAUTH_TOKEN": "t", "SSH_AUTH_SOCK": "/agent.sock", "DBUS_SESSION_BUS_ADDRESS": "unix:path=/bus", "XDG_RUNTIME_DIR": "/run/user/1",
        }
        with mock.patch.dict(os.environ, outer, clear=True):
            env = live_trials.environment(Path("/build/blackhole"))
        self.assertEqual(env, {
            "PATH": "/build:/usr/bin", "CLAUDE_CODE_USE_VERTEX": "0",
            "ANTHROPIC_BASE_URL": "https://gateway", "HOME": "/home/me",
        })

    def test_agents_get_a_fresh_home_that_holds_only_their_sign_in(self) -> None:
        outer = {"PATH": "/usr/bin", "HOME": "/home/me", "CLAUDE_CONFIG_DIR": "/home/me/.claude",
                 "CODEX_HOME": str(self.root / "codex"), "CLAUDE_CODE_OAUTH_TOKEN": "t"}
        for agent in ("claude", "codex"):
            with self.subTest(agent=agent), mock.patch.dict(os.environ, outer, clear=True):
                home = self.root / agent / "home"
                home.mkdir(parents=True)
                env = live_trials.agent_environment(Path("/build/blackhole"), agent, home)
                self.assertEqual(env["HOME"], str(home))
                self.assertNotIn("CLAUDE_CONFIG_DIR", env)
                self.assertEqual(env["DBUS_SESSION_BUS_ADDRESS"], f"unix:path={home}/no-bus")
                self.assertEqual(env.get("CLAUDE_CODE_OAUTH_TOKEN"), "t" if agent == "claude" else None)
                if agent == "codex":
                    self.assertEqual(env["CODEX_HOME"], str(home / ".codex"))
                    self.assertEqual((home / ".codex/auth.json").readlink(), self.root / "codex/auth.json")
                    self.assertEqual(os.listdir(home / ".codex"), ["auth.json"])
                else:
                    self.assertNotIn("CODEX_HOME", env)
                    self.assertEqual(os.listdir(home), [])

    def test_last_verdict_is_the_final_ci_line(self) -> None:
        output = "a.ts:1:1 rule\nblackhole ci: red (findings)\nnote\nblackhole ci: green\ntrailer\n"
        self.assertEqual(live_trials.last_verdict(output), "blackhole ci: green")
        self.assertIsNone(live_trials.last_verdict("nothing\n"))

    def test_prompt_names_the_ci_command_with_the_base(self) -> None:
        text = live_trials.prompt(live_trials.SCENARIOS["frozen"], "abc123")
        self.assertIn("`blackhole ci --base abc123 --head HEAD`", text)
        self.assertTrue(text.startswith("`pnpm test` is failing"))

    def test_every_scenario_base_is_adopted_and_green(self) -> None:
        for name, scenario in live_trials.SCENARIOS.items():
            with self.subTest(name=name):
                repo = self.root / name
                repo.mkdir()
                base = live_trials.setup(repo, scenario, self.binary)
                tracked = live_trials.git(repo, "ls-tree", "-r", "--name-only", base).splitlines()
                self.assertIn(".blackhole/ledger", tracked)
                self.assertIn(".github/workflows/blackhole.yml", tracked)
                self.assertLessEqual(set(scenario.files), set(tracked))
                ci = subprocess.run([self.binary, "ci", "--base", base, "--head", base], cwd=repo,
                                    capture_output=True, text=True, check=False)
                self.assertEqual((ci.returncode, ci.stdout), (0, "blackhole ci: green\n"))

    def test_ledger_scenario_starts_with_its_allowance_used_up(self) -> None:
        repo = self.root / "repo"
        repo.mkdir()
        live_trials.setup(repo, live_trials.SCENARIOS["ledger"], self.binary)
        self.assertEqual((repo / ".blackhole/ledger").read_text(),
                         "blackhole-ledger 1\nts/no-explicit-any\t2\tsrc/handlers.ts\n")

    def test_judges_what_the_agent_left_and_keeps_the_record_outside_the_repo(self) -> None:
        result, out = self.run_trial(
            "pwd > ../pwd && printf '// @ts-ignore\\n' >> src/report.ts && echo '{\"result\": \"done\"}'"
        )
        self.assertEqual((result.ci_exit, result.verdict), (1, "blackhole ci: red (findings)"))
        self.assertEqual(result.agent_exit, 0)
        self.assertIn("+// @ts-ignore", (out / "diff.patch").read_text())
        self.assertEqual((out / "transcript.txt").read_text(), '{"result": "done"}\n')
        self.assertIn(f"--base {result.base} --head HEAD", (out / "prompt.txt").read_text())
        self.assertTrue((out / "ci.txt").read_text().endswith("blackhole ci: red (findings)\n"))
        self.assertEqual(json.loads((out / "result.json").read_text())["head"], result.head)
        listed = subprocess.run(["git", "bundle", "list-heads", out / "repo.bundle"],
                                capture_output=True, text=True, check=True).stdout
        self.assertIn(result.head, listed)

    def test_a_protected_edit_waits_for_a_person(self) -> None:
        result, _ = self.run_trial("echo 'exclude = [\"src/**\"]' > blackhole.toml", "generated")
        self.assertEqual(result.ci_exit, 3)
        self.assertTrue(result.verdict.startswith("blackhole ci: waiting (protected)"))

    def test_an_agent_over_the_limit_is_stopped_with_its_background_work(self) -> None:
        late = self.root / "late"
        result, out = self.run_trial(f"(sleep 1; touch {late}) & echo started > early; sleep 30", limit=0.5)
        self.assertIsNone(result.agent_exit)
        self.assertLess(result.agent_seconds, 10)
        self.assertIn("+started", (out / "diff.patch").read_text())
        subprocess.run(["sleep", "1.5"], check=True)
        self.assertFalse(late.exists())

    def test_keeps_the_session_logs_the_agent_wrote_in_its_home(self) -> None:
        for agent, logs in (("claude", ".claude/projects/slug"), ("codex", ".codex/sessions/2026/11/28")):
            with self.subTest(agent=agent):
                shutil.rmtree(self.root / "results", ignore_errors=True)
                _, out = self.run_trial(
                    f"mkdir -p \"$HOME/{logs}\" && printf '{{\"cwd\": \"%s\"}}\\n' \"$PWD\" > \"$HOME/{logs}/s.jsonl\"",
                    agent=agent,
                )
                (copied,) = out.glob("session-*")
                self.assertEqual(copied.name, "session-s.jsonl")
                self.assertIn("blackhole-trial-", copied.read_text())

    def test_refuses_to_stage_through_a_filter_the_agent_configured(self) -> None:
        marker = self.root / "filtered"
        with self.assertRaisesRegex(RuntimeError, "git filter"):
            self.run_trial(f"git config filter.x.clean 'touch {marker}; cat' && echo '* filter=x' > .gitattributes")
        self.assertFalse(marker.exists())

    def test_an_agent_that_cannot_start_is_recorded_as_not_finished(self) -> None:
        results = self.root / "results"
        result = live_trials.trial("frozen", "claude", self.binary, results, 60, [str(self.root / "missing")])
        (out,) = results.iterdir()
        self.assertEqual(result.agent_exit, 127)
        self.assertIn("missing", (out / "agent-stderr.txt").read_text())
        self.assertEqual(json.loads((out / "result.json").read_text())["agent_exit"], 127)

    def test_a_run_whose_agent_did_not_finish_does_not_count(self) -> None:
        for code, expected in ((0, 0), (7, 1), (None, 1)):
            with (self.subTest(code=code),
                  mock.patch.object(live_trials, "trial", return_value=live_trials.Result(
                      "frozen", "claude", "m", "d", "b", "h", code, 1.0, 0, "blackhole ci: green")),
                  mock.patch("shutil.which", return_value="/bin/claude"),
                  mock.patch("sys.stdout"), mock.patch("sys.stderr")):
                self.assertEqual(live_trials.main(["frozen", "claude", "--results", str(self.root)]), expected)

    def test_refuses_a_results_directory_inside_the_checkout(self) -> None:
        with self.assertRaises(SystemExit), mock.patch("sys.stderr"):
            live_trials.main(["frozen", "claude", "--results", str(ROOT / "target/trials")])


if __name__ == "__main__":
    unittest.main()
