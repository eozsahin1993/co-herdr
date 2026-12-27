"""herdr's socket, for the dashboard's panes: a request costs far less than starting `herdr`, and
herdr says there when another tab is shown. Standard library only.
"""
import json
import os
import select
import socket
import threading
import time

SOCKET = os.environ.get('HERDR_SOCKET_PATH')  # herdr sets both in each of its panes
PANE = os.environ.get('HERDR_PANE_ID')
MOVES = ('workspace.focused', 'tab.focused', 'workspace.closed', 'tab.closed', 'pane.moved')


def connect(method, params):
    """A connection with that request sent."""
    herdr = socket.socket(socket.AF_UNIX)
    try:
        herdr.settimeout(2)
        herdr.connect(SOCKET)
        herdr.sendall(json.dumps({'id': 'coh', 'method': method, 'params': params}).encode() + b'\n')
    except BaseException:
        herdr.close()
        raise
    return herdr


def ask(method, params=None):
    """herdr's answer to one request, with its `result` or its `error`."""
    with connect(method, params or {}) as herdr, herdr.makefile('rb') as answer:
        return json.loads(answer.readline())


class Shown:
    """Whether this pane's tab is the one herdr shows, so that a hidden pane can rest. herdr has one
    focus for all screens attached to it: a tab that only a second screen shows counts as hidden, so
    a pane that rests still looks now and then. Where herdr can't tell, the pane is shown."""

    def __init__(self):
        self.now, self.changed = True, threading.Condition()
        self.bell = None  # a pipe: a byte in it has the pane drawn

    def start(self):
        """Follow it from now on. Until then the pane counts as shown."""
        if SOCKET and PANE:
            threading.Thread(target=self.loop, daemon=True).start()

    def loop(self):
        while True:
            try:
                self.follow()
            except Exception:  # herdr restarts, or is too old for this
                self.set(True)
            time.sleep(30)

    def follow(self):
        with connect('events.subscribe', {'subscriptions': [{'type': move} for move in MOVES]}) as herdr:
            while True:
                # The first thing to read is herdr's answer. What an event says doesn't matter: look.
                # And look now and then without one, should herdr ever not tell.
                if select.select([herdr], [], [], 30)[0] and not herdr.recv(65536):
                    raise OSError('herdr is gone')
                self.set(self.look())

    def look(self):
        tab = ask('pane.get', {'pane_id': PANE})['result']['pane']
        space = ask('workspace.get', {'workspace_id': tab['workspace_id']})['result']['workspace']
        return space['focused'] and space['active_tab_id'] == tab['tab_id']

    def set(self, now):
        with self.changed:
            back, self.now = now and not self.now, now
            self.changed.notify_all()
        if back:
            self.ring()

    def ring(self):
        """Have the pane drawn now, hidden or not."""
        if self.bell is not None:
            try:
                os.write(self.bell, b'\0')
            except OSError:  # full: it rings already
                pass

    def rest(self, seconds, hidden):
        """Wait that many seconds, or `hidden` seconds while the pane is hidden. Shown again, it ends at
        once, but never sooner than 5 seconds after it began."""
        start, hid = time.monotonic(), False
        with self.changed:
            while True:
                hid = hid or not self.now
                left = start + (hidden if not self.now else min(5, seconds) if hid else seconds) - time.monotonic()
                if left <= 0:
                    return
                self.changed.wait(left)
