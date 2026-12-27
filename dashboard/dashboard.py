"""The live panes beside a coordinator, drawn from local data only: no Claude, no tokens.

    dashboard.py report [--no-repo] [--once|--chat]   this repo's topics, from herdr and gh
    dashboard.py usage [--no-repo] [--once|--chat]    the plan limits, and tokens today per topic
    dashboard.py bar                                  one line for herdr's own bar: the plan limits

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
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import unicodedata

# What is special about one kind of agent is in agents/. -I leaves this out of the path.
HERE = os.path.dirname(os.path.realpath(__file__))
sys.path[:0] = [HERE, os.path.join(os.path.dirname(HERE), 'agents')]
sys.dont_write_bytecode = True  # no cache folder in the clone
import herdr  # noqa: E402
import theme  # noqa: E402
from claude import Tokens, number, waits_for  # noqa: E402

HOME = os.path.expanduser('~')
# As in bin/installed.sh: the old folder counts until install.sh has moved it.
DATA = os.path.join(HOME, '.claude/co-herdr')
if not os.path.exists(DATA) and os.path.isdir(os.path.join(HOME, '.claude/herdr-coord')):
    DATA = os.path.join(HOME, '.claude/herdr-coord')
STATE = os.path.join(DATA, 'state')

# These are for herdr's theme `terminal`. With any other, wear() puts the theme's in their place.
TEXT = (215, 218, 230)
DIM, OFF, TRACK, INK = (110, 115, 140), (60, 64, 84), (50, 53, 70), (20, 22, 30)
GREEN, BLUE, PINK = (90, 220, 130), (80, 140, 250), (245, 110, 190)
YELLOW, ORANGE, RED = (255, 200, 80), (255, 190, 90), (255, 85, 85)
OWN = {name: globals()[name] for name in 'TEXT DIM OFF TRACK INK GREEN BLUE PINK YELLOW ORANGE RED'.split()}
SIDE = ' ▏▎▍▌▋▊▉█'


# --- Drawing: a line is a list of (text, color, bold, background) pieces ---

def s(text, fg=None, bold=False, bg=None):
    return (text, fg, bold, bg)


def pill(color, text):
    return s(f' {text} ', INK, True, color)


def mix(a, b, k):
    return tuple(int(x + (y - x) * k) for x, y in zip(a, b))


def wear(found):
    """Draw in the colors of herdr's theme, from the settings in its config."""
    t = theme.colors(found)
    globals().update(OWN if not t else dict(
        TEXT=t['text'], DIM=t['overlay1'], OFF=t['surface1'], TRACK=t['surface0'], INK=t['panel_bg'], GREEN=t['green'],
        BLUE=t['blue'], PINK=t['mauve'], YELLOW=t['yellow'], ORANGE=t['peach'], RED=t['red']))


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


def changes(lines, before, cols, rows):
    """What turns the last frame, or None after a new size, into this one: only the lines that changed,
    and nothing if none did. A line is written over the old one and only what is left behind it is
    erased, and the terminal shows it all at once (synchronized output), so it never flickers."""
    out = ''
    for i, line in enumerate(lines):
        if before is None or i >= len(before) or line != before[i]:
            # After a full line the cursor is still on its last column, and would erase that.
            full = fit(''.join(text for text, *_ in line), cols)[1] >= cols
            out += f'\033[{i + 1};1H\033[0m{paint(line, cols)}' + ('' if full else '\033[0m\033[K')
    if len(lines) < (rows if before is None else len(before)):
        out += f'\033[{len(lines) + 1};1H\033[0m\033[J'
    return f'\033[?2026h{out}\033[?2026l' if out else ''


