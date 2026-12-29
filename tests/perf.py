"""Runs one of the dashboard's panes in a terminal and measures it from outside, for tests/perf.sh.

    perf.py run <kind of run> <result> <scratch prefix> <change> <show> <command>...   measure that command, into a
                                                                  JSON file. <change> and <show> are run on the way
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
# The runs, in seconds from the start. The data is made so that in the quiet parts not even a minute
# count changes: those all change at about 60. Once in each run something else changes, too: a
# topic's status, or the tokens of one. They end before 120, when the report may ask GitHub again:
# asking more often shows as more calls.
END = 115
PARTS = {
    # The report is always up to date, so with its tab hidden it gets the same run, and the same limits.
    'report': (('start', 0, 12), ('quiet', 12, 52), ('minute', 52, 72), ('change', 72, 88), ('quiet', 88, END)),
    # Usage may look only once a minute: its change comes right before that.
    'usage': (('start', 0, 12), ('quiet', 12, 50), ('update', 50, 76), ('quiet', 76, END)),
    # Its tab is hidden until 90, and until then it stands still, whatever changes.
    'usage hidden': (('start', 0, 12), ('hidden', 12, 90), ('back', 90, END)),
    # With animations. Shown, a pane is drawn at every step, whether something changes or not. Hidden,
    # it stands still as without them, until it's shown at 90.
    'report on': (('start', 0, 12), ('moving', 12, END)),
    'report hidden on': (('start', 0, 12), ('quiet', 12, 52), ('minute', 52, 72), ('change', 72, 88), ('quiet', 88, 90),
                         ('back', 90, END)),
    'usage on': (('start', 0, 12), ('moving', 12, END)),
    'usage hidden on': (('start', 0, 12), ('hidden', 12, 90), ('back', 90, END)),
}
CHANGE = {'report': 72, 'usage': 50}  # by the first word of the run
SHOW = 90

# The limits, with 20 topics. Raise one only for a cost the pull request means to add, and say so there.
# What each is, is in ROWS_OF below; what was measured is in the pull request that set it.
REPORT = {'quiet redraws': 0, 'quiet bytes': 0, 'start redraws': 6, 'start bytes': 40_000,
          'minute redraws': 4, 'minute bytes': 30_000, 'change redraws': 2, 'change bytes': 2_000,
          'first round': 35, 'round': 25, 'rounds': 25, 'gh': 2, 'requests': 700}
LIMITS = {
    'report': REPORT,
    'report hidden': REPORT,
    'usage': {'quiet redraws': 0, 'quiet bytes': 0, 'start redraws': 6, 'start bytes': 40_000,
              'update redraws': 5, 'update bytes': 10_000,
              'commands': 5, 'gh': 0, 'requests': 12},
    'usage hidden': {'start redraws': 6, 'start bytes': 40_000, 'hidden redraws': 0, 'hidden bytes': 0,
                     'back redraws': 3, 'back bytes': 10_000,
                     'commands': 5, 'gh': 0, 'requests': 12},
}
# With animations: at most eight redraws a second while it's shown, so 96, 824 and 200, and a few for
# news. The bytes are about a third over what was measured. All else is as without them.
LIMITS.update({
    'report on': {'start redraws': 100, 'start bytes': 600_000, 'moving redraws': 840, 'moving bytes': 5_000_000,
                  **{key: REPORT[key] for key in ('first round', 'round', 'rounds', 'gh', 'requests')}},
    'report hidden on': {**REPORT, 'back redraws': 210, 'back bytes': 1_200_000},
    'usage on': {'start redraws': 100, 'start bytes': 700_000, 'moving redraws': 840, 'moving bytes': 1_000_000,
                 'commands': 5, 'gh': 0, 'requests': 12},
    'usage hidden on': {**LIMITS['usage hidden'], 'back redraws': 210, 'back bytes': 260_000},
})
ROWS_OF = (
    ('quiet redraws', 'Redraws while nothing changes'),
    ('quiet bytes', 'Bytes written while nothing changes'),
    ('start redraws', 'Redraws in the first 12 s'),
    ('start bytes', 'Bytes written in the first 12 s'),
    ('minute redraws', 'Redraws when the minutes change'),
    ('minute bytes', 'Bytes written when the minutes change'),
    ('change redraws', 'Redraws for one change'),
    ('change bytes', 'Bytes written for one change'),
    ('update redraws', 'Redraws for new minutes and one change'),
    ('update bytes', 'Bytes written for new minutes and one change'),
    ('first round', 'Commands in the first round'),
    ('round', 'Commands in one round after that, at most'),
    ('rounds', f'Rounds of commands in {END} s'),
    ('commands', f'Commands in {END} s'),
    ('gh', f'Calls of gh in {END} s'),
    ('moving redraws', f'Redraws in the {END - 12} s after that'),
    ('moving bytes', f'Bytes written in the {END - 12} s after that'),
    ('hidden redraws', 'Redraws in 78 s hidden'),
    ('hidden bytes', 'Bytes written in 78 s hidden'),
    ('back redraws', 'Redraws in the 25 s after it is shown'),
    ('back bytes', 'Bytes written in the 25 s after it is shown'),
    ('requests', f"Requests to herdr's socket in {END} s"),
)


def part(mode, at):
    return next((name for name, start, end in PARTS[mode] if start <= at < end), None)


class Herdr:
    """herdr's socket. It answers from the files of the fake herdr, in the shapes of herdr 0.9.5, counts what
    it is asked, and says so when another workspace is in front."""

    def __init__(self, path, begun):
        self.begun, self.times, self.unknown = begun, [], set()
        self.shell = None  # of every pane: a process that is there as long as this runs
        self.server = socket.socket(socket.AF_UNIX)
        self.server.bind(path)
        self.server.listen(64)
        threading.Thread(target=self.accept, daemon=True).start()

    def accept(self):
        while True:
            threading.Thread(target=self.serve, args=(self.server.accept()[0],), daemon=True).start()

    @staticmethod
    def rows(kind):
        with open(os.path.join(os.environ['FAKE'], kind + 's'), encoding='utf-8') as f:
            return [json.loads(line) for line in f]

    def in_front(self):
        return next(row['workspace_id'] for row in self.rows('workspace') if row['focused'])

    def result(self, method, params):
        kind, _, what = method.partition('.')
        if what == 'report_metadata' or method == 'agent.view.set':
            return {}
        if method == 'events.subscribe':
            return {'type': 'subscription_started'}
        if method == 'pane.process_info':
            return {'type': 'pane_process_info', 'process_info': {'pane_id': params['pane_id'], 'shell_pid': self.shell}}
        if method in ('pane.get', 'pane.current'):  # only the panes that run here ask
            return {'pane': {'pane_id': params.get('pane_id'), 'workspace_id': 'wMain', 'tab_id': 'wMain:t1'}}
        if kind in ('workspace', 'tab', 'agent') and what == 'list':
            return {kind + 's': self.rows(kind)}
        if kind in ('workspace', 'tab') and what == 'get':
            return {kind: next(row for row in self.rows(kind) if row[kind + '_id'] == params[kind + '_id'])}
        self.unknown.add(method)
        return None

    def serve(self, client):
        try:
            with client, client.makefile('rb') as lines:
                for line in lines:
                    self.times.append(time.monotonic() - self.begun)
                    ask = json.loads(line)
                    front, result = self.in_front(), self.result(ask['method'], ask.get('params') or {})
                    self.send(client, {'id': ask.get('id'), **({'error': {'code': 'invalid_request'}} if result is None else {'result': result})})
                    while ask['method'] == 'events.subscribe':
                        time.sleep(0.1)
                        if self.in_front() != front:
                            front = self.in_front()
                            self.send(client, {'event': 'workspace_focused', 'data': {'type': 'workspace_focused', 'workspace_id': front}})
        except OSError:  # it hung up
            pass

    @staticmethod
    def send(client, message):
        client.sendall(json.dumps(message).encode() + b'\n')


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


def run(mode, result, scratch, change, show, command):
    os.mkfifo(scratch + '.calls')
    calls_pipe = os.open(scratch + '.calls', os.O_RDWR | os.O_NONBLOCK)  # both ways: it never ends
    # From when the data was made, or a slow start would move the minutes into a quiet part.
    begun = time.monotonic() - (time.time() - int(os.environ['PERF_BEGUN']))
    herdr = Herdr(scratch + '.sock', begun)
    pid, tty = pty.fork()
    if not pid:
        fcntl.ioctl(1, termios.TIOCSWINSZ, struct.pack('HHHH', ROWS, COLS, 0, 0))
        os.environ.update(PERF_CALLS=scratch + '.calls', HERDR_SOCKET_PATH=scratch + '.sock',
                          TERM='xterm-256color', COLORTERM='truecolor')
        os.execv(command[0], command)
    herdr.shell = pid
    writes, calls, rest, ended = [], [], b'', False
    to_do = [(CHANGE[mode.split()[0]], change)] + ([(SHOW, show)] if mode.startswith('usage hidden') else [])
    while True:
        now = time.monotonic() - begun
        if now >= END:
            break
        if to_do and now >= to_do[0][0]:
            subprocess.run(['bash', '-c', to_do.pop(0)[1]], check=True)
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
    give_up, stuck = time.monotonic() + 5, False
    while True:
        # What it still writes is read, or it could wait for room forever.
        if select.select([tty], [], [], 0.1)[0]:
            try:
                os.read(tty, 65536)
            except OSError:
                time.sleep(0.1)
        gone, _, usage = os.wait4(pid, os.WNOHANG)
        if gone:
            break
        if not stuck and time.monotonic() > give_up:
            os.kill(pid, signal.SIGKILL)
            stuck = True
    text = re.sub(rb'\033\[[0-9;?]*[A-Za-z]', b'', b''.join(data for _, data in writes)).decode('utf-8', 'replace')
    if ended:
        sys.exit(f'FAIL  perf: {" ".join(command[1:])} ended by itself: {text[-500:]}')
    if stuck:
        sys.exit(f'FAIL  perf: {" ".join(command[1:])} did not end within 5 s of SIGTERM')
    # A pane that shows nothing costs nothing.
    missing = [name for name in (f'topic-{i:02d}' for i in range(1, 21)) if name not in text]
    if missing:
        sys.exit(f'FAIL  perf: {" ".join(command[1:])} never showed {", ".join(missing)}')

    if herdr.unknown:
        sys.exit(f"FAIL  perf: the fake herdr's socket got a request it doesn't know: {', '.join(sorted(herdr.unknown))}")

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
        name = part(mode, at)
        if not name:  # in the last instant
            continue
        found[name + ' redraws'] += 1
        found[name + ' bytes'] += len(data)
        if name in ('quiet', 'hidden') and first is None:
            first = f'{at:.0f} s in: ' + re.sub(rb'\033\[[0-9;?]*[A-Za-z]', b' ', data).decode('utf-8', 'replace')
    if not any(at >= CHANGE[mode.split()[0]] for at, _ in redraws):
        sys.exit(f'FAIL  perf: {" ".join(command[1:])} never showed the change')
    if mode.endswith(' on') and found['moving redraws'] + found['back redraws'] < 100:
        sys.exit(f'FAIL  perf: {" ".join(command[1:])} never moved, though its animations are on')
    # Commands with less than a second between them are one round.
    rounds = []
    for at, call in calls:
        if not rounds or at - rounds[-1][-1][0] > 1:
            rounds.append([])
        rounds[-1].append((at, call))
    later = [r for r in rounds if r[0][0] >= PARTS[mode][0][2]]
    biggest = max(later, key=len, default=[])
    found.update({'commands': len(calls), 'first round': len(rounds[0]) if rounds else 0, 'round': len(biggest), 'rounds': len(rounds), 'gh': sum(c.startswith('gh ') for _, c in calls),
                  'requests': len(herdr.times)})
    def kinds(some):
        return collections.Counter(' '.join(re.sub(r' -C \S+', '', call).split()[:2]) for _, call in some).most_common()
    scale = 1 if sys.platform == 'darwin' else 1024
    with open(result, 'w', encoding='utf-8') as f:
        json.dump({'found': {key: found[key] for key, _ in ROWS_OF}, 'first': first and ' '.join(first.split())[:200],
                   'kinds': {'round': kinds(biggest), 'commands': kinds(calls)}, 'cpu': cpu, 'cpu all': usage.ru_utime + usage.ru_stime,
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
        out += [f'### `heel {pane.split()[0]}`, 20 topics' + (', its tab hidden until 90 s' if 'hidden' in pane else '') + (', with animations' if pane.endswith(' on') else ''), '', '| | this | main | limit | |', '|---|--:|--:|--:|---|']
        for key, name in ROWS_OF:
            if key not in limits:
                continue
            value, limit = this['found'][key], limits[key]
            fine = value <= limit
            out.append(f'| {name} | {value:,} | {format(other["found"][key], ",") if other else "–"} | {limit:,} | {"ok" if fine else "**over**"} |')
            if not fine:
                more = ''
                if key in ('quiet redraws', 'hidden redraws'):
                    more = f'. The first, {this["first"]}'
                elif key in this['kinds']:
                    more = ': ' + ', '.join(f'{n}x {kind}' for kind, n in this['kinds'][key])
                over.append(f'heel {pane}: {name[0].lower() + name[1:]}: {value:,}, the limit is {limit:,}{more}')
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
        run(*sys.argv[2:7], sys.argv[7:])
    else:
        judge(sys.argv[2])
