import json
import os
import pty
import select
import signal
import subprocess
import tempfile
import termios
import time
import unittest
from contextlib import contextmanager
from pathlib import Path


BINARY = Path(os.environ.get("CARGO_TARGET_DIR", "target")) / "debug/raminfo"
EXIT_ACTIONS = (b"q", b"\x1b", b"\x03", signal.SIGINT, signal.SIGTERM, signal.SIGHUP)


class WatchTests(unittest.TestCase):
    def test_restores_terminal(self):
        for action in EXIT_ACTIONS:
            with self.subTest(action=action), self.monitor([BINARY, "--watch"]) as screen:
                master, slave, original, process = screen
                self.assert_exits(master, slave, original, process, action)

    def test_ranking_toggles_and_resizes(self):
        with self.monitor([BINARY, "--watch"], size=(25, 52)) as screen:
            master, slave, original, process = screen
            os.write(master, b"p")
            self.read_until(master, b"NOMBRE")
            termios.tcsetwinsize(slave, (24, 120))
            process.send_signal(signal.SIGWINCH)
            self.read_until(master, b"RAM", b"Swap")
            os.write(master, b"p")
            self.read_until(master, b"Procesos")
            self.assert_exits(master, slave, original, process, b"q")

    def test_exits_while_process_scan_is_blocked(self):
        build = subprocess.run(
            [
                "cargo", "test", "--locked", "--offline", "--bin", "raminfo",
                "--no-run", "--message-format=json",
            ],
            check=True, capture_output=True, text=True, timeout=120,
        )
        messages = (json.loads(line) for line in build.stdout.splitlines())
        test_binary = next(
            message["executable"] for message in messages
            if message["reason"] == "compiler-artifact"
            and message["target"]["name"] == "raminfo"
            and message["profile"]["test"]
            and message["executable"]
        )
        argv = [
            test_binary, "watch::tests::watch_with_blocked_process_scan",
            "--exact", "--ignored", "--nocapture",
        ]
        with tempfile.TemporaryDirectory(prefix="raminfo-watch-") as tmp:
            for index, action in enumerate(EXIT_ACTIONS):
                ready = Path(tmp) / str(index)
                env = dict(os.environ, RAMINFO_TEST_SCAN_STARTED=str(ready))
                with self.subTest(action=action), self.monitor(argv, env=env) as screen:
                    master, slave, original, process = screen
                    os.write(master, b"p")
                    deadline = time.monotonic() + 3
                    while not ready.exists():
                        if process.poll() is not None or time.monotonic() >= deadline:
                            self.fail("No empezó el escaneo de prueba")
                        time.sleep(0.01)
                    self.assert_exits(master, slave, original, process, action)

    @contextmanager
    def monitor(self, argv, size=(24, 90), env=None):
        master, slave = pty.openpty()
        try:
            termios.tcsetwinsize(slave, size)
            original = termios.tcgetattr(slave)
            process = subprocess.Popen(
                argv, stdin=slave, stdout=slave, stderr=slave, env=env,
                start_new_session=True,
            )
            try:
                screen = self.read_until(master, b"Salir")
                self.assertIn(b"\x1b[?1049h", screen)
                self.assertIn(b"\x1b[?25l", screen)
                self.assertFalse(termios.tcgetattr(slave)[3] & termios.ECHO)
                yield master, slave, original, process
            finally:
                if process.poll() is None:
                    process.kill()
                    process.wait()
        finally:
            os.close(master)
            os.close(slave)

    def assert_exits(self, master, slave, original, process, action):
        if isinstance(action, bytes):
            os.write(master, action)
        else:
            process.send_signal(action)
        self.assertEqual(process.wait(timeout=2), 0)
        self.assertEqual(termios.tcgetattr(slave), original)
        self.read_until(master, b"\x1b[?1049l", b"\x1b[?25h")

    def read_until(self, fd, *markers):
        data = bytearray()
        deadline = time.monotonic() + 3
        while not all(marker in data for marker in markers):
            remaining = deadline - time.monotonic()
            if remaining <= 0 or not select.select([fd], [], [], remaining)[0]:
                self.fail(f"Faltan secuencias de {markers!r} en la terminal")
            data.extend(os.read(fd, 16384))
        return data


if __name__ == "__main__":
    unittest.main()
