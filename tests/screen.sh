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
# two seconds, or $LIVE_SECONDS, after it first draws, and not before it has written that file.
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
        end = end or time.time() + float(os.environ.get('LIVE_SECONDS', 2))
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
NO_PID = 99999999  # more than any computer has: a small one can be anything, in a container even these tests
def result(method, params):
    kind, _, what = method.partition('.')
    if what == 'list':
        return {kind + 's': rows(kind + 's')}
    if method == 'pane.process_info':
        return {'process_info': {'shell_pid': next((pane['shell'] for pane in rows('panes') if pane['pane_id'] == params['pane_id']), NO_PID)}}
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
        asked = json.loads(line)
        method = asked['method']
        looks = method.split('.')[1] in ('list', 'get', 'subscribe', 'process_info')
        with lock:
            with open(here('looked' if looks else 'told'), 'ab') as f:
                f.write(method.encode() + b'\n' if looks else line)
            if not looks:
                sent.append(1)
                if len(sent) == 10:
                    open(here('ten'), 'w').close()
        client.sendall((always or json.dumps({'result': result(method, asked.get('params') or {})})).encode() + b'\n')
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

# clicks <step>...: the report, or what $screen names with its flags, in a terminal of its own that a shell keeps. A
# step is `row <text>` or `number <text>`: a click on the row with that text, or on the #number there.
# `on <text>`: on that text itself. `drag <text>`, `wheel <text>`, `size <columns> <rows>`, `keys
# <characters>`, and `shows <text>`, which waits for it. Then `int`, `term` or `kill` ends it, or `ends`
# waits until it does by itself, and shows its exit status. What the terminal is told to copy goes to $FAKE/copied. Prints what the
# terminal got from then on, and the settings of its input, if they aren't as before.
clicks() {
  python3 -I - "$pane" "${screen:-report}" "$@" <<'PY'
import base64, fcntl, os, pty, re, select, signal, struct, sys, termios, time
pane, screen, steps = sys.argv[1], sys.argv[2], sys.argv[3:]
file = os.path.join(os.environ['FAKE'], 'pid')
pid, tty = pty.fork()
if not pid:
    signal.signal(signal.SIGINT, signal.SIG_DFL)
    os.execvp('bash', ['bash', '-c', 'trap : INT; sh -c "echo \\$\\$ >\\"\\$1\\"; exec \\"\\$2\\" \\$3" - "$1" "$2" "$3"; echo "ended $?"; sleep 1', '-', file, pane, screen])
size = lambda cols, rows: fcntl.ioctl(tty, termios.TIOCSWINSZ, struct.pack('HHHH', rows, cols, 0, 0))
size(113, 22)
before, rows, out, part, everything = termios.tcgetattr(tty), {}, '', b'', ''
def read(seconds):
    global out, part, everything
    end, got = time.time() + seconds, b''
    while time.time() < end:
        if select.select([tty], [], [], 0.05)[0]:
            try:
                got += os.read(tty, 65536)
            except OSError:
                break
    out = got.decode('utf-8', 'replace')
    everything += out
    for text in re.findall(r'\033\]52;c;(.*?)\a', out):
        with open(os.path.join(os.environ['FAKE'], 'copied'), 'a') as f:
            f.write(base64.b64decode(text).decode() + '\n')
    whole, end, part = (part + got).rpartition(b'\033[?2026l')  # a frame can come in two reads
    whole = (whole + end).decode()
    for row, text in re.findall(r'\033\[(\d+);1H(.*?)(?=\033\[\d+;1H|\033\[\?2026l)', whole, re.S):
        rows[int(row)] = re.sub(r'\033\[[0-9;?]*[a-zA-Z]|\033\].*?(\033\\|\a)', '', text)
def find(text):
    end = time.time() + 20
    while time.time() < end:
        for row, line in rows.items():
            if text in line:
                return row, line
        read(0.2)
    sys.exit(f'never shown: {text}: {rows}')
def mouse(button, col, row, end='M'):
    os.write(tty, f'\033[<{button};{col};{row}{end}'.encode())
while steps:
    step = steps.pop(0)
    if step == 'shows':
        find(steps.pop(0))
    elif step in ('row', 'number', 'on', 'drag', 'wheel'):
        text = steps.pop(0)
        row, line = find(text)
        col = line.index('#') + 2 if step == 'number' else line.index(text) + 1 if step == 'on' else 3
        mouse(64 if step == 'wheel' else 0, col, row)
        if step != 'wheel':
            mouse(0, col + (20 if step == 'drag' else 0), row, 'm')
        read(0.6)  # a second click at once would be a double click
    elif step == 'size':
        rows.clear()
        size(int(steps.pop(0)), int(steps.pop(0)))
        read(1)
    elif step == 'keys':
        os.write(tty, steps.pop(0).encode())
        read(0.5)
    else:
        since = len(everything) if step != 'ends' else -300
        if step == 'int':
            os.write(tty, b'\x03')
        elif step != 'ends':
            os.kill(int(open(file).read()), {'term': signal.SIGTERM, 'kill': signal.SIGKILL}[step])
        end = time.time() + 30  # a busy computer takes its time
        while not re.search(r'ended \d+\r\n', everything) and time.time() < end:
            read(0.1)
        out = everything[since:]
        print(repr(out))
        if termios.tcgetattr(tty)[:4] != before[:4]:
            print('the input is not as before')
os.kill(pid, signal.SIGKILL)
PY
}
