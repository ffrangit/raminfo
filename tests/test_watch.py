import os
import pty
import select
import signal
import subprocess
import termios
import time
import unittest
from pathlib import Path


BINARY = Path(os.environ.get("CARGO_TARGET_DIR", "target")) / "debug/raminfo"


class WatchTests(unittest.TestCase):
    def test_restores_terminal(self):
        for action in (b"q", b"\x1b", b"\x03", signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
            with self.subTest(action=action):
                master, slave = pty.openpty()
                self.addCleanup(os.close, master)
                self.addCleanup(os.close, slave)
                termios.tcsetwinsize(slave, (24, 90))
                original = termios.tcgetattr(slave)
                process = subprocess.Popen(
                    [BINARY, "--watch"], stdin=slave, stdout=slave, stderr=slave,
                    start_new_session=True,
                )
                try:
                    screen = self.read_until(master, b"Salir")
                    self.assertIn(b"\x1b[?1049h", screen)
                    self.assertIn(b"\x1b[?25l", screen)
                    self.assertFalse(termios.tcgetattr(slave)[3] & termios.ECHO)
                    if isinstance(action, bytes):
                        os.write(master, action)
                    else:
                        process.send_signal(action)
                    self.assertEqual(process.wait(timeout=2), 0)
                    self.assertEqual(termios.tcgetattr(slave), original)
                    self.read_until(master, b"\x1b[?1049l", b"\x1b[?25h")
                finally:
                    if process.poll() is None:
                        process.kill()
                        process.wait()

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
