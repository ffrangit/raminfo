import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


PROJECT = Path(__file__).resolve().parents[1]


@unittest.skipIf(os.geteuid() == 0, "El instalador requiere un usuario normal")
class InstallerTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="raminfo test ")
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        self.destination = self.root / "local/bin/raminfo"
        self.destination.parents[1].mkdir()
        self.tools = self.root / "tools"
        self.tools.mkdir()
        self.env = {
            "PATH": f"{self.tools}:/usr/bin:/bin",
            "TMPDIR": str(self.root),
            "CARGO_HOME": str(self.root / "cargo-home"),
            "TEST_PREFIX": str(self.root / "local"),
        }

        # Redirect the fixed installation path only in this disposable copy.
        script = (PROJECT / "install.sh").read_text()
        original = 'INSTALL_PARENT="/usr/local"'
        self.assertEqual(script.count(original), 1)
        (self.root / "install.sh").write_text(
            script.replace(original, 'INSTALL_PARENT="$TEST_PREFIX"')
        )
        manifest = self.root / "Cargo.toml"
        manifest.write_bytes((PROJECT / "Cargo.toml").read_bytes())
        self.binary = self.root / "compiled"
        self.executable(self.binary, 'test "$1" = --help')
        artifact = {
            "reason": "compiler-artifact",
            "manifest_path": str(manifest),
            "target": {"name": "raminfo", "kind": ["bin"]},
            "executable": str(self.binary),
        }
        (self.root / "artifact.json").write_text(json.dumps(artifact))
        self.stub("rustc", 'echo "rustc 1.85.0"\necho "host: x86_64-unknown-linux-gnu"')
        self.stub("cargo", """
if [ "$1" = --version ]; then echo 'cargo 1.85.0'; exit 0; fi
echo "$@" > build-args
cat artifact.json
exit "$BUILD_STATUS"
""")
        self.env["BUILD_STATUS"] = "0"
        self.stub("git", "exit 1")
        for tool in ("curl", "sudo", "rustup"):
            self.stub(tool, 'echo "$0 $*" >> unexpected; exit 1')

    def executable(self, path, code):
        path.write_text("#!/bin/sh\n" + code + "\n")
        path.chmod(0o755)

    def stub(self, name, code):
        self.executable(self.tools / name, code)

    def install(self, *args, expected=0, answer=""):
        result = subprocess.run(
            ["bash", "install.sh", *args], cwd=self.root, env=self.env,
            input=answer, text=True, capture_output=True, timeout=10,
        )
        self.assertEqual(result.returncode, expected, result.stdout + result.stderr)
        self.assertFalse((self.root / "unexpected").exists())
        self.assertFalse(list(self.root.glob("raminfo-install.*")))
        self.assertFalse(list(self.destination.parent.glob(".raminfo.install.*")))
        return result

    def test_offline_install_is_repeatable(self):
        self.install("--offline")
        args = (self.root / "build-args").read_text().split()
        self.assertIn("--locked", args)
        self.assertIn("--offline", args)
        self.assertEqual(self.destination.read_bytes(), self.binary.read_bytes())
        initial = self.destination.stat()
        self.assertEqual(initial.st_mode & 0o777, 0o755)
        self.install("--offline")
        self.assertEqual(initial.st_ino, self.destination.stat().st_ino)

    def test_failed_build_preserves_existing_installation(self):
        self.install("--offline")
        old = self.destination.read_bytes()
        self.executable(self.binary, "exit 0")
        self.env["BUILD_STATUS"] = "1"
        result = self.install("--offline", expected=1)
        self.assertIn("falló la compilación", result.stderr)
        self.assertEqual(self.destination.read_bytes(), old)

    def test_failed_staged_binary_preserves_previous_version(self):
        self.install("--offline")
        old = self.destination.read_bytes()
        self.executable(self.binary, 'test "$0" = "$PWD/compiled"')
        result = self.install("--offline", expected=1)
        self.assertIn("binario temporal", result.stderr)
        self.assertEqual(self.destination.read_bytes(), old)

    def test_rejects_symlink_before_build(self):
        self.destination.parent.mkdir()
        self.destination.symlink_to(self.binary)
        result = self.install("--offline", expected=1)
        self.assertIn("enlace simbólico", result.stderr)
        self.assertTrue(self.destination.is_symlink())
        self.assertFalse((self.root / "build-args").exists())

    def test_dirty_checkout_stops_update_before_fetch(self):
        self.stub("git", """
case "$1" in
    rev-parse) pwd ;;
    config) echo https://github.com/ffrangit/raminfo.git ;;
    symbolic-ref) echo main ;;
    --no-optional-locks) echo " M src/main.rs" ;;
    *) echo "$*" >> unexpected; exit 1 ;;
esac
""")
        result = self.install("--update", expected=1)
        self.assertIn("cambios locales", result.stderr)
        self.assertFalse(self.destination.exists())

    def test_cancelling_toolchain_install_does_not_download(self):
        self.stub("rustc", "exit 1")
        self.stub("rustup", 'if [ "$1" != run ]; then echo "$*" >> unexpected; fi; exit 1')
        result = self.install(answer="n\n")
        self.assertIn("cancelada", result.stdout)
        self.assertFalse(self.destination.exists())


if __name__ == "__main__":
    unittest.main()
