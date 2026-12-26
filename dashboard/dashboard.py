"""The live panes beside a coordinator, drawn from local data only: no Claude, no tokens.

    dashboard.py report [--no-repo] [--once|--chat]   this repo's topics, from herdr and gh
    dashboard.py usage [--no-repo] [--once|--chat]    the plan limits, and tokens today per topic

Run it through pane.sh, from inside the project's folder. --no-repo is for a
coordinator without a code repository. --once prints one frame and ends.
--chat prints the same as a short Markdown list, to post in a chat and read on a phone.
Standard library only.
"""
import datetime
import fcntl
import hashlib
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unicodedata

HOME = os.path.expanduser('~')
# As in bin/installed.sh: the old folder counts until install.sh has moved it.
DATA = os.path.join(HOME, '.claude/co-herdr')
if not os.path.exists(DATA) and os.path.isdir(os.path.join(HOME, '.claude/herdr-coord')):
    DATA = os.path.join(HOME, '.claude/herdr-coord')
STATE = os.path.join(DATA, 'state')
LOGS = os.path.join(HOME, '.claude/projects')

WHITE = (255, 255, 255)
DIM, OFF, TRACK, INK = (110, 115, 140), (60, 64, 84), (50, 53, 70), (20, 22, 30)
GREEN, BLUE, PINK = (90, 220, 130), (80, 140, 250), (245, 110, 190)
YELLOW, ORANGE, RED = (255, 200, 80), (255, 190, 90), (255, 85, 85)
SPIN = '⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏'
SIDE = ' ▏▎▍▌▋▊▉█'


# --- Drawing: a line is a list of (text, color, bold, background) pieces ---

def s(text, fg=None, bold=False, bg=None):
    return (text, fg, bold, bg)


def pill(color, text):
    return s(f' {text} ', INK, True, color)


def mix(a, b, k):
    return tuple(int(x + (y - x) * k) for x, y in zip(a, b))


def clean(text):
    """Titles and names come from outside: no escape sequences from them."""
    return ''.join(c for c in str(text) if c.isprintable())


def fit(text, room):
    """The part of text that fits in that many columns, and its width."""
    if text.isascii():
        text = text[:room]
        return text, len(text)
    used = 0
    for i, c in enumerate(text):
        wide = 0 if unicodedata.combining(c) else 2 if unicodedata.east_asian_width(c) in 'WF' else 1
        if used + wide > room:
            return text[:i], used
        used += wide
    return text, used


def paint(line, cols, plain=False):
    """One line as text, cut to the pane's width. Neighbours in one style share their codes."""
    runs, room = [], cols
    for text, *style in line:
        text, used = fit(text, room)
        if not text:
            continue
        room -= used
        if runs and runs[-1][1] == style:
            runs[-1][0] += text
        else:
            runs.append([text, style])
    if plain:
        return ''.join(text for text, _ in runs).rstrip()
    out = ''
    for text, (fg, bold, bg) in runs:
        codes = ['1'] if bold else []
        codes += ['38;2;%d;%d;%d' % fg] if fg else []
        codes += ['48;2;%d;%d;%d' % bg] if bg else []
        out += f'\033[{";".join(codes)}m{text}\033[0m' if codes else text
    return out


def stop(*_):
    sys.exit(0)


def live(frame):
    """Draw frame(cols, rows, tick) eight times a second until the pane closes or Ctrl-C."""
    for sig in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, stop)
    tick, size, before = 0, None, []
    try:
        sys.stdout.write('\033[?1049h\033[?25l')
        while True:
            now = tuple(os.get_terminal_size(sys.stdout.fileno()))
            if now != size:
                size, before = now, []
                sys.stdout.write('\033[2J')
            lines = [paint(line, size[0]) for line in frame(size[0], size[1], tick)[:size[1]]]
            # Only what changed since the last frame goes to the terminal.
            for i in range(max(len(lines), len(before))):
                line = lines[i] if i < len(lines) else ''
                if i >= len(before) or line != before[i]:
                    sys.stdout.write(f'\033[{i + 1};1H\033[0m\033[K{line}')
            sys.stdout.flush()
            before = lines
            tick += 1
            time.sleep(0.125)
    except (KeyboardInterrupt, OSError):
        pass
    finally:
        try:
            sys.stdout.write('\033[0m\033[?25h\033[?1049l')
            sys.stdout.flush()
        except (OSError, ValueError):
            pass


