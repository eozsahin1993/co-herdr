#!/usr/bin/env python3
"""Makes docs/demo.gif, the recording in the README.

    dashboard/fetch.sh                     # the report's program, if it isn't there yet
    docs/record.py demo.cast               # takes about a minute
    agg --font-size 24 --line-height 1.3 --fps-cap 8 demo.cast docs/demo.gif

agg is https://github.com/asciinema/agg, 1.9.0 for the one in the repo.

The report is the real `heel report`, on made-up topics: it asks the stand-ins for herdr and gh of the
tests, in a home and a repo of its own. So nothing of this computer gets in. The chat above it is only
text, from SCENES. Each scene is a new start of the report, with the wait for its data cut out. If a stand-in fails, or a topic
isn't there, it stops and says so. The stand-ins are built first, which needs cargo.
"""
import fcntl
import json
import os
import pty
import re
import select
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import textwrap
import time

ROOT = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
COLS, CHAT, REPORT = 64, 6, 12  # as narrow as this, it can be read on a phone; the rows of each
SETTLE = 2.5  # seconds until the report has all its data
TEXT, DIM, BLUE, PINK = '205;214;244', '127;132;156', '137;180;250', '203;166;247'  # herdr's theme catppuccin

LOGIN, EXPORT = 'fix/login-timeout', 'feat/export-csv'
WORK = {LOGIN: 'Longer sessions, with a refresh in time', EXPORT: 'CSV export of the orders'}
TITLES = {42: (LOGIN, 'fix: keep people signed in for 30 days'), 43: (EXPORT, 'feat: export the orders as CSV'),
          41: ('fix/signup-errors', 'fix: clearer errors on the sign-up form'), 40: ('fix/broken-links', 'fix: broken links in the footer'),
          39: ('feat/search', 'feat: search in the help pages')}


def topic(branch, status, minutes, workers=0, asks=None, reviewing=False):
    return {'branch': branch, 'status': status, 'minutes': minutes, 'workers': workers, 'asks': asks, 'reviewing': reviewing}


# Seconds, open topics, open pull requests with their CI, how many are merged, and what is said at which second.
SCENES = [
    (6.0, [], {}, 3, [(0.8, 'you', 'People get logged out too often. And orders need a CSV export.'),
                      (4.5, 'coordinator', 'Two topics, so I started two leads.')]),
    (4.0, [topic(LOGIN, 'working', 1), topic(EXPORT, 'working', 1)], {}, 3, []),
    (6.5, [topic(LOGIN, 'blocked', 1, asks='Keep people signed in for 30 days?'), topic(EXPORT, 'working', 9, 3)], {}, 3,
     [(0.8, 'coordinator', 'fix-login-timeout is blocked: it waits for your answer.'),
      (3.6, 'you', '30 days is fine, tell it.')]),
    (3.0, [topic(LOGIN, 'working', 2, reviewing=True), topic(EXPORT, 'working', 21, 3)], {}, 3, []),
    (3.0, [topic(LOGIN, 'done', 1), topic(EXPORT, 'working', 26)], {42: ''}, 3, []),
    (6.5, [topic(LOGIN, 'done', 1), topic(EXPORT, 'done', 1)], {42: 'SUCCESS', 43: ''}, 3,
     [(0.8, 'coordinator', '#42 is ready for you: reviewed, CI passed, and I checked the diff.'),
      (4.2, 'you', 'Looks good, merge it.')]),
    (4.5, [topic(EXPORT, 'done', 2)], {43: 'SUCCESS'}, 4, [(0.6, 'coordinator', 'Merged #42. #43 is ready for you too.'),
                                                            (2.8, 'you', 'Merge that one as well.')]),
    (4.0, [], {}, 5, [(0.6, 'coordinator', 'Merged #43. Nothing is open.')]),
]


