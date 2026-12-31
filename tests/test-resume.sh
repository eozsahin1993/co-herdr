#!/usr/bin/env bash
# heel resume with real processes: a "Claude" here is one of that name, a shell one in a terminal of its own, and what goes on after
# this has ended really does. With real waits too. What it decides, in every case, is checked in dashboard/src/resume/tests/.

# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

prepare() {
  mkdir -p "$HOME/.config/heel" "$HOME/.claude/sessions" "$T/bin"
  echo role >"$HOME/.config/heel/coordinator.md"
  export PATH="$T/bin:$PATH"
  mkfifo "$T/fifo"
}
# claude_process: starts one, with its id in $pid. It ends by itself after 60 seconds.
claude_process() { pid=$( (exec -a claude bash -c 'read -r -t 60 <>"$0"' "$T/fifo" >/dev/null 2>&1 & echo $!) ); }
# pane <id> <workspace> <folder> [<conversation>] [<label>]: a shell there.
pane() {
  jq -nc --arg id "$1" --arg ws "$2" --arg cwd "$3" --arg session "${4:-}" --arg label "${5:-}" \
    '{pane_id: $id, workspace_id: $ws, tab_id: "t", label: $label, cwd: $cwd, runs: "", agent_status: "unknown", rect: {x: 0, y: 0, width: 300, height: 80}}
     + if $session == "" then {} else {agent_session: {agent: "claude", value: $session}} end' >>"$FAKE/panes"
}
# runs_claude <pane> <status> <argument>...: Claude is in front there.
runs_claude() {
  local id=$1 state=$2; shift 2
  claude_process
  jq -c --arg id "$id" --arg status "$state" --argjson pid "$pid" \
    'if .pane_id == $id then . + {agent: "claude", agent_status: $status, pid: $pid, argv: (["claude"] + $ARGS.positional)} else . end' "$FAKE/panes" --args -- "$@" >"$T/panes"
  mv "$T/panes" "$FAKE/panes"
}
# chat <id> <folder> <title>...: a conversation on disk.
chat() {
  local id=$1 folder=$2 title project; shift 2
  project="$HOME/.claude/projects/${folder//[^A-Za-z0-9]/-}"
  mkdir -p "$project"
  for title in "$@"; do jq -nc --arg title "$title" '{type: "custom-title", customTitle: $title}'; done >"$project/$id.jsonl"
  jq -nc --arg cwd "$folder" '{type: "user", cwd: $cwd}' >>"$project/$id.jsonl"
}
# plain: the coordinator web in w1, as herdr brings it back.
plain() {
  prepare
  worktree web-coord
  workspace w1 "$path" web-coord
  pane p1 w1 "$path" c1
  chat c1 "$path" web
  runs_claude p1 idle --resume c1
}
ended() { ! kill -0 "$pid" 2>/dev/null || fail "its Claude still runs"; }
resume() { passes "$root/bin/heel" resume "$@"; }
leaves() { exits 1 "$root/bin/heel" resume "$@"; }
start_of() { grep "^herdr agent start $1 " "$FAKE/calls"; }