def live(frame):
    """Draw frame(cols, rows) once a second until the pane closes or Ctrl-C, or while it's hidden, only
    when shown.ring() says so. Nothing in it moves by itself: each change on the screen costs herdr and
    the terminal more than it costs this."""
    for sig in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, stop)
    # A new size is drawn at once: its signal writes to this pipe, as shown.ring() does, which ends the wait.
    woken, wake = os.pipe()
    os.set_blocking(wake, False)
    signal.set_wakeup_fd(wake, warn_on_full_buffer=False)
    signal.signal(signal.SIGWINCH, lambda *_: None)
    shown.bell = wake
    size, before = None, None
    try:
        sys.stdout.write('\033[?1049h\033[?25l')
        while True:
            now = tuple(os.get_terminal_size(sys.stdout.fileno()))
            if now != size:
                size, before = now, None
            lines = frame(*size)[:size[1]]
            sys.stdout.write(changes(lines, before, *size))
            sys.stdout.flush()
            before = lines
            if select.select([woken], [], [], 1 if shown.now else None)[0]:
                os.read(woken, 512)
    except (KeyboardInterrupt, OSError):
        pass
    finally:
        try:
            sys.stdout.write('\033[0m\033[?25h\033[?1049l')
            sys.stdout.flush()
        except (OSError, ValueError):
            pass


shown = herdr.Shown()  # only the usage follows it: the report is up to date at all times


def every(seconds, work, hidden=None):
    """Call work again and again, on a thread of its own, so a slow answer never stops the drawing.
    `hidden` is the seconds between while nobody sees the pane, if that may be longer."""
    def loop():
        while True:
            try:
                work()
            except Exception:  # odd data must not end the thread: the next look may be fine
                pass
            shown.rest(seconds, hidden or seconds)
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


def listed(kind):
    """herdr's workspaces, tabs or agents: from its socket, or else from its command."""
    try:
        found = herdr.ask(f'{kind}.list')['result'][f'{kind}s'] if herdr.SOCKET else None
    except (OSError, ValueError, KeyError, TypeError):
        found = None
    if found is None:
        found = (run_json('herdr', kind, 'list') or {}).get('result', {}).get(f'{kind}s')
    return found


def load(path):
    try:
        with open(path, encoding='utf-8') as f:
            data = json.load(f)
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


def stamp(path):
    """What tells a changed file from the same one, and None without the file."""
    try:
        info = os.stat(path)
    except OSError:
        return None
    return info.st_mtime_ns, info.st_size, info.st_ino


