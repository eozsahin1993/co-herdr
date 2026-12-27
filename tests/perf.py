"""Runs one of the dashboard's panes in a terminal and measures it from outside, for tests/perf.sh.

    perf.py run <result> <scratch prefix> <change> <command>...   measure that command, into a JSON file
    perf.py judge <folder of results>                             the numbers as Markdown, and exit 1 over a limit

The pane is only its command: what it's written in makes no difference here. Standard library only.
"""
import collections
import fcntl
import json
import os
import pty
import re
import select
import signal
import socket
import struct
import subprocess
import sys
import termios
import threading
import time

COLS, ROWS = 120, 60  # room for 20 topics with a line under each
# The run, in seconds from the start. The data is made so that in the quiet parts not even a
# minute count changes: all of those change in `minute`. `change` is one new status, or one reply.
# It ends before 120, when the report may ask GitHub again: asking more often shows as more calls.
PARTS = (('start', 0, 12), ('quiet', 12, 52), ('minute', 52, 72), ('change', 72, 88), ('quiet', 88, 115))
END = 115

# The limits, with 20 topics. Raise one only for a cost the pull request means to add, and say so there.
# What each is, and why, is in ROWS_OF below; what was measured is in the pull request that set it.
LIMITS = {
    'report': {'quiet redraws': 0, 'quiet bytes': 0, 'start redraws': 6, 'start bytes': 40_000,
               'minute redraws': 4, 'minute bytes': 30_000, 'change redraws': 2, 'change bytes': 2_000,
               'round': 43, 'rounds': 23, 'gh': 2, 'requests': 700},
    'usage': {'quiet redraws': 0, 'quiet bytes': 0, 'start redraws': 6, 'start bytes': 40_000,
              'minute redraws': 4, 'minute bytes': 8_000, 'change redraws': 2, 'change bytes': 4_000,
              'round': 0, 'rounds': 1, 'gh': 0, 'requests': 0},
}
ROWS_OF = (
    ('quiet redraws', 'Redraws while nothing changes'),
    ('quiet bytes', 'Bytes written while nothing changes'),
    ('start redraws', 'Redraws in the first 12 s'),
    ('start bytes', 'Bytes written in the first 12 s'),
    ('minute redraws', 'Redraws when the minutes change'),
    ('minute bytes', 'Bytes written when the minutes change'),
    ('change redraws', 'Redraws for one change'),
    ('change bytes', 'Bytes written for one change'),
    ('round', 'Commands in one round, at most'),
    ('rounds', f'Rounds of commands in {END} s'),
    ('gh', f'Calls of gh in {END} s'),
    ('requests', f"Requests to herdr's socket in {END} s"),
)


def part(at):
    return next((name for name, start, end in PARTS if start <= at < end), None)


def answer(server, times, begun):
    """herdr's socket: it says yes to everything, and counts."""
    def serve(client):
        with client, client.makefile('rb') as lines:
            for _ in lines:
                times.append(time.monotonic() - begun)
                client.sendall(b'{"id":"stage","result":{}}\n')
    while True:
        try:
            client, _ = server.accept()
        except OSError:
            return
        threading.Thread(target=serve, args=(client,), daemon=True).start()


def own_cost(pid):
    """CPU seconds of the pane without its commands, and the most memory it had, in bytes. Linux only."""
    try:
        with open(f'/proc/{pid}/stat') as f:
            fields = f.read().rsplit(')', 1)[1].split()
        with open(f'/proc/{pid}/status') as f:
            peak = next(int(line.split()[1]) * 1024 for line in f if line.startswith('VmHWM'))
        return (int(fields[11]) + int(fields[12])) / os.sysconf('SC_CLK_TCK'), peak
    except (OSError, StopIteration):
        return None, None