def every(seconds, work):
    """Call work again and again, on a thread of its own, so a slow answer never stops the drawing."""
    def loop():
        while True:
            try:
                work()
            except Exception:  # odd data must not end the thread: the next look may be fine
                pass
            time.sleep(seconds)
    threading.Thread(target=loop, daemon=True).start()


def run(*command):
    try:
        done = subprocess.run(command, capture_output=True, timeout=30, stdin=subprocess.DEVNULL)
    except (OSError, subprocess.TimeoutExpired):
        return None
    return done.stdout.decode('utf-8', 'replace') if done.returncode == 0 else None


def run_json(*command):
    try:
        return json.loads(run(*command) or '')
    except ValueError:
        return None


def load(path):
    try:
        with open(path, encoding='utf-8') as f:
            data = json.load(f)
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


def save(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    handle, temp = tempfile.mkstemp(dir=os.path.dirname(path))
    with os.fdopen(handle, 'w', encoding='utf-8') as f:
        json.dump(data, f)
    os.replace(temp, path)


def number(value):
    return value if isinstance(value, (int, float)) and not isinstance(value, bool) else None


def span(seconds):
    m = max(0, int(seconds / 60))
    if m >= 1440:
        return f'{m // 1440}d {m % 1440 // 60}h'
    return f'{m // 60}h {m % 60:02d}m' if m >= 60 else f'{m}m'


# --- The report ---

LOOK = {'working': (BLUE, 'WORKING'), 'blocked': (RED, 'NEEDS YOU'), 'done': (GREEN, 'DONE'),
        'idle': (YELLOW, 'IDLE'), None: (DIM, 'NO AGENT')}
MARK = {'blocked': '!', 'done': '✓'}
PASSED = ('SUCCESS', 'NEUTRAL', 'SKIPPED')
FAILED = ('FAILURE', 'ERROR', 'CANCELLED', 'TIMED_OUT', 'ACTION_REQUIRED', 'STARTUP_FAILURE', 'STALE')
# A stage of a topic is finished, under way, not reached, failed, or can't be read.
STAGES = ('work', 'PR', 'CI', 'review', 'merged')
FINISHED, NOW, LATER, BAD, UNKNOWN = 2, 1, 0, -1, None
CI = {FINISHED: 'CI passed', NOW: 'CI running', LATER: 'no CI yet', BAD: 'CI failed', UNKNOWN: "CI can't be read"}
REVIEW = {FINISHED: ', approved', BAD: ', changes requested'}
SETTINGS = os.path.join(os.path.dirname(os.path.realpath(__file__)), '../skills/coh-settings/settings.sh')
AFTER = 'After merge:'  # how an item on "Next up" starts that the user has to do after a merge
DOT = {FINISHED: '●', NOW: '◉', LATER: '○', BAD: '✗', UNKNOWN: '?'}


class Report:
    def __init__(self, project, common):
        self.project, self.common = project, common
        self.topics, self.pulls, self.merged = [], [], []
        self.user_merges = False
        self.herdr_ok = self.github_ok = None  # None until the first answer
        self.github_read = False  # whether GitHub was ever read
        self.seen_file = os.path.join(STATE, f'{project}.report.json')
        self.seen, self.keep = load(self.seen_file), False

    def start(self):
        self.keep = True
        every(5, self.ask_herdr)
        if self.common:
            every(120, self.ask_github)
            Sidebar(self).start()

    def once(self):
        self.ask_herdr()
        if self.common:
            self.ask_github()

    def ask_github(self):
        fields = 'number,headRefName,isCrossRepository,reviewDecision'
        ask = ('gh', 'pr', 'list', '--state', 'open', '--limit', '100', '--json')
        pulls = run_json(*ask, fields + ',statusCheckRollup')
        if pulls is None:  # some tokens can't read checks: then show the rest
            pulls = run_json(*ask, fields)
        # gh lists by creation. The last updated ones hold those merged last, whenever they were opened.
        merged = run_json('gh', 'pr', 'list', '--state', 'merged', '--search', 'sort:updated-desc', '--limit', '50',
                          '--json', 'number,title,headRefName,isCrossRepository,mergedAt')
        self.github_ok = pulls is not None and merged is not None
        self.github_read = self.github_read or self.github_ok
        if pulls is not None:
            self.pulls = pulls
        if merged is not None:
            self.merged = sorted(merged, key=lambda p: p.get('mergedAt') or '', reverse=True)

    def ask_herdr(self):
        spaces, tabs, agents = (run_json('herdr', kind, 'list') for kind in ('workspace', 'tab', 'agent'))
        if not (spaces and tabs and agents):
            self.herdr_ok = False
            return
        agents = agents['result']['agents']
        if self.common:
            merge = run(SETTINGS, '--project', self.project, 'get', 'Merge')
            self.user_merges = merge is not None and merge.strip() in ('you', '')  # you is the default
            order = {tab['tab_id']: tab['number'] for tab in tabs['result']['tabs']}
            topics = [self.topic(space, agents, order) for space in spaces['result']['workspaces'] if self.ours(space)]
        else:
            # No worktrees here: another agent sits beside the coordinator, in its workspace.
            here = os.environ.get('HERDR_WORKSPACE_ID')
            topics = [self.card(clean(a.get('name') or 'unnamed'), a) for a in agents
                      if a.get('workspace_id') == here and not (a.get('name') or '').endswith('-coord')]
        # herdr reports no times, so keep when each status was first seen, also over a restart.
        seen = {t['key']: t['since'] for t in topics}
        if seen != self.seen:
            self.seen = seen
            if self.keep:  # not with --once, which only looks
                try:
                    save(self.seen_file, seen)
                except OSError:
                    pass
        self.topics = topics
        self.herdr_ok = True

    def ours(self, space):
        """The filter of the coh-watch skill's quiet.sh: this repo's worktrees, but not the coordinators' or general's."""
        tree, label = space.get('worktree') or {}, space.get('label') or ''
        return (tree.get('is_linked_worktree') is True and tree.get('repo_key') == self.common
                and not label.endswith('-coord') and label not in ('coordinator', 'general'))

    def topic(self, space, agents, order):
        """A workspace's topic: its lead is the agent in the first tab, and any other agent is its worker."""
        inside = [a for a in agents if a['workspace_id'] == space['workspace_id']]
        first = min((tab for tab in order if tab.startswith(space['workspace_id'] + ':')), key=order.get, default=None)
        lead = next((a for a in inside if a.get('tab_id') == first), None)
        path = space['worktree']['checkout_path']
        branch = (run('git', '-C', path, 'branch', '--show-current') or '').strip()
        yours = self.user_merges or bool(branch) and (
            run('git', '-C', path, 'config', '--get', f'branch.{branch}.coordReview') or '').strip() == 'you'
        return self.card(clean(space.get('label') or os.path.basename(path)), lead,
                         space['workspace_id'], len(inside) - (1 if lead else 0), branch, yours)

    def card(self, name, agent, place=None, workers=0, branch='', yours=False):
        agent = agent or {}
        status = agent.get('agent_status')
        key = f'{place or agent.get("pane_id")} {name} {status} {agent.get("state_change_seq")}'
        since = number(self.seen.get(key)) or time.time()
        return {'key': key, 'place': place, 'name': name, 'status': status, 'since': since, 'workers': workers,
                'branch': branch, 'yours': yours}

    def stages(self, topic):
        """How far a topic is, without how it looks: its pull request's number, if any, the
        state of each of STAGES, and whether it waits on the user's own review."""
        def mine(pulls):
            return next((p for p in pulls if topic['branch'] and p.get('headRefName') == topic['branch']
                         and not p.get('isCrossRepository')), None)
        pull = mine(self.pulls)
        if not pull:
            pull = mine(self.merged)
            if pull:
                return pull['number'], [FINISHED] * 5, False
            return None, [NOW, LATER, LATER, LATER, LATER], False
        checks = LATER
        if 'statusCheckRollup' not in pull:
            checks = UNKNOWN
        elif pull['statusCheckRollup']:
            ends = [(c.get('conclusion') or c.get('state') or '').upper() for c in pull['statusCheckRollup']]
            checks = BAD if any(e in FAILED for e in ends) else FINISHED if all(e in PASSED for e in ends) else NOW
        review = {'APPROVED': FINISHED, 'CHANGES_REQUESTED': BAD}.get(
            pull.get('reviewDecision'), NOW if checks == FINISHED else LATER)
        yours = (topic['yours'] and checks != BAD and review in (NOW, LATER)
                 and topic['status'] not in ('working', 'blocked'))
        return pull['number'], [FINISHED, FINISHED, checks, review, LATER], yours

    def order(self, topic):
        """What waits on the user first: a blocked topic, then one for their review. Then the working ones."""
        yours = self.common and self.stages(topic)[2]
        return 0 if topic['status'] == 'blocked' else 1 if yours else 2 if topic['status'] == 'working' else 3

    def content(self):
        """The topics in their order, and the last merged pull requests."""
        return sorted(self.topics, key=lambda t: (self.order(t), t['name'])), self.merged[:10]

    def problems(self):
        return ((" · herdr isn't answering" if self.herdr_ok is False else '')
                + (" · gh can't read GitHub" if self.github_ok is False else ''))

    @staticmethod
    def look(topic, yours):
        """The color and the word for a topic's status."""
        return (YELLOW, 'YOUR REVIEW') if yours else LOOK.get(topic['status']) or (DIM, clean(topic['status']).upper())

    def chat(self):
        topics, recent = self.content()
        need = sum(t['status'] == 'blocked' for t in topics)
        out = [f'**{self.project}** · {len(topics)} open' + (f' · {need} need{"s" if need == 1 else ""} you' if need else '')
               + self.problems(), '']
        out += [self.item(t) for t in topics]
        if not topics and self.herdr_ok:
            out.append('Nothing open.' if self.common else 'No other agents here, and no repository to report on.')
        if recent:
            out += ['', '**Merged**', *(f'- #{p["number"]} {clean(p["title"])}' for p in recent)]
        # The list is "1. item" and so on, or a line that says there is none.
        listed = (run(SETTINGS, '--project', self.project, 'next') or '').splitlines()
        items = [clean(line.split('. ', 1)[1]) for line in listed if re.match(r'\d+\. ', line)]
        for title, some in (('For you, after a merge', [i[len(AFTER):].strip() for i in items if i.startswith(AFTER)]),
                            ('Next up', [i for i in items if not i.startswith(AFTER)])):
            if some:
                out += ['', f'**{title}**', *(f'- {i}' for i in some)]
        return out

    def item(self, topic):
        """A topic as one item of the list: what its row in the pane says, in words."""
        pull, stages, yours = self.stages(topic) if self.common else (None, [], False)
        age = time.time() - topic['since']
        parts = [self.look(topic, yours)[1] + (f' for {span(age)}' if age >= 60 else '')]  # a new one has no time yet
        if pull:
            parts.append(f'#{pull} ' + ('merged' if stages[-1] == FINISHED else CI[stages[2]] + REVIEW.get(stages[3], '')))
        elif self.common:
            parts.append('no pull request yet' if self.github_read else 'pull request unknown')
        if topic['workers']:
            parts.append(f'+{topic["workers"]} worker{"" if topic["workers"] == 1 else "s"}')
        return f'- **{topic["name"]}**: ' + ' · '.join(parts)

    def frame(self, cols, rows, tick):
        beat = tick % 8 < 4
        topics, recent = self.content()
        need = sum(t['status'] == 'blocked' for t in topics)
        note = f' {time.strftime("%H:%M:%S")} · {len(topics)} open'
        note += f' · {len(recent)} recently merged' if recent else ''
        note += self.problems()
        head = [s(self.project, bold=True)]
        # What needs the user stays in sight in a narrow pane too.
        alarm = [s('  '), pill(mix(RED, WHITE, 0.35 if beat else 0), f'{need} NEED{"S" if need == 1 else ""} YOU')] if need else []
        out = [head + [s(note, DIM)] + alarm if cols >= 100 else head + alarm + [s(note, DIM)], []]
        if self.herdr_ok is None:
            out.append([s('  waiting for herdr', DIM)])
        elif not topics:
            out.append([s('  nothing open' if self.common else '  no other agents here, and no repository to report on', DIM)])
        # One row per topic under one row of stage names, then a count of what's left out.
        name_width = min(28, max(12, cols - 44), max([12] + [len(t['name']) for t in topics]))
        gap = 8 if cols >= name_width + 72 else 2
        names = [[s(' ' * (name_width + 19) + ''.join(f'{name:{gap}}' for name in STAGES), DIM)]] if self.common and gap == 8 else []
        lines = rows - 1  # the last row stays free
        if topics and len(topics) > lines - len(out) - len(names):
            out = out[:1]  # no empty line under the title
            if lines - len(out) - len(names) < 2:
                names = []
        space = lines - len(out) - len(names)
        show = topics if len(topics) <= space else topics[:max(0, space - 1)]
        if show:
            out += names
        out += [self.row(t, name_width, gap, tick) for t in show]
        hidden = topics[len(show):]
        if hidden:
            waiting = [t for t in hidden if self.order(t) < 2]
            color = DIM if not waiting else RED if any(t['status'] == 'blocked' for t in waiting) else YELLOW
            out.append([s(f'  +{len(hidden)} more' + (f', {len(waiting)} waiting on you' if waiting else '')
                          + ': make this pane taller, or zoom it', color)])
        if topics or recent:
            out.append([])
        room = rows - 2 - len(out)
        if recent and room > 0:
            out.append([s('merged', bold=True)])
            for i, pull in enumerate(recent[:room]):
                out.append([s('  '), s('✓', mix(GREEN, OFF, min(1, i / 6))), s(f' #{pull["number"]:<4}', DIM),
                            s(clean(pull['title']), mix((215, 218, 230), DIM, min(1, i / 5)))])
        return out[:max(1, lines)]

    def row(self, topic, name_width, gap, tick):
        """Mark, name, label, stages, time, pull request and workers, on one line."""
        pull, stages, yours = self.stages(topic) if self.common else (None, [], False)
        status, name = topic['status'], topic['name']
        color, word = self.look(topic, yours)
        edge = mix(color, WHITE, 0.5) if status == 'blocked' and tick % 8 < 4 else color
        mark = SPIN[tick % 10] if status == 'working' else MARK.get(status, '·')
        name = name if len(name) <= name_width else name[:name_width - 1] + '…'
        info = f'  {span(time.time() - topic["since"])}' + (f'  #{pull}' if pull else '')
        info += f'  +{topic["workers"]}' if topic['workers'] else ''
        return ([s('▌', edge), s(' '), s(mark, edge), s(f' {name:{name_width}} ', bold=True), pill(edge, f'{word:11}'), s(' ')]
                + self.line(stages, status == 'working', gap, tick) + [s(info, DIM)])

    @staticmethod
    def line(stages, busy, gap, tick):
        """The stages as dots on a line. Light runs along the piece a working topic is on."""
        out, at = [], max((i for i, state in enumerate(stages) if state), default=0)
        for i, state in enumerate(stages):
            color = RED if state == BAD else mix(BLUE, PINK, i / 4) if state else OFF
            dot = DOT[LATER if state == NOW and busy and tick % 8 >= 4 else state]
            out.append(s(dot, color))
            if i == len(stages) - 1:
                break
            done, here = state == FINISHED and stages[i + 1], busy and i == at
            for j in range(gap - 1):
                glow = max(0, 1 - abs(j - (tick * 0.4) % (gap + 4)) / 2) if here else 0
                base = mix(BLUE, PINK, (i + j / gap) / 4) if done else OFF
                out.append(s('━' if done or here else '─', mix(base, mix(BLUE, PINK, (i + 0.5) / 4), glow)))
        return out


class Sidebar:
    """Each topic's stages as one short line in herdr's own sidebar, while the report runs. It's the
    $stage token of the topic's workspace, which herdr shows only if its config asks for it: see
    sidebar.sh, whose color rules go by these characters."""
    KEEP = 15  # seconds herdr keeps a line that isn't sent again

    def __init__(self, report):
        self.report, self.lock, self.sent = report, None, {}
        self.herdr = os.environ.get('HERDR_SOCKET_PATH')  # herdr sets it in each of its panes

    def start(self):
        if self.herdr:
            threading.Thread(target=self.loop, daemon=True).start()

    def loop(self):
        while True:
            try:
                pause = self.send() if self.mine() else 5
            except Exception:  # odd data must not end the thread, as in every()
                pause = 5
            time.sleep(pause)

    def mine(self):
        """Whether this report is the one that sends: a repo can have several coordinators, each with a
        report. The system frees the lock when its report ends, and another one takes over."""
        if not self.lock:
            key = hashlib.sha256(f'{self.herdr}\n{self.report.common}'.encode()).hexdigest()[:12]
            os.makedirs(STATE, exist_ok=True)
            lock = open(os.path.join(STATE, f'sidebar-{key}.lock'), 'w')
            try:
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except OSError:
                lock.close()
                return False
            self.lock = lock
        return True

    def send(self):
        """Send each line that changed, or that herdr would drop soon. Returns the seconds to wait."""
        if not self.report.herdr_ok or self.report.github_ok is None:
            return 0.2  # nothing to go by: old lines run out by themselves
        now, topics = time.time(), self.report.topics
        self.sent = {t['place']: self.sent[t['place']] for t in topics if t['place'] in self.sent}
        for topic in topics:
            line = self.line(topic, int(now * 5))
            before, at = self.sent.get(topic['place'], (None, 0))
            if line == before and now - at < self.KEEP / 3:
                continue
            error = self.tell(topic['place'], line)
            if error and error != 'workspace_not_found':  # that one was just closed
                return 60  # a herdr without this request, most likely
            self.sent[topic['place']] = line, now
        return 0.2

    def line(self, topic, tick):
        pull, stages, yours = self.report.stages(topic)
        if not pull and not self.report.github_read:  # there may be one: the pane says so, a line can't
            stages = [UNKNOWN] * len(STAGES)
        mark = SPIN[tick % 10] if topic['status'] == 'working' else MARK.get(topic['status'], '·')
        dots = '─'.join(DOT[state] for state in stages)
        return f'{mark} {dots}' + (' YOUR REVIEW' if yours else '')

    def tell(self, place, line):
        """One request over herdr's socket: a new process each time would be too much, five times a
        second. Returns herdr's error code, if any."""
        # The source keeps the project's old name: herdr would show the stage of one from before twice.
        ask = {'id': 'stage', 'method': 'workspace.report_metadata', 'params': {
            'workspace_id': place, 'source': 'herdr-coord', 'tokens': {'stage': line}, 'ttl_ms': self.KEEP * 1000}}
        with socket.socket(socket.AF_UNIX) as herdr:
            herdr.settimeout(2)
            herdr.connect(self.herdr)
            herdr.sendall(json.dumps(ask).encode() + b'\n')
            with herdr.makefile('rb') as answer:
                return (json.loads(answer.readline()).get('error') or {}).get('code')


# --- Usage ---

def folder_name(path):
    """The folder Claude Code keeps the logs of a session started in path in."""
    return re.sub('[^a-zA-Z0-9]', '-', path)


class Tokens:
    """Tokens today, from Claude Code's logs. Each look reads only what was added since the
    last. Nothing of the logs is kept but the counts, by message id, and only in memory."""

    def __init__(self, root, worktrees):
        # The project's worktrees are the folders in root. Without a repository, it's root itself.
        self.roots, self.worktrees = {root, os.path.realpath(root)}, worktrees
        self.read, self.topic_of, self.messages = {}, {}, {}
        self.totals = None  # [(topic, read again, new, time of the last)], biggest first

    def session_folder(self, folder, files):
        """The folder a session started in, from the first of its logs that says. `folder`
        alone can't tell app's worktree two-x from app-two's x: both are ...-app-two-x."""
        for path in files:
            try:
                with open(path, 'rb') as log:
                    for line in log:
                        if b'"cwd"' not in line:
                            continue
                        try:
                            cwd = json.loads(line).get('cwd')
                        except (ValueError, AttributeError):
                            continue
                        if isinstance(cwd, str) and folder_name(cwd) == folder:
                            return cwd
            except OSError:
                continue
        return None

    def topic(self, folder, path):
        """The topic a log belongs to, or None if it isn't this project's."""
        within = os.path.relpath(path, os.path.join(LOGS, folder)).split(os.sep)
        session = os.path.join(LOGS, folder, within[0])
        if len(within) > 1:  # a subagent's log, in a folder named after its session
            session += '.jsonl'
        if (folder, session) not in self.topic_of:
            cwd = self.session_folder(folder, [session, path])
            if cwd is None:
                return None  # maybe not written yet: look again next time
            topic = None
            for root in self.roots:
                if not self.worktrees and cwd == root:
                    topic = os.path.basename(root)
                elif self.worktrees and cwd.startswith(root + os.sep):
                    # As the log folder spells it: the encoding keeps the length.
                    start = len(root) + 1
                    topic = folder[start:start + len(cwd[start:].split(os.sep)[0])]
            self.topic_of[folder, session] = topic
        return self.topic_of[folder, session]

    def logs(self):
        names = {folder_name(root) for root in self.roots}
        try:
            folders = os.listdir(LOGS)
        except OSError:
            return
        for folder in folders:
            if folder in names if not self.worktrees else any(folder.startswith(n + '-') for n in names):
                for place, _, files in os.walk(os.path.join(LOGS, folder)):
                    for name in files:
                        if name.endswith('.jsonl'):
                            yield folder, os.path.join(place, name)

    def look(self):
        day = datetime.datetime.now().replace(hour=0, minute=0, second=0, microsecond=0).timestamp()
        for folder, path in self.logs():
            try:
                info = os.stat(path)
                if info.st_mtime < day or info.st_size == self.read.get(path):
                    continue
                topic = self.topic(folder, path)
                if topic:
                    self.read_log(path, info.st_size, topic, day)
            except OSError:
                continue
        self.messages = {k: m for k, m in self.messages.items() if m[1] >= day}
        sums = {}
        for topic, at, again, new in self.messages.values():
            row = sums.setdefault(topic, [0, 0, 0])
            row[0], row[1], row[2] = row[0] + again, row[1] + new, max(row[2], at)
        self.totals = sorted(((t, *row) for t, row in sums.items()), key=lambda r: -(r[1] + r[2]))

    def read_log(self, path, size, topic, day):
        at = self.read.get(path, 0)
        if at > size:
            at = 0  # another file in its place
        with open(path, 'rb') as log:
            log.seek(at)
            for line in log:
                if not line.endswith(b'\n'):
                    break  # still being written
                at += len(line)
                if b'"usage"' not in line:
                    continue
                try:
                    entry = json.loads(line)
                    if entry.get('type') != 'assistant':
                        continue
                    message = entry['message']
                    usage = message['usage']
                    when = datetime.datetime.fromisoformat(entry['timestamp'].replace('Z', '+00:00')).timestamp()
                    count = [number(usage.get(k)) or 0 for k in (
                        'cache_read_input_tokens', 'input_tokens', 'cache_creation_input_tokens', 'output_tokens')]
                except (ValueError, KeyError, AttributeError, TypeError):
                    continue
                if when >= day:
                    # One message is logged several times, once per part, each with the usage so far.
                    self.messages[message.get('id') or (path, at)] = (topic, when, count[0], sum(count[1:]))
        self.read[path] = at


def short(count):
    return f'{count / 1e6:.1f}M' if count >= 1e6 else f'{count / 1e3:.0f}k' if count >= 1e3 else str(int(count))


class Usage:
    def __init__(self, tokens):
        self.tokens, self.limits, self.shown = tokens, {}, {}

    def once(self):
        self.limits = load(os.path.join(STATE, 'limits.json'))
        self.tokens.look()

    def start(self):
        every(5, self.once)

    def ease(self, key, value):
        """A bar's length on its way to value, a step per frame."""
        now = self.shown.get(key, 0.0)
        now += (value - now) * 0.18
        if abs(value - now) < abs(value) * 0.002 + 1e-6:
            now = value
        self.shown[key] = now
        return now

    def frame(self, cols, rows, tick):
        """The limits always, then the biggest topics that fit, then the rest as one line."""
        space, topics = rows - 1, max(1, len(self.tokens.totals or []))
        limits = self.limit_lines(cols, tick)
        if len(limits) + 4 + topics <= space:
            return limits + self.token_lines(cols, topics, tick)
        limits = [line for line in limits if line]  # a small pane: no empty lines
        left = space - len(limits)
        if left >= 4 or left == 2 + topics:
            return limits + [line for line in self.token_lines(cols, left - 2, tick) if line]
        total = sum(row[1] + row[2] for row in self.tokens.totals or [])
        return (limits + [[s('tokens today', bold=True), s(f' {short(total)}, all topics together', DIM)]])[:max(1, space)]

    def windows(self, now):
        """Each plan limit: its key and name, the percentage used, or None and why, and when it resets."""
        windows = self.limits.get('rate_limits')
        windows = windows if isinstance(windows, dict) else {}
        for key, name in (('five_hour', '5 hours'), ('seven_day', 'week')):
            window = windows.get(key)
            window = window if isinstance(window, dict) else {}
            used, resets = number(window.get('used_percentage')), number(window.get('resets_at'))
            why = None
            if used is None or (resets and resets <= now):
                why = f'reset {span(now - resets)} ago, and no new number since' if used is not None else 'not reported by Claude Code'
                used = None
            yield key, name, None if used is None else max(0, min(100, used)), why, resets

    def chat(self):
        now, at = time.time(), number(self.limits.get('at'))
        out = ['**Claude limits** · ' + (f'updated {span(now - at)} ago' if at else 'no numbers yet'), '']
        for _, name, used, why, resets in self.windows(now) if at else ():
            out.append(f'- {name}: ' + (why or f'{used:.0f}%' + (f', resets in {span(resets - now)}' if resets else '')))
        if not at:
            out.append("They come with a session's first reply, on a Claude subscription. An API key has no plan limits.")
        totals = [(clean(topic), again + new) for topic, again, new, _ in self.tokens.totals or []]
        out += ['', '**Tokens today**' + ('' if totals else ': none yet')]
        show = totals if len(totals) <= 10 else totals[:9] + [(f'{len(totals) - 9} others', sum(n for _, n in totals[9:]))]
        return out + [f'- {topic}: {short(count)}' for topic, count in show]

    def limit_lines(self, cols, tick):
        now, at = time.time(), number(self.limits.get('at'))
        note = f' · updated {span(now - at)} ago' if at else ' · waiting for the first numbers'
        out = [[s('Claude limits', bold=True), s(f' {time.strftime("%H:%M:%S")}{note}', DIM)], []]
        if not at:
            return out + [[s(' They come with the first reply of a session started by the coordinator', DIM)],
                          [s(' or kickoff, on a Claude subscription. An API key has no plan limits.', DIM)], []]
        width = max(6, cols - 36)
        for key, name, used, why, resets in self.windows(now):
            label = s(f' {name:8}', bold=True)
            if why:
                self.shown.pop(key, None)
                out += [[label, s(why, DIM)], []]
                continue
            value = self.ease(key, used)
            color = GREEN if value < 60 else YELLOW if value < 85 else RED
            full, part = divmod(int(value / 100 * width * 8), 8)
            glow = (tick * 0.7) % (width + 20)
            bar = [s('█', mix(color, WHITE, max(0, 1 - abs(i - glow) / 5) * 0.5)) for i in range(full)]
            bar += [s(SIDE[part], color, bg=TRACK)] if part else []
            bar.append(s('█' * (width - full - (1 if part else 0)), TRACK))
            ends = [s(f'  resets in {span(resets - now)}', DIM)] if resets else []
            out += [[label] + bar + [s(f' {value:3.0f}%', color, True)] + ends, []]
        return out

    def token_lines(self, cols, room, tick):
        totals = self.tokens.totals
        out = [[s('tokens today', bold=True)], []]
        if not totals:
            return out + [[s("  reading today's logs" if totals is None else '  none yet', DIM)]]
        now, show = time.time(), totals
        if len(totals) > room:
            show, rest = totals[:room - 1], totals[room - 1:]
            show = show + [(f'{len(rest)} others', *(sum(row[i] for row in rest) for i in (1, 2)), max(row[3] for row in rest))]
        name_width = min(28, max(14, cols // 3))
        width = max(4, cols - name_width - 14)
        most = max(row[1] + row[2] for row in show) or 1
        wave = (tick * 0.9) % (width + 14)
        for topic, again, new, last in show:
            active = now - last < 90
            cells = self.ease(('again', topic), again) / most * width
            both = cells + self.ease(('new', topic), new) / most * width
            cells = int(cells)
            full, part = divmod(max(0, int(round(both * 8)) - cells * 8), 8)
            bar = []
            for i in range(cells):
                color = mix(BLUE, PINK, i / width)
                bar.append(s('█', mix(color, WHITE, max(0, 1 - abs(i - wave) / 6) * 0.65) if active else color))
            bar.append(s('█' * full + (SIDE[part] if part else ''), ORANGE))
            used = cells + full + (1 if part else 0)
            dot = s('●' if tick % 10 < 6 else '○', GREEN) if active else s(' ')
            out.append([dot, s(f' {clean(topic)[:name_width - 3]:{name_width - 2}}')] + bar
                       + [s(' ' * max(0, width - used) + f' {short(again + new):>6}')])
        return out + [[], [s('  '), s('█', BLUE), s('█', PINK), s(' chat re-read (cheap)   ', DIM), s('█', ORANGE),
                           s(' new and written   ', DIM), s('●', GREEN), s(' active', DIM)]]


def main(args):
    options = {a for a in args if a.startswith('--')}
    if [a for a in args if a not in options] not in (['report'], ['usage']) or options - {'--no-repo', '--once', '--chat'}:
        sys.exit('usage: dashboard.py report|usage [--no-repo] [--once|--chat]')
    sys.stdout.reconfigure(encoding='utf-8')
    common = None
    folder = os.getcwd()
    if '--no-repo' not in options:
        common = (run('git', 'rev-parse', '--path-format=absolute', '--git-common-dir') or '').strip()
        if not common:
            sys.exit('dashboard: this folder is not in a git repository (use --no-repo for a plain folder)')
        folder = os.path.dirname(common)
    project = os.path.basename(folder)
    if 'report' in args:
        screen = Report(clean(project), common)
    elif common:
        screen = Usage(Tokens(os.path.join(HOME, '.herdr/worktrees', project), worktrees=True))
    else:
        screen = Usage(Tokens(folder, worktrees=False))
    if '--chat' in options:
        screen.once()
        print('\n'.join(screen.chat()))
    elif '--once' in options:
        cols, rows = shutil.get_terminal_size()
        screen.once()
        for tick in range(60):  # enough for the bars to reach their length
            lines = screen.frame(cols, rows, tick)
        print('\n'.join(paint(line, cols, plain=not sys.stdout.isatty()) for line in lines))
    else:
        screen.start()
        live(screen.frame)


if __name__ == '__main__':
    main(sys.argv[1:])
