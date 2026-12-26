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
