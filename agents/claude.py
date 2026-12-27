"""Claude Code's logs: the tokens for the usage pane, and what a session waits for. Standard library only."""
import datetime
import json
import os
import re

LOGS = os.path.join(os.path.expanduser('~'), '.claude/projects')


def number(value):
    return value if isinstance(value, (int, float)) and not isinstance(value, bool) else None


def folder_name(path):
    """The folder Claude Code keeps the logs of a session started in path in."""
    return re.sub('[^a-zA-Z0-9]', '-', path)


def waits_for(folder, session):
    """What a session that waits on the user asks, from the end of its log: a question's own words, or
    the tool it wants to use. The log may not have it yet."""
    asked = {}
    try:
        with open(os.path.join(LOGS, folder_name(folder or ''), f'{session}.jsonl'), 'rb') as log:
            log.seek(max(0, os.fstat(log.fileno()).st_size - 200_000))
            lines = log.read().splitlines()
    except OSError:
        lines = []
    for line in lines:
        try:
            parts = json.loads(line)['message']['content']
            for part in parts if isinstance(parts, list) else ():
                if part.get('type') == 'tool_use':
                    asked[part['id']] = part
                elif part.get('type') == 'tool_result':
                    asked.pop(part['tool_use_id'], None)
        except (ValueError, KeyError, AttributeError, TypeError):
            continue
    for part in reversed(list(asked.values())):
        try:
            if part['name'] == 'AskUserQuestion':
                return 'asks: ' + str(part['input']['questions'][0]['question'])
            return f'asks to use {part["name"]}'
        except (KeyError, IndexError, TypeError):
            continue
    return 'waits for your answer'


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