def save(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    handle, temp = tempfile.mkstemp(dir=os.path.dirname(path))
    with os.fdopen(handle, 'w', encoding='utf-8') as f:
        json.dump(data, f)
    os.replace(temp, path)


def span(seconds):
    m = max(0, int(seconds / 60))
    if m >= 1440:
        return f'{m // 1440}d {m % 1440 // 60}h'
    return f'{m // 60}h {m % 60:02d}m' if m >= 60 else f'{m}m'


# --- The report ---

LOOK = {'working': ('BLUE', 'working'), 'blocked': ('RED', 'needs you'), 'done': ('GREEN', 'done'),
        'idle': ('YELLOW', 'idle'), None: ('DIM', 'no agent')}  # a color by its name: the theme can change
MARK = {'working': '▸', 'blocked': '!', 'done': '✓'}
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
        self.blocked = []  # the panes of all agents that wait for an answer, of other projects too
        self.user_merges, self.settings = False, None  # the settings file, as it was when last read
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
        spaces, tabs, agents = (listed(kind) for kind in ('workspace', 'tab', 'agent'))
        if spaces is None or tabs is None or agents is None:
            self.herdr_ok = False
            return
        if self.common:
            self.read_settings()
            order = {tab['tab_id']: tab['number'] for tab in tabs}
            topics = [self.topic(space, agents, order) for space in spaces if self.ours(space)]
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
        self.blocked = [a['pane_id'] for a in agents if a.get('agent_status') == 'blocked' and a.get('pane_id')]
        self.topics = topics
        self.herdr_ok = True

    def read_settings(self):
        """Who merges, asked again only once the settings file has changed."""
        if self.settings and self.settings[1] == stamp(self.settings[0]):
            return
        path = (run(SETTINGS, '--project', self.project, 'path') or '').strip()
        before = stamp(path)  # from before it is read, so that a change meanwhile isn't missed
        merge = run(SETTINGS, '--project', self.project, 'get', 'Merge')
        self.user_merges = merge is not None and merge.strip() in ('you', '')  # you is the default
        self.settings = (path, before) if path and merge is not None else None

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
        workers = [a for a in inside if a is not lead]
        path = space['worktree']['checkout_path']
        branch = (run('git', '-C', path, 'branch', '--show-current') or '').strip()
        yours = self.user_merges or bool(branch) and (
            run('git', '-C', path, 'config', '--get', f'branch.{branch}.coordReview') or '').strip() == 'you'
        return self.card(clean(space.get('label') or os.path.basename(path)), lead,
                         space['workspace_id'], workers, branch, yours)

    def card(self, name, agent, place=None, workers=(), branch='', yours=False):
        agent = agent or {}
        status = agent.get('agent_status')
        stuck = [w for w in workers if w.get('agent_status') == 'blocked']
        if status == 'blocked':
            doing = waits_for(agent.get('cwd'), (agent.get('agent_session') or {}).get('value'))
        elif stuck:  # a worker is its lead's: it shows there
            status, doing = 'blocked', f'worker {self.short(stuck[0], agent)} waits for an answer'
        else:
            doing = agent.get('terminal_title_stripped') or ''
            doing = '' if doing in (agent.get('name'), name, 'Claude Code') else doing
        key = f'{place or agent.get("pane_id")} {name} {status} {agent.get("state_change_seq")}'
        since = number(self.seen.get(key)) or time.time()
        return {'key': key, 'place': place, 'name': name, 'status': status, 'since': since, 'workers': len(workers),
                'branch': branch, 'yours': yours, 'doing': clean(doing), 'stuck': bool(stuck), 'pane': agent.get('pane_id'),
                'worker_panes': [w['pane_id'] for w in workers if w.get('pane_id')]}

    @staticmethod
    def short(worker, lead):
        """A worker's name without its lead's in front, as start-worker.sh puts it there."""
        name, before = worker.get('name') or 'unnamed', (lead.get('name') or '') + '-'
        return name[len(before):] if len(before) > 1 and name.startswith(before) else name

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
        color, word = ('YELLOW', 'your review') if yours else LOOK.get(topic['status']) or ('DIM', clean(topic['status']))
        return globals()[color], word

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

    def frame(self, cols, rows):
        topics, recent = self.content()
        need = sum(t['status'] == 'blocked' for t in topics)
        note = f' {len(topics)} open'
        note += f' · {len(recent)} recently merged' if recent else ''
        note += self.problems()
        if cols < len(self.project) + len(note) + (17 if need else 0):  # the merged ones give way
            note = f' {len(topics)} open' + self.problems()
        head = [s(self.project, bold=True)]
        # What needs the user stays in sight in a narrow pane too.
        alarm = [s('  '), pill(RED, f'{need} need{"s" if need == 1 else ""} you')] if need else []
        out = [head + [s(note, DIM)] + alarm if cols >= 100 else head + alarm + [s(note, DIM)], []]
        if self.herdr_ok is None:
            out.append([s('  waiting for herdr', DIM)])
        elif not topics:
            out.append([s('  nothing open' if self.common else '  no other agents here, and no repository to report on', DIM)])
        # One row per topic under one row of stage names, then a count of what's left out.
        name_width = min(28, max(12, cols - 41), max([12] + [len(t['name']) for t in topics]))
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
        # What each is doing goes under it, if there's room for all of them.
        tell = len(topics) + sum(1 for t in topics if t['doing']) <= space
        for topic in show:
            out.append(self.row(topic, name_width, gap))
            if tell and topic['doing']:
                color = self.look(topic, self.common and self.stages(topic)[2])[0]
                doing, _ = fit(topic['doing'], max(1, cols - 5))
                doing = doing if doing == topic['doing'] else doing.rstrip() + '…'
                out.append([s('▌', color), s('   ' + doing, color if self.order(topic) < 2 else DIM)])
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
                            s(clean(pull['title']), mix(TEXT, DIM, min(1, i / 5)))])
        return out[:max(1, lines)]

    def row(self, topic, name_width, gap):
        """Mark, name, label, stages, time, pull request and workers, on one line."""
        pull, stages, yours = self.stages(topic) if self.common else (None, [], False)
        status, name = topic['status'], topic['name']
        color, word = self.look(topic, yours)
        mark = MARK.get(status, '·')
        name = name if len(name) <= name_width else name[:name_width - 1] + '…'
        info = f'  {span(time.time() - topic["since"])}' + (f'  #{pull}' if pull else '')
        info += f'  +{topic["workers"]}' if topic['workers'] else ''
        return ([s('▌', color), s(' '), s(mark, color), s(f' {name:{name_width}} ', bold=True), pill(color, f'{word:11}'), s(' ')]
                + self.line(stages, status == 'working', gap) + [s(info, DIM)])

    @staticmethod
    def line(stages, busy, gap):
        """The stages as dots on a line. The piece a working topic is on is thick, too."""
        out, at = [], max((i for i, state in enumerate(stages) if state), default=0)
        for i, state in enumerate(stages):
            color = RED if state == BAD else mix(BLUE, PINK, i / 4) if state else OFF
            out.append(s(DOT[state], color))
            if i == len(stages) - 1:
                break
            done, here = state == FINISHED and stages[i + 1], busy and i == at
            for j in range(gap - 1):
                color = mix(BLUE, PINK, (i + j / gap) / 4)
                out.append(s('━' if done or here else '─', color if done else mix(OFF, color, 0.4) if here else OFF))
        return out


