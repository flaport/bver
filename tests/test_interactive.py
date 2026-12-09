"""Terminal regression checks; run after cargo build with python3 -m unittest discover -s tests."""

import errno
import fcntl
import os
from pathlib import Path
import pty
import re
import select
import signal
import struct
import subprocess
import tempfile
import termios
import time
import unittest

BINARY = str(Path(__file__).resolve().parents[1] / 'target/debug/bver')


class InteractiveTests(unittest.TestCase):
    def run_flow(self, first, second=None):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            def git(*args):
                return subprocess.check_output(['git', *args], cwd=root, stderr=subprocess.DEVNULL)
            git('init', '-q')
            git('config', 'user.name', 'Test')
            git('config', 'user.email', 'test@example.com')
            git('config', 'commit.gpgsign', 'false')
            (root/'version.txt').write_text('1.2.3\n')
            (root/'Cargo.lock').write_text('original lock\n')
            (root/'bver.toml').write_text('''current-version = "1.2.3"
[[file]]
src = "version.txt"
[[hook]]
command = ["sh", "-c", "cp version.txt Cargo.lock"]
files = ["Cargo.lock"]
[git]
actions = ["commit", "tag"]
run-pre-commit = "disabled"
tag-template = "v{new-version}"
''')
            git('add', '.')
            git('commit', '-qm', 'initial')
            head = git('rev-parse', 'HEAD')
            pid, fd = pty.fork()
            if pid == 0:
                os.chdir(root)
                os.environ['TERM'] = 'xterm-256color'
                os.execv(BINARY, [BINARY, 'bump', 'patch'])
            fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack('HHHH', 30, 120, 0, 0))
            output = b''
            phase = 0
            exited = False
            deadline = time.monotonic() + 15
            try:
                while time.monotonic() < deadline:
                    ready, _, _ = select.select([fd], [], [], 0.1)
                    if ready:
                        try:
                            data = os.read(fd, 65536)
                        except OSError as error:
                            if error.errno == errno.EIO:
                                break
                            raise
                        if not data:
                            break
                        output += data
                        if b'\x1b[6n' in data:
                            os.write(fd, b'\x1b[1;1R')
                        visible = b' '.join(re.sub(rb'\x1b\[[0-?]*[ -/]*[@-~]', b' ', output).split())
                        if phase == 0 and b'enter: apply' in visible:
                            os.write(fd, first)
                            phase = 1
                        elif phase == 1 and second is not None and b'Review version and hook changes' in visible:
                            # The generated output is visible before the final confirmation.
                            self.assertIn(b'Cargo.lock', output)
                            os.write(fd, second)
                            phase = 2
                    done, status = os.waitpid(pid, os.WNOHANG)
                    if done:
                        exited = True
                        self.assertEqual(os.waitstatus_to_exitcode(status), 0, output.decode(errors='replace'))
                        break
                if not exited:
                    done, status = os.waitpid(pid, os.WNOHANG)
                    if done:
                        exited = True
                        self.assertEqual(os.waitstatus_to_exitcode(status), 0, output.decode(errors='replace'))
                    else:
                        self.fail('TUI did not exit: ' + output.decode(errors='replace'))
                confirmed = second == b'\r'
                self.assertEqual((root/'version.txt').read_text(), '1.2.4\n' if confirmed else '1.2.3\n')
                self.assertEqual((root/'Cargo.lock').read_text(), '1.2.4\n' if confirmed else 'original lock\n')
                if confirmed:
                    self.assertEqual(git('show', 'v1.2.4:Cargo.lock'), b'1.2.4\n')
                else:
                    self.assertEqual(git('rev-parse', 'HEAD'), head)
                    self.assertEqual(git('tag'), b'')
            finally:
                if not exited:
                    os.kill(pid, signal.SIGKILL)
                    os.waitpid(pid, 0)
                os.close(fd)

    def test_cancel_before_edits(self):
        self.run_flow(b'q')

    def test_cancel_after_hooks_restores_files(self):
        self.run_flow(b'\r', b'q')

    def test_confirmation_commits_the_reviewed_lock(self):
        self.run_flow(b'\r', b'\r')