def git(*args):
    # Not with the caller's git settings, hooks or repo.
    env = {'PATH': os.environ['PATH'], 'GIT_CONFIG_GLOBAL': '/dev/null', 'GIT_CONFIG_NOSYSTEM': '1'}
    subprocess.run(['git', *args], env=env, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def lines(path, rows):
    with open(path, 'w', encoding='utf-8') as f:
        f.writelines(json.dumps(row) + '\n' for row in rows)


def stage(home, repo, fake, topics, pulls, merged):
    """What the stand-ins for herdr and gh answer in this scene."""
    spaces, tabs, agents, since = [], [], [], {}
    for open_topic in topics:
        branch, status = open_topic['branch'], open_topic['status']
        name = branch.replace('/', '-')
        path = f'{home}/.herdr/worktrees/website/{name}'
        if not os.path.exists(path):
            git('-C', repo, 'worktree', 'add', '-b', branch, path)
        spaces.append({'workspace_id': name, 'label': name, 'worktree': {
            'is_linked_worktree': True, 'repo_key': f'{repo}/.git', 'checkout_path': path}})
        tabs.append({'workspace_id': name, 'tab_id': f'{name}:t1', 'number': 1})
        agents.append({'workspace_id': name, 'tab_id': f'{name}:t1', 'pane_id': f'{name}:p1', 'name': name, 'cwd': path,
                       'agent_status': status, 'state_change_seq': 1, 'agent_session': {'value': 's1'},
                       'terminal_title_stripped': WORK[branch],
                       # The label of review.sh, with a process that lives.
                       'tokens': {'review_1-1': f'{os.getpid()} diff 3f2a1c9'} if open_topic['reviewing'] else {}})
        agents += [{'workspace_id': name, 'tab_id': f'{name}:t{n + 2}', 'pane_id': f'{name}:p{n + 2}', 'name': f'{name}-tests',
                    'cwd': path, 'agent_status': 'working'} for n in range(open_topic['workers'])]
        since[f'{name} {name} {"reviewing" if open_topic["reviewing"] else f"{status} 1"}'] = time.time() - open_topic['minutes'] * 60 - 10
        log = f'{home}/.claude/projects/{re.sub("[^a-zA-Z0-9]", "-", path)}/s1.jsonl'
        os.makedirs(os.path.dirname(log), exist_ok=True)
        lines(log, [{'message': {'content': [{'type': 'tool_use', 'id': 'q', 'name': 'AskUserQuestion',
                                             'input': {'questions': [{'question': open_topic['asks']}]}}]}}])
    lines(f'{fake}/workspaces', spaces)
    lines(f'{fake}/tabs', tabs)
    lines(f'{fake}/agents', agents)
    rows = [{'state': 'open', 'number': n, 'statusCheckRollup': [{'conclusion': end}]} for n, end in pulls.items()]
    # Each was reviewed before its pull request was opened, and passed the final check: review.sh keeps both in git's config.
    head = subprocess.check_output(['git', '-C', repo, 'rev-parse', 'main'], text=True).strip()
    for row in rows:
        row['headRefOid'] = head
        for mark in ('coordReviewed', 'coordChecked'):
            git('-C', repo, 'config', f"branch.{TITLES[row['number']][0]}.{mark}", head)
    rows += [{'state': 'merged', 'number': n, 'mergedAt': f'2026-01-{n}'[:10]} for n in range(39, 39 + merged)]
    for row in rows:
        row['headRefName'], row['title'] = TITLES[row['number']]
        row['url'] = f"https://github.com/example/website/pull/{row['number']}"
    lines(f'{fake}/pulls', rows)
    state = f'{home}/.config/heel/state'
    os.makedirs(state, exist_ok=True)
    with open(f'{state}/website.report.json', 'w', encoding='utf-8') as f:
        json.dump(since, f)


def stand_ins(folder, fake):
    """Those of the tests, each behind a script that keeps in $FAKE/failed what went wrong: the report itself goes on without."""
    os.makedirs(folder)
    for name in ('herdr', 'gh'):
        with open(f'{folder}/{name}', 'w', encoding='utf-8') as f:
            f.write(f'''#!/bin/sh
words=$(mktemp "$FAKE/words.XXXXXX")
"{ROOT}/tests/fakes/{name}" "$@" 2>"$words" && exit
status=$?
{{ echo "{name} $* ended with $status:"; cat "$words"; }} >>"$FAKE/failed"
exit $status
''')
        os.chmod(f'{folder}/{name}', 0o755)
    program = subprocess.run([f'{ROOT}/tests/stand-in.sh'], check=True, stdout=subprocess.PIPE, text=True).stdout.strip()
    return {'FAKE': fake, 'HEEL_STAND_IN': program, 'PATH': f'{folder}:{ROOT}/tests/fakes:{os.environ["PATH"]}'}


def play(repo, env, topics, seconds):
    """What the report writes: [second, text], with all until it has its data as one piece at 0."""
    pid, tty = pty.fork()
    if not pid:
        fcntl.ioctl(1, termios.TIOCSWINSZ, struct.pack('HHHH', REPORT, COLS, 0, 0))
        os.chdir(repo)
        os.execve(f'{ROOT}/dashboard/show.sh', ['show.sh', 'report'], env)
    begun, out = time.monotonic(), b''
    pieces = []
    while (now := time.monotonic() - begun - SETTLE) < seconds:
        if select.select([tty], [], [], 0.05)[0]:
            try:
                out += os.read(tty, 65536)
            except OSError:
                sys.exit('the report ended by itself: ' + out.decode('utf-8', 'replace'))
        # Only whole frames: a frame ends with the end of its synchronized output.
        whole, end, rest = out.rpartition(b'\033[?2026l')
        if end and now >= 0:
            pieces.append([now if pieces else 0, (whole + end).decode()])
            out = rest
    os.kill(pid, signal.SIGTERM)
    os.close(tty)
    os.waitpid(pid, 0)
    if os.path.exists(f'{env["FAKE"]}/failed'):
        with open(f'{env["FAKE"]}/failed', encoding='utf-8') as f:
            sys.exit('a stand-in failed: ' + f.read())
    for name in [open_topic['branch'].replace('/', '-') for open_topic in topics]:
        if not any(name in text for _, text in pieces):
            sys.exit(f"the report doesn't show {name}")
    # The report is drawn below the chat, so its rows move down. It may not leave its own screen.
    below = CHAT + 3
    return [[at, re.sub(r'\033\[(\d+);1H', lambda m: f'\033[{int(m[1]) + below};1H', re.sub(r'\033\[\?(1049|25)[hl]', '', text))]
            for at, text in pieces]


def title(row, name):
    return f'\033[{row};1H\033[38;2;{DIM}m── {name} {"─" * (COLS - 4 - len(name))}\033[0m'


def chat(said):
    """The last of what was said, on the rows of the chat."""
    rows = []
    for who, text in said:
        for n, line in enumerate(textwrap.wrap(text, COLS - 14)):
            rows.append((who, '' if n else who, line))
    out = ''
    for row, (who, name, line) in enumerate([*rows[-CHAT:], *[('', '', '')] * CHAT][:CHAT]):
        color = BLUE if who == 'you' else PINK
        out += f'\033[{row + 2};1H\033[1;38;2;{color}m {name:<12}\033[0;38;2;{TEXT}m{line}\033[0m\033[K'
    return out


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    events, start, said = [[0, '\033[?25l' + title(1, 'coordinator') + title(CHAT + 3, 'report')]], 0, []
    with tempfile.TemporaryDirectory() as temp:
        home, fake, repo = f'{temp}/home', f'{temp}/fake', os.path.realpath(temp) + '/code/website'
        os.makedirs(home)
        os.makedirs(fake)
        git('init', '-b', 'main', repo)
        # With a workflow, so that the bar has the step CI from the first scene on.
        os.makedirs(f'{repo}/.github/workflows')
        with open(f'{repo}/.github/workflows/checks.yml', 'w', encoding='utf-8') as f:
            f.write('on: pull_request\n')
        git('-C', repo, 'add', '.github')
        git('-C', repo, '-c', 'user.name=Demo', '-c', 'user.email=demo@example.com', 'commit', '-m', 'first')
        env = {'HOME': home, **stand_ins(f'{temp}/bin', fake), 'TERM': 'xterm-256color', 'LANG': 'en_US.UTF-8'}
        for seconds, topics, pulls, merged, lines_said in SCENES:
            stage(home, repo, fake, topics, pulls, merged)
            events += [[start + at, text] for at, text in play(repo, env, topics, seconds)]
            for at, who, text in lines_said:
                # You type; the coordinator's words are there at once.
                for n in range(3, len(text), 3) if who == 'you' else ():
                    events.append([start + at + n / 30, chat([*said, (who, text[:n] + '▏')])])
                said.append((who, text))
                events.append([start + at + (len(text) / 30 if who == 'you' else 0), chat(said)])
            start += seconds
    events.sort(key=lambda event: event[0])
    theme = {'fg': '#cdd6f4', 'bg': '#1e1e2e', 'palette': ':'.join(['#45475a', '#f38ba8', '#a6e3a1', '#f9e2af', '#89b4fa', '#cba6f7', '#94e2d5', '#bac2de'] * 2)}
    with open(sys.argv[1], 'w', encoding='utf-8') as f:
        print(json.dumps({'version': 2, 'width': COLS, 'height': CHAT + 3 + REPORT, 'theme': theme}), file=f)
        for at, text in events:
            print(json.dumps([round(at, 3), 'o', text]), file=f)


if __name__ == '__main__':
    main()