class Sidebar:
    """What herdr's own sidebar shows of the topics while the report runs, as tokens that herdr shows only
    if its config asks for them: see sidebar.sh, which writes that. $need is on a lead that waits on the
    user, and $first sorts the agents list: what waits on the user is on top. $stage, a topic's stages as one short line, is for configs from before $need. And workers are
    left out of the agents list."""
    KEEP = 15  # seconds herdr keeps a line that isn't sent again

    def __init__(self, report):
        self.report, self.lock, self.sent, self.viewed = report, None, {}, 0

    def start(self):
        if herdr.SOCKET:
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
            key = hashlib.sha256(f'{herdr.SOCKET}\n{self.report.common}'.encode()).hexdigest()[:12]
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
            return 1  # nothing to go by: old lines run out by themselves
        now, topics = time.time(), self.report.topics
        if now - self.viewed > 60:  # again now and then: herdr forgets it at a restart
            self.viewed = now
            if theme.mentions('$need'):  # without the lines of sidebar.sh, the agents list stays the user's
                self.ask('agent.view.set', {'source': 'co-herdr', 'label': 'need you',
                         'sort': [{'field': {'token': 'first'}}, {'field': 'attention', 'order': 'desc'}],
                         'filter': {'op': 'all', 'filters': [
                             {'op': 'not', 'filter': {'op': 'eq', 'field': {'token': 'role'}, 'value': 'worker'}},
                             # By its status too: on another machine there may be no report to send $first.
                             {'op': 'any', 'filters': [{'op': 'exists', 'field': {'token': 'first'}},
                                                       {'op': 'eq', 'field': 'status', 'value': 'blocked'}]}]}})
        # Of every agent, or a coordinator that asks something would be below the leads.
        lines = {('pane', pane): {'first': '1'} for pane in self.report.blocked}
        for topic in topics:
            lines['workspace', topic['place']] = {'stage': self.line(topic)}
            if topic['pane']:  # without its lead, a worker that waits shows as itself
                need = self.need(topic)
                lines['pane', topic['pane']] = {
                    'need': need, 'first': '1' if topic['status'] == 'blocked' else '2' if need else None}
                lines.update({('pane', pane): {'role': 'worker'} for pane in topic['worker_panes']})
        self.sent = {place: sent for place, sent in self.sent.items() if place in lines}
        for place, tokens in lines.items():
            before, at = self.sent.get(place, (None, 0))
            if tokens == before and now - at < self.KEEP / 3 or before is None and not any(tokens.values()):
                continue
            error = self.tell(*place, tokens)
            if error and not error.endswith('_not_found'):  # that one was just closed
                return 60  # a herdr without this request, most likely
            self.sent[place] = tokens, now
        return 1

    def need(self, topic):
        """What a lead waits on the user for, short enough for a narrow sidebar."""
        if topic['status'] == 'blocked':
            return ('worker waits on you' if topic['stuck'] else
                    'asks you a question' if topic['doing'].startswith('asks: ') else 'waits on you')
        pull, _, yours = self.report.stages(topic)
        return f'#{pull} for your review' if yours else None

    def line(self, topic):
        pull, stages, yours = self.report.stages(topic)
        if not pull and not self.report.github_read:  # there may be one: the pane says so, a line can't
            stages = [UNKNOWN] * len(STAGES)
        dots = '─'.join(DOT[state] for state in stages)
        return f'{MARK.get(topic["status"], "·")} {dots}' + (' YOUR REVIEW' if yours else '')

    def tell(self, kind, place, tokens):
        # The source keeps the project's old name: herdr would show the stage of one from before twice.
        return self.ask(f'{kind}.report_metadata', {
            f'{kind}_id': place, 'source': 'herdr-coord', 'tokens': tokens, 'ttl_ms': self.KEEP * 1000})

    def ask(self, method, params):
        """Returns herdr's error code, if any."""
        return (herdr.ask(method, params).get('error') or {}).get('code')


