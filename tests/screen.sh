# shellcheck shell=bash disable=SC2154
# Shared by test-report.sh and test-usage.sh, on top of lib.sh, which sets
# root and out.

pane="$root/dashboard/pane.sh"
# row <text>: the first line of the output with it.
row() { grep -F -m1 -- "$1" <<<"$out"; }
# in_order <text>...: the output has them in this order.
in_order() {
  local rest=$out text
  for text in "$@"; do
    [[ $rest == *"$text"* ]] || fail "not there, or out of order: $text" "output: $out"
    rest=${rest#*"$text"}
  done
}

# live <screen> [<file>] [<flag>]: the real loop, in a terminal of its own, ended by a signal
# two seconds after it first draws, and not before it has written that file.
live() {
  python3 -I - "${2:-}" "$pane" "$1" "${@:3}" <<'PY'
import fcntl, os, pty, select, signal, struct, sys, termios, time
pid, tty = pty.fork()
if not pid:
    os.execv(sys.argv[2], sys.argv[2:])
fcntl.ioctl(tty, termios.TIOCSWINSZ, struct.pack('HHHH', 22, 113, 0, 0))
file, give_up = sys.argv[1], time.time() + 30
end, out, sent = None, b'', False
while True:
    if select.select([tty], [], [], 0.1)[0]:
        try:
            data = os.read(tty, 65536)
        except OSError:
            break
        if not data:
            break
        out += data
        end = end or time.time() + 2
    ready = end and time.time() > end and (not file or os.path.exists(file))
    if (ready or time.time() > give_up) and not sent:
        os.kill(pid, signal.SIGTERM); sent = True
sys.stdout.buffer.write(out)
sys.exit(os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1]) if hasattr(os, 'waitstatus_to_exitcode') else 0)
PY
}

# herdr_socket [<answer>]: herdr's socket. It writes what is sent for the sidebar to $FAKE/told, and
# what is asked to $FAKE/looked, and answers from the files of the fake herdr, or always with
# <answer>. $FAKE/ten is there once ten were sent. The pane is shown unless $FAKE/hidden exists.
herdr_socket() {
  export HERDR_SOCKET_PATH="$T/s" HERDR_PANE_ID=here:p1
  python3 -I - "$T/s" "$FAKE" "${1:-}" <<'PY' &
import json, os, socket, sys, threading, time
at, fake, always = sys.argv[1:]
server = socket.socket(socket.AF_UNIX)
server.bind(at)
server.listen(20)
here = lambda name: os.path.join(fake, name)
sent, lock = [], threading.Lock()
def rows(name):
    try:
        with open(here(name)) as f:
            return [json.loads(line) for line in f if line.strip()]
    except OSError:
        return []
def result(method):
    kind, _, what = method.partition('.')
    if what == 'list':
        return {kind + 's': rows(kind + 's')}
    if method == 'pane.get':
        return {'pane': {'workspace_id': 'here', 'tab_id': 'here:t1'}}
    if method == 'workspace.get':
        return {'workspace': {'focused': not os.path.exists(here('hidden')), 'active_tab_id': 'here:t1'}}
    return {}
def serve(client):
    with client:
        line = client.makefile('rb').readline()
        if not line:
            return
        method = json.loads(line)['method']
        looks = method.split('.')[1] in ('list', 'get', 'subscribe')
        with lock:
            with open(here('looked' if looks else 'told'), 'ab') as f:
                f.write(method.encode() + b'\n' if looks else line)
            if not looks:
                sent.append(1)
                if len(sent) == 10:
                    open(here('ten'), 'w').close()
        client.sendall((always or json.dumps({'result': result(method)})).encode() + b'\n')
        hidden = os.path.exists(here('hidden'))
        while method == 'events.subscribe' and not always:
            time.sleep(0.05)
            if os.path.exists(here('hidden')) != hidden:
                hidden = not hidden
                client.sendall(b'{"event": "tab_focused"}\n')
def quietly(client):
    try:
        serve(client)
    except OSError:
        pass
while True:
    threading.Thread(target=quietly, args=(server.accept()[0],), daemon=True).start()
PY
  socket_pid=$!
  disown   # so bash doesn't report its end
  trap 'kill "$socket_pid"; rm -rf "$T"' EXIT
  while [[ ! -S $T/s ]]; do sleep 0.1; done
}

# topic <workspace> <branch> <status>
topic() {
  worktree "$2"; workspace "$1" "$path" "${2//\//-}"
  jq -nc --arg ws "$1" '{workspace_id: $ws, tab_id: "\($ws):t1", number: 1}' >>"$FAKE/tabs"
  jq -nc --arg ws "$1" --arg name "${2//\//-}" --arg status "$3" \
    '{workspace_id: $ws, tab_id: "\($ws):t1", pane_id: "\($ws):p1", name: $name, agent_status: $status}' >>"$FAKE/agents"
}

animations_are() { "$root/skills/coh-settings/settings.sh" --project app set Animations "$1" >/dev/null; }
# redraws: how often the screen changed, in what `live` gave.
redraws() { grep -oF $'\033[?2026h' <<<"$out" | wc -l | tr -d ' '; }
