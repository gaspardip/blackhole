import hashlib
import json
import os
import platform
import re
import selectors
import shlex
import signal
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BINARIES = {
    "aarch64-apple-darwin": "darwin-arm64",
    "x86_64-apple-darwin": "darwin-x64",
    "aarch64-unknown-linux-gnu": "linux-arm64",
    "x86_64-unknown-linux-gnu": "linux-x64",
}


class Distribution(unittest.TestCase):
    def setUp(self) -> None:
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.package = self.root / "package"

    def stage(self, *args: str, check: bool = True) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [sys.executable, ROOT / "tools/stage_npm.py", self.root, self.package, *args],
            check=check, capture_output=True, text=True,
        )

    def write_input(self, triple: str, content: bytes | None = None) -> None:
        binary = self.root / triple / "release" / "blackhole"
        binary.parent.mkdir(parents=True)
        binary.write_bytes(triple.encode() if content is None else content)

    def test_crate_contains_only_rust_sources_and_package_metadata(self) -> None:
        files = subprocess.check_output(
            ["cargo", "package", "--offline", "--locked", "--allow-dirty", "--list"],
            cwd=ROOT, text=True,
        ).splitlines()
        self.assertEqual(set(files), {
            ".cargo_vcs_info.json", "Cargo.toml", "Cargo.toml.orig", "Cargo.lock",
            "README.md", "LICENSE", "THIRD_PARTY_NOTICES.md",
            *(p.relative_to(ROOT).as_posix() for p in (ROOT / "src").rglob("*.rs")),
        })

    def test_launcher_reports_an_unexecutable_binary_without_a_signal(self) -> None:
        arch = {"x86_64": "x64", "aarch64": "arm64", "arm64": "arm64"}.get(platform.machine())
        triple = next((t for t, name in BINARIES.items() if name == f"{sys.platform}-{arch}"), None)
        for target in BINARIES:
            self.write_input(target)
        self.stage()
        manifest = json.loads((self.package / "package.json").read_text())
        for binary in (self.package / "native").glob("*/blackhole"):
            binary.chmod(0o644)
        link = self.root / "linked cli"
        link.symlink_to(self.package / manifest["bin"]["blackhole"])
        for env in [os.environ, {**os.environ, "NODE_OPTIONS": "--input-type=module"}]:
            result = subprocess.run([link], env=env, capture_output=True)
            if triple:
                self.assertEqual(result.returncode, 126, result.stderr)
            else:
                self.assertGreater(result.returncode, 0, result.stderr)

    def test_launcher_rejects_a_damaged_native_executable(self) -> None:
        for target in BINARIES:
            self.write_input(target, b"#!/bin/sh\necho original\n")
        self.stage()
        link = self.root / "linked cli"
        link.symlink_to(self.package / "blackhole")
        binaries = list((self.package / "native").glob("*/blackhole"))
        self.assertEqual(subprocess.check_output([link]), b"original\n")
        if os.geteuid() != 0:
            for binary in binaries:
                binary.chmod(0o111)
            result = subprocess.run([link], capture_output=True)
            self.assertEqual(result.returncode, 126, result)
            self.assertIn(b"blackhole: cannot verify", result.stderr)
            for binary in binaries:
                binary.chmod(0o755)
        for damage in [b"#!/bin/sh\necho tampered\n", b"echo sentinel\nexit 0\n", b"", None]:
            with self.subTest(damage=damage):
                for binary in binaries:
                    if damage is None:
                        binary.rename(binary.with_suffix(".missing"))
                    else:
                        binary.write_bytes(damage)
                if damage and damage.startswith(b"#!"):
                    self.assertEqual(subprocess.check_output([binaries[0]]), b"tampered\n")
                result = subprocess.run([link, "--version"], capture_output=True)
                self.assertEqual(result.returncode, 126, result)
                self.assertEqual(result.stdout, b"")
                self.assertIn(b"blackhole: cannot verify", result.stderr)

    def test_launcher_preserves_native_pid_arguments_stdin_and_status(self) -> None:
        for target in BINARIES:
            self.write_input(target, b'#!/bin/sh\necho "$$"\nread -r line\necho "$1:$line"\nexit 42\n')
        self.stage()
        cli = self.package / "blackhole"
        result = subprocess.run([cli, "two words"], input=b"hello\n", capture_output=True)
        self.assertEqual(result.returncode, 42, result)
        self.assertEqual(result.stdout.splitlines()[1:], [b"two words:hello"])
        with subprocess.Popen([cli], stdin=subprocess.PIPE, stdout=subprocess.PIPE, start_new_session=True) as child:
            try:
                with selectors.DefaultSelector() as ready:
                    ready.register(child.stdout, selectors.EVENT_READ)
                    self.assertTrue(ready.select(timeout=10))
                    self.assertEqual(child.stdout.readline(), f"{child.pid}\n".encode())
                child.terminate()
                self.assertEqual(child.wait(timeout=10), -signal.SIGTERM)
            finally:
                try:
                    os.killpg(child.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass

    def test_release_stages_each_native_executable_and_notices(self) -> None:
        for triple in BINARIES:
            self.write_input(triple)
        self.stage()
        manifest = json.loads((self.package / "package.json").read_text())
        self.assertEqual(manifest["name"], "@gaspardip/blackhole")
        self.assertFalse(manifest.get("private"))
        self.assertTrue((self.package / manifest["bin"]["blackhole"]).is_file())
        for triple, platform in BINARIES.items():
            binary = self.package / "native" / platform / "blackhole"
            self.assertEqual(binary.read_text(), triple)
            self.assertTrue(binary.stat().st_mode & 0o111)
            self.assertEqual(manifest["nativeSha256"][platform], hashlib.sha256(triple.encode()).hexdigest())
        for notice in ["LICENSE", "THIRD_PARTY_NOTICES.md"]:
            self.assertEqual((self.package / notice).read_bytes(), (ROOT / notice).read_bytes())

    def test_missing_input_names_the_binary_and_leaves_destination_available(self) -> None:
        missing = "x86_64-unknown-linux-gnu"
        for triple in BINARIES.keys() - {missing}:
            self.write_input(triple)
        result = self.stage(check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(missing, result.stderr)
        self.assertFalse(self.package.exists())

    def test_single_target_is_a_private_platform_specific_smoke_package(self) -> None:
        triple = "x86_64-unknown-linux-gnu"
        self.write_input(triple)
        self.stage("--smoke-target", triple)
        manifest = json.loads((self.package / "package.json").read_text())
        self.assertTrue(manifest["private"])
        self.assertEqual(manifest["os"], ["linux"])
        self.assertEqual(manifest["cpu"], ["x64"])
        self.assertEqual(list((self.package / "native").iterdir()), [self.package / "native/linux-x64"])

    def test_npm_and_pnpm_read_each_workflow_tarball_as_a_file(self) -> None:
        # npm reads a bare `dist/name.tgz` as the GitHub repository dist/name and runs git ls-remote on it.
        bare = []
        for workflow in sorted((ROOT / ".github/workflows").glob("*.yml")):
            for number, line in enumerate(workflow.read_text().splitlines(), 1):
                if not re.search(r"(^|[\s:])p?npm\s", line):
                    continue
                for word in shlex.split(line.partition("run:")[2] or line):
                    if word.endswith(".tgz") and not word.startswith(("./", "/", "$PWD/", "${PWD}/")):
                        bare.append(f"{workflow.name}:{number} {word}")
        self.assertEqual(bare, [])
