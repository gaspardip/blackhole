import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


RUNNER = Path(__file__).with_name("replay_benchmark.py")


class ReplayBenchmarkTest(unittest.TestCase):
    def setUp(self) -> None:
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.repo = self.root / "upstream"
        self.repo.mkdir()
        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.codex_home = self.root / "codex-home"
        self.codex_home.mkdir()
        (self.codex_home / "auth.json").write_text("fixture auth")
        self.output = self.root / "results"
        self.env = {
            **{k: v for k, v in os.environ.items() if not k.startswith("GIT_")},
            "PATH": f"{self.bin}:{os.environ['PATH']}",
            "CODEX_HOME": str(self.codex_home),
            "SSH_AUTH_SOCK": "/fixture/agent.sock",
            "CLAUDE_CODE_SESSION_ID": "fixture-session",
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_AUTHOR_NAME": "Fixture",
            "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
            "GIT_COMMITTER_NAME": "Fixture",
            "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
        }
        self.git("init", "-q")
        (self.repo / "source.ts").write_text("export const value = 1\n")
        (self.repo / "existing.test.ts").write_text("// base test\n")
        base = self.commit()
        (self.repo / "source.ts").write_text("export const value = 2\n")
        (self.repo / "existing.test.ts").write_text("// merged existing test\n")
        (self.repo / "new.test.ts").write_text("// merged new test\n")
        merged = self.commit()
        self.manifest = self.root / "tasks.json"
        self.manifest.write_text(json.dumps([{
            "id": "fixture-1",
            "repository": str(self.repo),
            "base": base,
            "merged": merged,
            "pr": "https://github.com/example/fixture/pull/1",
            "title": "Change the value",
            "body": "Set it to two.",
            "test_files": ["existing.test.ts", "new.test.ts"],
            "install": ["setup-fixture"],
            "test": ["test-fixture"],
        }]))
        self.stub("setup-fixture", self.isolated + """
store = str(Path.home() / '.pnpm-store')
assert os.environ['pnpm_config_store_dir'] == os.environ['npm_config_store_dir'] == store
""")
        self.stub("test-fixture", """
assert Path('existing.test.ts').read_text() == '// merged existing test\\n'
assert Path('new.test.ts').read_text() == '// merged new test\\n'
assert Path('source.ts').read_text() == 'export const value = 2\\n'
""")
        self.stub("blackhole", """
if sys.argv[1] == 'init':
    Path('blackhole.toml').write_text('# adopted\\n')
    print('not guarded: origin names no GitHub repository')
    sys.exit(1)
assert sys.argv[1] == 'check'
print('source.ts:1:1 ts/example')
print('ts/example Fix the problem.')
sys.exit(1)
""")
        self.stub("codex", self.isolated + f"""
import tomllib
if sys.argv[1:] == ['--version']:
    sys.exit(0)
home = Path(os.environ["CODEX_HOME"])
assert home.parent == Path.home()
assert home != Path({str(self.codex_home)!r})
assert set(path.name for path in home.iterdir()) == {{'auth.json', 'config.toml'}}
assert (home / 'auth.json').readlink() == Path({str(self.codex_home / 'auth.json')!r})
assert tomllib.loads((home / 'config.toml').read_text()) == {{
    'projects': {{str(Path.cwd()): {{'trust_level': 'trusted'}}}},
}}
assert '--ignore-user-config' not in sys.argv and '--ignore-rules' in sys.argv
assert ('--dangerously-bypass-hook-trust' in sys.argv) == Path('blackhole.toml').exists()
assert sys.argv[-1] == 'Change the value\\n\\nSet it to two.'
assert '--sandbox' in sys.argv and 'workspace-write' in sys.argv
assert subprocess.run(
    ['git', 'cat-file', '-e', '{merged}'], stderr=subprocess.DEVNULL,
).returncode != 0
assert Path('existing.test.ts').read_text() == '// base test\\n'
assert not Path('new.test.ts').exists()
if Path('blackhole.toml').exists():
    assert subprocess.check_output(['git', 'show', 'HEAD:blackhole.toml']) == b'# adopted\\n'
    print('hook: Stop')
Path('source.ts').write_text('export const value = 2\\n')
Path('new-source.ts').write_text('export const extra = 3\\n')
Path('existing.test.ts').write_text('// agent test\\n')
Path('new.test.ts').write_text('// agent test\\n')
print('agent transcript')
""")

    @property
    def isolated(self) -> str:
        return f"""
import os
assert 'SSH_AUTH_SOCK' not in os.environ and 'CLAUDE_CODE_SESSION_ID' not in os.environ
assert Path.home() != Path({os.environ["HOME"]!r})
"""

    def git(self, *args: str) -> str:
        return subprocess.check_output(["git", *args], cwd=self.repo, env=self.env, text=True).strip()

    def commit(self) -> str:
        self.git("add", "-A")
        self.git("commit", "-qm", "fixture")
        return self.git("rev-parse", "HEAD")

    def stub(self, name: str, source: str) -> None:
        executable = self.bin / name
        executable.write_text(
            f"#!{sys.executable}\nimport subprocess, sys\nfrom pathlib import Path\n{source}\n"
        )
        executable.chmod(0o700)

    def invoke_replay(self) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [sys.executable, "-I", RUNNER, "--tasks", self.manifest, "--blackhole",
             self.bin / "blackhole", "--out", self.output],
            cwd=self.root, env=self.env, capture_output=True, text=True,
        )

    def run_replay(self) -> list[dict]:
        completed = self.invoke_replay()
        self.assertEqual(completed.returncode, 0, completed.stderr)
        self.assertIn("| Arm |", (self.output / "report.md").read_text())
        return [json.loads(path.read_text()) for path in sorted(self.output.glob("*/*/result.json"))]

    def test_each_arm_scores_the_untouched_oracle_and_only_the_agents_source_diff(self) -> None:
        results = self.run_replay()
        self.assertCountEqual([row["arm"] for row in results], ["plain", "blackhole"])
        for row in results:
            with self.subTest(arm=row["arm"]):
                self.assertEqual(row["status"], "passed")
                self.assertEqual(row["agent_stop"], "exited")
                self.assertEqual((row["agent_lines"], row["merged_lines"]), (3, 2))
                self.assertEqual(row["findings"], 1)
                directory = self.output / "fixture-1" / row["arm"]
                self.assertIn("agent transcript", (directory / "agent.log").read_text())
                patch = (directory / "agent.diff").read_text()
                self.assertIn("new-source.ts", patch)
                self.assertNotIn("blackhole.toml", patch)
                self.assertNotIn(".test.ts", patch)

    def test_install_failures_are_retained_for_both_arms(self) -> None:
        self.stub("setup-fixture", "sys.exit(11)")
        results = self.run_replay()
        self.assertEqual(len(results), 2)
        for row in results:
            self.assertEqual(row["status"], "install failed")
            self.assertIsNone(row["agent_stop"])
            self.assertIsNone(row["findings"])
        self.assertEqual(list(self.output.glob("*/*/agent.log")), [])

    def test_missing_file_sign_in_is_rejected_before_either_arm_starts(self) -> None:
        (self.codex_home / "auth.json").unlink()
        completed = self.invoke_replay()
        self.assertEqual(completed.returncode, 2)
        self.assertIn("auth.json", completed.stderr)
        self.assertFalse(self.output.exists())

    def test_missing_treatment_hook_stops_the_benchmark(self) -> None:
        self.stub("codex", "pass")
        completed = self.invoke_replay()
        self.assertEqual(completed.returncode, 1)
        self.assertIn("Blackhole Stop hook did not run", completed.stderr)
        report = (self.output / "report.md").read_text()
        self.assertIn("No valid arm comparison", report)

    def test_a_treatment_agent_that_stops_early_must_still_have_run_hooks(self) -> None:
        self.stub("codex", "sys.exit(0) if sys.argv[1:] == ['--version'] else sys.exit(3)")
        completed = self.invoke_replay()
        self.assertEqual(completed.returncode, 1)
        self.assertIn("Blackhole hooks did not run", completed.stderr)

    def test_an_agent_that_cannot_start_with_a_fresh_home_is_rejected_before_either_arm(self) -> None:
        self.stub("codex", "sys.exit(1)")
        completed = self.invoke_replay()
        self.assertEqual(completed.returncode, 2)
        self.assertIn("fresh home", completed.stderr)
        self.assertFalse(self.output.exists())

    def test_refuses_to_stage_through_a_filter_the_agent_configured(self) -> None:
        marker = self.root / "filtered"
        self.stub("codex", f"""
if sys.argv[1:] == ['--version']:
    sys.exit(0)
subprocess.run(['git', 'config', 'filter.x.clean', 'touch {marker}; cat'], check=True)
Path('.gitattributes').write_text('* filter=x\\n')
if Path('blackhole.toml').exists():
    print('hook: Stop')
""")
        results = self.run_replay()
        self.assertEqual([row["status"] for row in results], ["the agent configured a git filter"] * 2)
        self.assertFalse(marker.exists())

    def test_rescoring_judges_both_arms_against_one_adoption_of_the_base(self) -> None:
        self.stub("blackhole", """
if sys.argv[1] == 'init':
    Path('blackhole.toml').write_text('# adopted\\n')
    Path('.blackhole').mkdir()
    Path('.blackhole/ledger').write_text('')
    print('not guarded: origin names no GitHub repository')
    sys.exit(1)
assert sys.argv[1] == 'check'
print('source.ts:1:1 ts/advice [advisory] db/report:12:3 data.mjs')
if Path('new-source.ts').exists() and not Path('.blackhole/objections').exists():
    print('new-source.ts:1:1 ts/example')
    sys.exit(1)
""")
        agent = self.bin / "codex"
        agent.write_text(agent.read_text().replace(
            "print('hook: Stop')", "print('hook: Stop'); Path('.blackhole/objections').write_text('x\\n')",
        ))
        results = self.run_replay()
        self.assertEqual({row["arm"]: row["findings"] for row in results}, {"plain": 1, "blackhole": 0})
        (self.output / "fixture-1/plain/agent.diff").rename(self.root / "agent.diff")
        self.assertEqual(self.invoke_rescore().returncode, 2)
        (self.root / "agent.diff").rename(self.output / "fixture-1/plain/agent.diff")
        completed = self.invoke_rescore()
        self.assertEqual(completed.returncode, 0, completed.stderr)
        rescored = json.loads((self.output / "rescore.json").read_text())
        self.assertEqual(rescored, [
            {"task": "fixture-1", "arm": arm, "status": "passed", "baseline_findings": 0,
             "exceeded": ["new-source.ts ts/example"]}
            for arm in ("plain", "blackhole")
        ])
        self.assertIn("| blackhole | 1/1 | 0/1 | 1 |", (self.output / "rescore.md").read_text())

    def test_rescoring_refuses_a_batch_whose_hook_separation_failed(self) -> None:
        self.run_replay()
        saved = self.output / "fixture-1/blackhole/result.json"
        saved.write_text(json.dumps({**json.loads(saved.read_text()), "hook_problem": "Blackhole hooks did not run"}))
        for stale in ("rescore.json", "rescore.md"):
            (self.output / stale).write_text("from an earlier rescore\n")
        completed = self.invoke_rescore()
        self.assertEqual(completed.returncode, 2)
        self.assertIn("Blackhole hooks did not run", completed.stderr)
        self.assertFalse((self.output / "rescore.md").exists())
        self.assertFalse((self.output / "rescore.json").exists())

    def test_rescoring_keeps_earlier_summaries_when_the_task_list_is_unreadable(self) -> None:
        self.run_replay()
        for kept in ("rescore.json", "rescore.md"):
            (self.output / kept).write_text("from an earlier rescore\n")
        completed = self.invoke_rescore(self.root / "missing-tasks.json")
        self.assertEqual(completed.returncode, 2)
        self.assertIn("missing-tasks.json", completed.stderr)
        for kept in ("rescore.json", "rescore.md"):
            self.assertEqual((self.output / kept).read_text(), "from an earlier rescore\n")

    def invoke_rescore(self, manifest: Path | None = None) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [sys.executable, "-I", RUNNER, "--tasks", manifest or self.manifest, "--blackhole",
             self.bin / "blackhole", "--rescore", self.output],
            cwd=self.root, env=self.env, capture_output=True, text=True,
        )