def run(result, scratch, change, command):
    os.mkfifo(scratch + '.calls')
    calls_pipe = os.open(scratch + '.calls', os.O_RDWR | os.O_NONBLOCK)  # both ways: it never ends
    server = socket.socket(socket.AF_UNIX)
    server.bind(scratch + '.sock')
    server.listen(16)
    begun, requests = time.monotonic(), []
    threading.Thread(target=answer, args=(server, requests, begun), daemon=True).start()
    pid, tty = pty.fork()
    if not pid:
        fcntl.ioctl(1, termios.TIOCSWINSZ, struct.pack('HHHH', ROWS, COLS, 0, 0))
        os.environ.update(PERF_CALLS=scratch + '.calls', HERDR_SOCKET_PATH=scratch + '.sock',
                          TERM='xterm-256color', COLORTERM='truecolor')
        os.execv(command[0], command)
    writes, calls, rest, changed, ended = [], [], b'', False, False
    while True:
        now = time.monotonic() - begun
        if now >= END:
            break
        if not changed and part(now) == 'change':
            subprocess.run(['bash', '-c', change], check=True)
            changed = True
        for ready in select.select([tty, calls_pipe], [], [], 0.2)[0]:
            now = time.monotonic() - begun
            try:
                data = os.read(ready, 65536)
            except OSError:  # Linux says so when the program in the terminal has ended
                data = b''
            if ready == tty:
                if not data:
                    ended = True
                    break
                writes.append((now, data))
            else:
                *whole, rest = (rest + data).split(b'\0')
                calls += [(now, call.decode('utf-8', 'replace')) for call in whole]
        if ended:
            break
    cpu, memory = own_cost(pid)
    if not ended:
        os.kill(pid, signal.SIGTERM)
        while True:  # what it still writes, or it could wait for room forever
            try:
                if not os.read(tty, 65536):
                    break
            except OSError:
                break
    usage = os.wait4(pid, 0)[2]
    text = re.sub(rb'\033\[[0-9;?]*[A-Za-z]', b'', b''.join(data for _, data in writes)).decode('utf-8', 'replace')
    if ended:
        sys.exit(f'FAIL  perf: {" ".join(command[1:])} ended by itself: {text[-500:]}')
    # A pane that shows nothing costs nothing.
    missing = [name for name in (f'topic-{i:02d}' for i in range(1, 21)) if name not in text]
    if missing:
        sys.exit(f'FAIL  perf: {" ".join(command[1:])} never showed {", ".join(missing)}')

    # Everything written at once is one redraw, however many writes it took.
    redraws, last = [], None
    for at, data in writes:
        if last is None or at - last > 0.05:
            redraws.append([at, b''])
        redraws[-1][1] += data
        last = at
    found = collections.Counter()
    first = None
    for at, data in redraws:
        name = part(at)
        if not name:  # in the last instant
            continue
        found[name + ' redraws'] += 1
        found[name + ' bytes'] += len(data)
        if name == 'quiet' and first is None:
            first = f'{at:.0f} s in: ' + re.sub(rb'\033\[[0-9;?]*[A-Za-z]', b' ', data).decode('utf-8', 'replace')
    if not found['change redraws']:
        sys.exit(f'FAIL  perf: {" ".join(command[1:])} never showed the change')
    # Commands with less than a second between them are one round.
    rounds = []
    for at, call in calls:
        if not rounds or at - rounds[-1][-1][0] > 1:
            rounds.append([])
        rounds[-1].append((at, call))
    later = [r for r in rounds if r[0][0] >= PARTS[0][2]]
    biggest = max(later, key=len, default=[])
    found.update({'round': len(biggest), 'rounds': len(rounds), 'gh': sum(c.startswith('gh ') for _, c in calls),
                  'requests': len(requests)})
    kinds = collections.Counter(' '.join(re.sub(r' -C \S+', '', call).split()[:2]) for _, call in biggest)
    scale = 1 if sys.platform == 'darwin' else 1024
    with open(result, 'w', encoding='utf-8') as f:
        json.dump({'found': {key: found[key] for key, _ in ROWS_OF}, 'first': first and ' '.join(first.split())[:200],
                   'kinds': kinds.most_common(), 'cpu': cpu, 'cpu all': usage.ru_utime + usage.ru_stime,
                   'memory': memory or usage.ru_maxrss * scale}, f)


def judge(folder):
    def load(name):
        try:
            with open(os.path.join(folder, name), encoding='utf-8') as f:
                return json.load(f)
        except OSError:
            return None
    out, over = [], []
    for pane, limits in LIMITS.items():
        this, other = load(f'judged.{pane}'), load(f'main.{pane}')
        out += [f'### `coh {pane}`, 20 topics', '', '| | this | main | limit | |', '|---|--:|--:|--:|---|']
        for key, name in ROWS_OF:
            value, limit = this['found'][key], limits[key]
            fine = value <= limit
            out.append(f'| {name} | {value:,} | {format(other["found"][key], ",") if other else "–"} | {limit:,} | {"ok" if fine else "**over**"} |')
            if not fine:
                more = ''
                if key == 'quiet redraws':
                    more = f'. The first, {this["first"]}'
                elif key == 'round':
                    more = ': ' + ', '.join(f'{n}x {kind}' for kind, n in this['kinds'])
                over.append(f'coh {pane}: {name[0].lower() + name[1:]}: {value:,}, the limit is {limit:,}{more}')
        for key, name, form in (('cpu', 'CPU time of the pane itself', lambda v: f'{v:.2f} s'),
                                ('cpu all', 'CPU time with its commands', lambda v: f'{v:.2f} s'),
                                ('memory', 'Memory, at most', lambda v: f'{v / 1e6:.0f} MB')):
            cells = [form(r[key]) if r and r[key] is not None else '–' for r in (this, other)]
            out.append(f'| {name} | {cells[0]} | {cells[1]} | | only shown |')
        out.append('')
    out += ["CPU time and memory have no limit: they change from run to run. What herdr itself spends on drawing isn't in any of this.", '']
    print('\n'.join(out))
    for line in over:
        print('FAIL  perf: ' + line)
    if not over:
        print('perf: all within the limits')
    if os.environ.get('GITHUB_STEP_SUMMARY'):
        with open(os.environ['GITHUB_STEP_SUMMARY'], 'a', encoding='utf-8') as f:
            f.write('\n'.join(['## What the panes cost', ''] + [f'- ❌ {line}' for line in over] + [''] + out) + '\n')
    sys.exit(1 if over else 0)


if __name__ == '__main__':
    if sys.argv[1] == 'run':
        run(sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5:])
    else:
        judge(sys.argv[2])
