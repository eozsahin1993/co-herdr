#!/usr/bin/env python3
"""Run a command as if someone typed it in a terminal of its own, and print what it shows.

    terminal.py [<text> <keys>]... -- <command>...    once the text is there, type the keys
    terminal.py --none -- <command>...                without any terminal, as in CI

A text that starts with "$ " is a command instead: the keys are typed once it succeeds. They come a moment after the text, as what
asks may still be setting the terminal up, and then they would be lost: 0.2 seconds, or $TERMINAL_PAUSE. Keys can have \\r, \\x03 and the like.
"close" in their place closes the window. Texts are waited for in order, each after the last one. It ends with the command's exit
status, or 124 after 60 seconds ($TERMINAL_SECONDS).
"""
import fcntl
import os
import pty
import select
import signal
import struct
import subprocess
import sys
import termios
import time

cut = sys.argv.index('--')
steps, command = sys.argv[1:cut], sys.argv[cut + 1:]
limit = float(os.environ.get('TERMINAL_SECONDS', 60))
if steps == ['--none']:
    sys.exit(subprocess.run(command, stdin=subprocess.DEVNULL, start_new_session=True, timeout=limit).returncode)

pid, tty = pty.fork()
if not pid:
    for one in (signal.SIGINT, signal.SIGQUIT, signal.SIGHUP):
        signal.signal(one, signal.SIG_DFL)  # a test in the background has them ignored
    os.environ['TERM'] = 'xterm-256color'  # there is none in CI
    os.execvp(command[0], command)
fcntl.ioctl(tty, termios.TIOCSWINSZ, struct.pack('HHHH', 40, 160, 0, 0))
waits = [(steps[i].encode(), steps[i + 1].encode().decode('unicode_escape').encode('latin1')) for i in range(0, len(steps), 2)]


def succeeds(command):
    time.sleep(0.2)
    return not subprocess.run(['bash', '-c', command], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode


out, seen, end = b'', 0, time.time() + limit
while True:
    if select.select([tty], [], [], 0.05)[0]:
        try:
            data = os.read(tty, 65536)
        except OSError:
            data = b''
        if not data:
            break
        out += data
    if waits and (succeeds(waits[0][0][2:]) if waits[0][0].startswith(b'$ ') else waits[0][0] in out[seen:]):
        text, keys = waits.pop(0)
        seen = len(out) if text.startswith(b'$ ') else out.index(text, seen) + len(text)
        time.sleep(float(os.environ.get('TERMINAL_PAUSE', 0.2)))
        if keys == b'close':
            os.close(tty)
            signal.alarm(int(limit))  # if it doesn't end by that
            break
        os.write(tty, keys)
    if time.time() > end:
        os.kill(pid, signal.SIGKILL)
        sys.stdout.buffer.write(out)
        print('\nterminal.py: gave up' + (f', waiting for {waits[0][0]!r}' if waits else ''))
        sys.exit(124)
sys.stdout.buffer.write(out.replace(b'\r\n', b'\n'))
sys.stdout.flush()
status = os.waitpid(pid, 0)[1]
if waits:
    print(f'\nterminal.py: never saw {waits[0][0]!r}')
    sys.exit(125)
sys.exit(os.WEXITSTATUS(status) if os.WIFEXITED(status) else 128 + os.WTERMSIG(status))