# --- Usage ---

def short(count):
    return f'{count / 1e6:.1f}M' if count >= 1e6 else f'{count / 1e3:.0f}k' if count >= 1e3 else str(int(count))


BAR = 'coh bar'  # in herdr's config, if sidebar.sh put the limits in herdr's own bar
TYPES = re.compile('(?:feat|fix|docs|chore|test|refactor|perf|ci|build|style)-(?=.)')


class Usage:
    def __init__(self, tokens):
        self.tokens, self.limits = tokens, {}
        self.in_bar = False  # whether herdr's own bar has the limits, so that the pane needn't

    def totals(self):
        """The counts by topic, without the type in front of its name unless two would be the same."""
        rows = self.tokens.totals
        if not rows:
            return rows
        names = [TYPES.sub('', clean(row[0]), count=1) for row in rows]
        return [(name if names.count(name) == 1 else clean(row[0]), *row[1:]) for name, row in zip(names, rows)]

    def once(self):
        self.limits = load(os.path.join(STATE, 'limits.json'))
        self.tokens.look()

    def start(self):
        def look():
            self.once()
            shown.ring()
        shown.start()
        every(60, look, hidden=600)

    def frame(self, cols, rows):
        """The limits always, then the biggest topics that fit, then the rest as one line."""
        space, topics = rows - 1, max(1, len(self.tokens.totals or []))
        limits = [] if self.in_bar and number(self.limits.get('at')) else self.limit_lines(cols)
        if len(limits) + 4 + topics <= space:
            return limits + self.token_lines(cols, topics)
        limits = [line for line in limits if line]  # a small pane: no empty lines
        left = space - len(limits)
        if left >= 4 or left == 2 + topics:
            return limits + [line for line in self.token_lines(cols, left - 2) if line]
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
        totals = [(topic, again + new) for topic, again, new, _ in self.totals() or []]
        out += ['', '**Tokens today**' + ('' if totals else ': none yet')]
        show = totals if len(totals) <= 10 else totals[:9] + [(f'{len(totals) - 9} others', sum(n for _, n in totals[9:]))]
        return out + [f'- {topic}: {short(count)}' for topic, count in show]

    def limit_lines(self, cols):
        now, at = time.time(), number(self.limits.get('at'))
        note = f' updated {span(now - at)} ago' if at else ' waiting for the first numbers'
        out = [[s('Claude limits', bold=True), s(note, DIM)], []]
        if not at:
            return out + [[s(' They come with the first reply of a session started by the coordinator', DIM)],
                          [s(' or kickoff, on a Claude subscription. An API key has no plan limits.', DIM)], []]
        width = max(6, cols - 36)
        for _, name, used, why, resets in self.windows(now):
            label = s(f' {name:8}', bold=True)
            if why:
                out += [[label, s(why, DIM)], []]
                continue
            color = GREEN if used < 60 else YELLOW if used < 85 else RED
            full, part = divmod(int(used / 100 * width * 8), 8)
            bar = [s('█' * full, color)]
            bar += [s(SIDE[part], color, bg=TRACK)] if part else []
            bar.append(s('█' * (width - full - (1 if part else 0)), TRACK))
            ends = [s(f'  resets in {span(resets - now)}', DIM)] if resets else []
            out += [[label] + bar + [s(f' {used:3.0f}%', color, True)] + ends, []]
        return out

    def token_lines(self, cols, room):
        totals = self.totals()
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
        for topic, again, new, last in show:
            cells, both = again / most * width, (again + new) / most * width
            cells = int(cells)
            full, part = divmod(max(0, int(round(both * 8)) - cells * 8), 8)
            bar = [s('█', mix(BLUE, PINK, i / width)) for i in range(cells)]
            bar.append(s('█' * full + (SIDE[part] if part else ''), ORANGE))
            used = cells + full + (1 if part else 0)
            dot = s('●', GREEN) if now - last < 90 else s(' ')
            out.append([dot, s(f' {clean(topic)[:name_width - 3]:{name_width - 2}}')] + bar
                       + [s(' ' * max(0, width - used) + f' {short(again + new):>6}')])
        return out + [[], [s('  '), s('█', BLUE), s('█', PINK), s(' chat re-read (cheap)   ', DIM), s('█', ORANGE),
                           s(' new and written   ', DIM), s('●', GREEN), s(' active', DIM)]]