a_plain_one_is_ended_and_continued() {
  plain
  # The size of the one it's typed in isn't meant for this one.
  export CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS=120000 CLAUDE_CODE_AUTO_COMPACT_WINDOW=120000
  resume
  ended
  has "web-coord: back, with its conversation, as web on the phone"
  local start settings; start=$(start_of web-coord)
  settings=${start#* --settings }; settings=${settings% --resume c1}
  equals "${start/"$settings"/JSON}" "herdr agent start web-coord --kind claude --pane p1 --timeout 60000 -- --remote-control web --name web --permission-mode auto --append-system-prompt-file $HOME/.config/heel/coordinator.md --settings JSON --resume c1"
  # As light as a new one.
  equals "$(jq -c '[.autoCompactWindow, (.env | del(.TURN_START)), .enableArtifact, (.permissions.deny | length), .skillOverrides["code-review"]]' <<<"$settings")" \
    '[null,{"HEEL_REVIEW_HOOK":"1"},false,6,"name-only"]'
  # And held to its role by the same hook.
  equals "$(jq -r '.hooks.PreToolUse[0].hooks[0].command' <<<"$settings")" "'$root/bin/guard.sh'"
  called "agent prompt web-coord You have just been restarted"; not_called "pane close p1"
  not_called COMPACT; [[ ! -s $FAKE/compact-env ]] || fail "herdr was called with $(cat "$FAKE/compact-env")"
}

# init is still in shell, and this is not: both start it in the same way.
its_options_are_those_of_a_new_start() {
  prepare
  ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"
  "$root/skills/heel-settings/settings.sh" --project app set Permissions manual >/dev/null
  "$root/skills/heel-settings/settings.sh" --project app set "Compact at" 150k >/dev/null
  "$root/skills/heel-settings/settings.sh" --project app set "Message color" theme >/dev/null
  "$root/skills/heel-settings/settings.sh" --project app set "Coordinator model" "opus xhigh" >/dev/null
  passes "$root/bin/heel" init "$repo"
  local coord general
  coord=$(start_of app-coord); general=$(start_of app-general)
  : >"$FAKE/calls"; rm -f "$FAKE/panes"
  workspace w1 "$FAKE/worktrees/app-coord" coordinator
  workspace w2 "$FAKE/worktrees/app-general" general
  pane pNew w1 "$FAKE/worktrees/app-coord" c1
  pane pNew2 w2 "$FAKE/worktrees/app-general" c2
  chat c1 "$FAKE/worktrees/app-coord" app
  chat c2 "$FAKE/worktrees/app-general" app-general
  resume app
  has "as app on the phone, model opus, effort xhigh"
  equals "$(start_of app-coord)" "$coord --resume c1"; called "--model opus --effort xhigh --resume c1"
  equals "$(start_of app-general)" "${general/--pane pNew /--pane pNew2 } --resume c2"
  not_called "agent prompt app-general"
  [[ $(start_of app-coord) == *'"autoCompactWindow":150000'* ]] || fail "it doesn't compact at 150k: $(start_of app-coord)"
  [[ $(start_of app-coord) == *heel-theme* && $(start_of app-general) == *heel-theme* ]] || fail "not both have the color"
  [[ $(start_of app-general) != *autoCompactWindow* ]] || fail "general compacts early too"
  [[ $(start_of app-general) != *enableArtifact* ]] || fail "general goes without too"
}

# --- Typed in the pane that it belongs in ---

# typed_in <pane> [<argument>...]: heel resume as someone types it there: it's in front in that pane for as long as it runs.
typed_in() {
  local pane=$1; shift
  # shellcheck disable=SC2016  # that bash's own
  HERDR_PANE_ID=$pane HERDR_WORKSPACE_ID=w1 python3 -I "$root/tests/terminal.py" -- bash -c '
    jq -c --arg id "$1" --argjson pid "$$" "if .pane_id == \$id then . + {pid: \$pid, argv: [\"bash\", \"heel\"]} else . end" "$FAKE/panes" >"$FAKE/p" && mv "$FAKE/p" "$FAKE/panes"
    exec "${@:2}"' _ "$pane" "$root/bin/heel" resume "$@"
}
# soon_called <text>: by what it left behind, which goes on when it has ended.
soon_called() { local n; for ((n = 0; n < 120; n++)); do if grep -F -- "$1" "$FAKE/calls" >/dev/null; then return; fi; sleep 0.25; done; fail "never called: $1" "calls: $(cat "$FAKE/calls")"; }

# As after /exit in its chat.
typed_in_its_own_pane_it_comes_back_there() {
  prepare
  worktree web-coord; workspace w1 "$path" web-coord; chat c1 "$path" web
  pane p1 w1 "$path"; pane p2 w1 "$path"
  exits 1 typed_in p1; has "the shell in its pane is in another folder: go to $path there"; cd "$path" || exit 1
  # In that one, even though there is another shell.
  passes typed_in p1
  has "web-coord: comes back in this pane in a moment, with its conversation"
  soon_called "agent start web-coord --kind claude --pane p1"; called "--resume c1"; not_called "pane close p1"
  soon_called "agent prompt web-coord You have just been restarted"
}

the_others_come_back_as_before() {
  prepare
  worktree web-general; workspace w2 "$path" web-general; chat c2 "$path" web-general; pane p2 w2 "$path"
  worktree web-coord; workspace w1 "$path" web-coord; chat c1 "$path" web; pane p1 w1 "$path"; cd "$path" || exit 1
  passes typed_in p1
  has "web-general: back, with its conversation"; has "web-coord: comes back in this pane"
  soon_called "agent start web-coord --kind claude --pane p1"
}

what_fails_there_is_said_before_or_in_herdr() {
  prepare
  worktree web-coord; workspace w1 "$path" web-coord; pane p1 w1 "$path"; cd "$path" || exit 1
  exits 1 typed_in p1
  has "heel resume web-coord --fresh"; not_called "agent start"
  echo "no such thing" >"$FAKE/start-errors"
  passes typed_in p1 web --fresh
  has "web-coord: comes back in this pane in a moment"; lacks "conversation"
  soon_called "notification show web-coord isn't back yet"
}

# Beside a coordinator there may be a terminal of the user's own.
a_terminal_beside_it_is_not_its_pane() {
  prepare
  worktree web-coord; workspace w1 "$path" web-coord; chat c1 "$path" web
  pane p1 w1 "$path"; pane p2 w1 "$path" "" terminal
  passes typed_in p2
  has "web-coord: back, with its conversation"; called "agent start web-coord --kind claude --pane p1"
}

# --- In its pane, as its hook has told herdr to ---

# becomes <name> <conversation> [<heel>]: what Claude is started with then, in $args, by the very process that herdr started.
becomes() {
  printf '#!/bin/sh\necho "$$" "$@"\n' >"$T/bin/claude"; chmod +x "$T/bin/claude"
  # shellcheck disable=SC2016  # that bash's own
  run bash -c 'echo $$; exec "$@"' _ "${3:-$root/bin/heel}" resume "$1" --back "$2"
  equals "$status" 0; mark=$(sed -n 1p <<<"$out"); equals "$(tail -1 <<<"$out" | cut -d' ' -f1)" "$mark"; args=$(tail -1 <<<"$out" | cut -d' ' -f2-)
  mark="$HOME/.config/heel/state/back/$mark"; not_called "agent start"
}

herdr_starts_it_once_with_the_options_of_now() {
  local mark args; prepare; worktree web-coord; chat c1 "$path" web; cd "$T" || exit 1
  by_hand "Coordinator model" opus
  becomes web-coord c1; [[ $args == "--remote-control web --name web --permission-mode auto --append-system-prompt-file $HOME/.config/heel/coordinator.md --settings "*" --model opus --resume c1" ]] || fail "$args"
  [[ -e $mark ]] || fail "nothing says that it came back"
  # The hook of that Claude goes by the status, and gives it what goes where errors go.
  settles() { "$root/bin/heel" resume web-coord --settle "${mark##*/}" >"$T/out" 2>"$T/err"; }
  status=0; settles || status=$?; equals "$status" 2; equals "$(cat "$T/out")" ""; out=$(cat "$T/err")
  [[ $out == "You have just been restarted, with this conversation"* ]] || fail "$out"
  settles || fail "it settles twice"; equals "$(cat "$T/out" "$T/err")" ""
  worktree web-general; chat g1 "$path" web-general; becomes web-general g1; [[ $args == "--remote-control web-general --name web-general "*"You are the general session for web,"*" --resume g1" ]] || fail "$args"
  # Then it's as herdr would have started it by itself, and heel resume can do the rest.
  by_hand Resume off; becomes web-general g1; equals "$args" "--resume g1"; [[ ! -e $mark ]] || fail "it counts as back"
  exits 1 "$root/bin/heel" resume web-coord --back c9
  # By these words it knows a pane with nothing else in it.
  equals "$out" "heel: the conversation c9 isn't there any more. To start a new one, run in a terminal: heel resume web-coord --fresh"
}

# As after an update, whose program isn't there yet, and can't be fetched either. The chat comes back all the same.
without_the_program_it_becomes_the_plain_one() {
  local mark args; prepare; worktree web-coord; chat c1 "$path" web
  mkdir "$T/clone"; git -C "$root" ls-files -z --cached --others --exclude-standard | (cd "$root" && while IFS= read -r -d '' file; do [[ ! -e $file ]] || printf '%s\0' "$file"; done | tar -cf - --null -T -) | tar -xf - -C "$T/clone"
  export HEEL_PANES_URL="file://$T/nothing"
  becomes web-coord c1 "$T/clone/bin/heel"; equals "$args" "--resume c1"; [[ ! -e $mark ]] || fail "it counts as back"
  # Any other says why it can't.
  run "$T/clone/bin/heel" resume; [[ $status -ne 0 && -n $out ]] || fail "status $status: $out"
  # herdr's plugin says it where the user sees it, if there is anyone to bring back.
  not_called "notification show"
  exits 1 "$T/clone/bin/heel" resume --after-restart; not_called "notification show"
  workspace w1 "$path" web-coord
  exits 1 "$T/clone/bin/heel" resume --after-restart; called "notification show Coordinators aren't back yet"
}

# --- Where herdr keeps the name ---

# real_shell <pane> [<what is typed>...]: a real one is the shell of that pane, in a terminal of its own, for a minute.
real_shell() {
  python3 -I -c '
import os, pty, select, sys, time
pid, fd = pty.fork()
if pid == 0: os.execvp("bash", ["bash", "--norc", "--noprofile", "-i"])
def saw(what, seconds=15):
    seen, end = b"", time.time() + seconds
    while what not in seen and time.time() < end:
        if select.select([fd], [], [], 0.2)[0]: seen += os.read(fd, 4096)
saw(b"$ ")
for typed in sys.argv[2:]:
    os.write(fd, typed.encode().decode("unicode_escape").encode()); saw(b"$ ", 2)
open(sys.argv[1] + ".new", "w").write(str(pid)); os.rename(sys.argv[1] + ".new", sys.argv[1])
end = time.time() + 60
while time.time() < end and os.path.exists(sys.argv[1]):
    if select.select([fd], [], [], 0.2)[0]: os.read(fd, 4096)
' "$T/shell-$1" "${@:2}" >/dev/null 2>&1 &
  while [[ ! -s $T/shell-$1 ]]; do sleep 0.1; done
  [[ $# -eq 1 || -n $(ps -axo ppid= | awk -v shell="$(cat "$T/shell-$1")" '$1 == shell') ]] || fail "the shell has no job"
  jq -c --arg id "$1" --argjson shell "$(cat "$T/shell-$1")" 'if .pane_id == $id then .shell = $shell else . end' "$FAKE/panes" >"$T/p"; mv "$T/p" "$FAKE/panes"
}
# stuck [<what is typed>...]: herdr leaves the name on the pane where its own claude --resume found no conversation, for as long as
# that is there.
stuck() {
  prepare
  worktree web-general; workspace w1 "$path" web-general; pane w1 w1 "$path" c9; agent w1 web-general unknown
  local prompt="me@mac web-general %" n
  printf '%s\n' "claude --resume c9" "$prompt claude --resume c9" "No conversation found with session ID: c9" "$prompt " >"$FAKE/screen-w1"
  real_shell w1 "$@"
  for ((n = 0; n < 10; n++)); do echo '{"error":{"code":"agent_name_taken"}}'; done >"$FAKE/start-errors"
  # As this machine really says what a shell has started: from /proc on Linux, even without ps, and from ps on a Mac.
  export HEEL_PROC=/proc; [[ ! -r /proc/self/status ]] || touch "$FAKE/no-ps"
  # So the shell of a new pane has to be there too, and has started nothing.
  claude_process; echo "$pid" >"$FAKE/other-shells"
}
a_pane_with_nothing_of_the_users_gives_the_name_back() {
  stuck
  resume web-general --fresh; has "web-general: started with a new conversation"
  called "pane close w1"; called "agent start web-general --kind claude --pane p2"
}
# stays: that pane isn't closed, nor is a second one left there, and it says so.
stays() {
  leaves web-general --fresh
  has "herdr still has its name on pane w1"; has "so it's still open: close it, then run heel resume web-general --fresh"
  not_called "pane close w1"; equals "$(jq -r .pane_id "$FAKE/panes")" w1
}
# herdr only says what is in front, so neither of these shows there.
a_job_in_the_background_keeps_its_pane() { stuck 'sleep 300 &\n'; stays; }
a_stopped_job_keeps_its_pane() { stuck 'sleep 300\n' '\x1a'; stays; }

# --- After a restart of herdr, as its plugin runs it ---

after_a_restart_each_comes_back_by_itself() {
  plain  # herdr says the pane with the focus, which is the coordinator's here
  local first=$pid; worktree web-general; workspace w2 "$path" web-general; pane p2 w2 "$path" c2; chat c2 "$path" web-general; runs_claude p2 idle --resume c2
  passes env HERDR_PANE_ID=p1 "$root/bin/heel" resume --after-restart
  ended; pid=$first; ended
  has "web-coord: back, with its conversation, as web on the phone"; has "web-general: back, with its conversation, as web-general on the phone"
  equals "$(find "$HOME/.config/heel/state" -type f)" ""
}

# herdr starts a pane only when someone looks at it, which can be hours later.
one_that_waits_holds_up_no_other() {
  prepare
  worktree app-coord; workspace w0 "$path" app-coord; agent w0 app-coord unknown
  worktree web-coord; workspace w1 "$path" web-coord; pane p1 w1 "$path" c1; chat c1 "$path" web
  "$root/bin/heel" resume --after-restart >"$T/said" 2>&1 & local waits=$!
  soon_called "agent start web-coord --kind claude --pane p1"
  kill "$waits" 2>/dev/null || fail "it didn't wait for the other one: $(cat "$T/said")"
  wait "$waits" 2>/dev/null || true
  not_called "agent start app-coord"; not_called "notification show"
}

if [[ $# -gt 0 ]]; then for name in "$@"; do check "$name"; done; finish; fi
check a_plain_one_is_ended_and_continued
check its_options_are_those_of_a_new_start
check typed_in_its_own_pane_it_comes_back_there
check the_others_come_back_as_before
check what_fails_there_is_said_before_or_in_herdr
check a_terminal_beside_it_is_not_its_pane
check herdr_starts_it_once_with_the_options_of_now
check without_the_program_it_becomes_the_plain_one
check a_pane_with_nothing_of_the_users_gives_the_name_back
check a_job_in_the_background_keeps_its_pane
check a_stopped_job_keeps_its_pane
check after_a_restart_each_comes_back_by_itself
check one_that_waits_holds_up_no_other
finish