def bar():
    """One line for herdr's own bar: each limit with the time it has left. herdr takes color codes
    out and gives the line one color, but a colored dot is a character."""
    out, pane = [], os.environ.get('HERDR_ACTIVE_PANE_ID')
    layout = run_json(os.environ.get('HERDR_BIN_PATH') or 'herdr', 'pane', 'layout', '--pane', pane) if pane else None
    try:
        narrow = layout['result']['layout']['area']['width'] < 130  # the tabs need the room
    except (KeyError, TypeError):
        narrow = False
    usage, now = Usage(None), time.time()
    usage.limits = load(os.path.join(STATE, 'limits.json'))
    for key, name, used, _, resets in usage.windows(now):
        if used is not None:
            full = min(10, int(used / 10 + 0.5))
            dot = '🟢' if used < 60 else '🟡' if used < 85 else '🔴'  # as the bars in the pane
            if narrow:
                out.append(f'{dot} {used:.0f}%' + (f' {span(resets - now)}' if resets else ''))
                continue
            out.append(f'{dot} {"5h" if key == "five_hour" else name} {"▰" * full}{"▱" * (10 - full)} {used:.0f}%'
                       + (f' · {span(resets - now)} left' if resets else ''))
    return '   '.join(out)


def main(args):
    if args == ['bar']:
        sys.stdout.reconfigure(encoding='utf-8')
        print(bar())
        return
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
        return

    def follow():
        """herdr's theme, also after the user changes it."""
        wear(theme.settings(theme.config_path()))
        if isinstance(screen, Usage):
            screen.in_bar = theme.mentions(BAR)
    follow()
    if '--once' in options:
        cols, rows = shutil.get_terminal_size()
        screen.once()
        lines = screen.frame(cols, rows)
        print('\n'.join(paint(line, cols, plain=not sys.stdout.isatty()) for line in lines))
    else:
        every(5, follow, hidden=60)
        screen.start()
        live(screen.frame)


if __name__ == '__main__':
    main(sys.argv[1:])
