#!/usr/bin/env bash
# bin/resume.sh, through `heel resume`. A "Claude" here is a real process of
# that name, so that ending it is checked too.
# shellcheck disable=SC2016  # the $names in single quotes are jq's

# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

prepare() {
  mkdir -p "$HOME/.config/heel" "$HOME/.claude/sessions" "$T/bin"
  echo role >"$HOME/.config/heel/coordinator.md"
  printf '#!/bin/sh\n:\n' >"$T/bin/sleep"; chmod +x "$T/bin/sleep"  # no waiting
  export PATH="$T/bin:$PATH"
  mkfifo "$T/fifo"
}
# claude_process: starts one, with its id in $pid. It ends by itself after 30 seconds.
claude_process() { pid=$( (exec -a claude bash -c 'read -r -t 30 <>"$0"' "$T/fifo" >/dev/null 2>&1 & echo $!) ); }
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
  runs_claude p1 "${1:-idle}" --resume c1
}
alive() { kill -0 "$pid" 2>/dev/null || fail "its Claude was ended"; }
ended() { ! kill -0 "$pid" 2>/dev/null || fail "its Claude still runs"; }
untouched() { alive; not_called "agent start"; not_called "agent prompt"; }
resume() { passes "$root/bin/heel" resume "$@"; }
leaves() { exits 1 "$root/bin/heel" resume "$@"; }
start_of() { grep "^herdr agent start $1 " "$FAKE/calls"; }

one_that_ends_by_itself_meanwhile_is_continued_too() {
  plain
  printf '#!/bin/bash\n! grep -q "^herdr pane split" "$FAKE/calls" || kill -9 %s 2>/dev/null\nexec /bin/sleep "$@"\n' "$pid" >"$T/bin/sleep"; chmod +x "$T/bin/sleep"
  resume; ended; has "web-coord: back, with its conversation"; lacks "didn't end"
}
a_plain_one_is_ended_and_continued() {
  plain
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
}

a_size_in_the_callers_environment_is_not_passed_on() {
  plain
  export CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS=120000 CLAUDE_CODE_AUTO_COMPACT_WINDOW=120000
  resume
  has "web-coord: back"
  called "agent start web-coord "
  not_called autoCompactWindow; not_called COMPACT
  [[ ! -s $FAKE/compact-env ]] || fail "herdr was called with $(cat "$FAKE/compact-env")"
}

a_wrong_size_in_the_settings_file_sets_none() {
  plain
  by_hand "Compact at" 50k
  resume
  has "isn't a number of tokens of 100000 or more: 50k"
  has "web-coord: back"
  called "agent start web-coord "
  not_called autoCompactWindow; not_called COMPACT
}

with_settings_that_cant_be_read_its_left_alone() {
  plain
  "$root/skills/heel-settings/settings.sh" --shared set "Coordinator model" opus >/dev/null
  chmod 000 "$HOME/.config/heel/settings.md"
  leaves
  has "web-coord: can't read $HOME/.config/heel/settings.md, so it was left alone"
  untouched
}

its_options_are_those_of_a_new_start() {
  prepare
  ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"
  "$root/skills/heel-settings/settings.sh" --project app set Permissions manual >/dev/null
  "$root/skills/heel-settings/settings.sh" --project app set "Compact at" 150k >/dev/null
  "$root/skills/heel-settings/settings.sh" --project app set "Message color" teal >/dev/null
  "$root/skills/heel-settings/settings.sh" --project app set "Coordinator model" "opus xhigh" >/dev/null
  mkdir -p "$HOME/.claude/themes"; ln -s "$root/themes/heel-teal.json" "$HOME/.claude/themes/"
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
  [[ $(start_of app-coord) == *heel-teal* && $(start_of app-general) == *heel-teal* ]] || fail "not both have the color"
  [[ $(start_of app-general) != *autoCompactWindow* ]] || fail "general compacts early too"
  [[ $(start_of app-general) != *enableArtifact* ]] || fail "general goes without too"
}

a_complete_one_is_left_alone() {
  plain
  runs_claude p1 idle --remote-control web --append-system-prompt-file role --resume c1
  resume
  has "already complete"
  untouched
}

# tab <workspace> <name>: the tab its panes are in, its first.
tab() {
  jq -nc --arg ws "$1" --arg label "$2" '{workspace_id: $ws, tab_id: ("t-" + $ws), number: 1, label: $label}' >>"$FAKE/tabs"
  jq -c --arg ws "$1" 'if .workspace_id == $ws then .tab_id = "t-" + $ws else . end' "$FAKE/panes" >"$T/panes"
  mv "$T/panes" "$FAKE/panes"
}
tab_names() { equals "$(jq -r .label "$FAKE/tabs" | xargs)" "$*"; }

tabs_without_a_name_get_one() {
  plain; tab w1 1
  worktree web-general
  workspace w2 "$path" general
  pane p2 w2 "$path" c2
  runs_claude p2 idle --remote-control web-general --append-system-prompt text
  tab w2 1
  resume
  has "web-coord: back"
  has "web-general: already complete"
  tab_names coordinator general
}

a_tab_the_user_named_keeps_its_name() {
  plain; tab w1 mine
  resume
  has "web-coord: back"
  tab_names mine
  runs_claude p1 idle --remote-control web --append-system-prompt-file role --resume c1
  resume
  tab_names mine
  not_called "tab rename"
}

a_busy_one_is_left_alone() {
  local now
  plain
  for now in working blocked unknown; do
    runs_claude p1 "$now" --resume c1
    leaves
    has "it's $now, not idle"
    untouched
  done
}

with_claude_gone_the_conversation_is_found() {
  prepare
  worktree web-coord
  workspace w1 "$path" web-coord
  pane p1 w1 "$path"
  pane p2 w1 "$path" "" terminal
  chat old "$path" web
  touch -t 202001010000 "$HOME"/.claude/projects/*/old.jsonl
  chat c1 "$path" web
  chat other "$path" "something else"
  resume web
  [[ $(start_of web-coord) == *"--pane p1 "*"--resume c1" ]] || fail "$(cat "$FAKE/calls")"
  not_called "pane close p1"
}

two_shells_are_not_guessed_between() {
  prepare
  worktree web-coord
  workspace w1 "$path" web-coord
  pane p1 w1 "$path"; pane p2 w1 "$path"
  chat c1 "$path" web
  leaves
  has "more than one shell"; has "type heel resume in the one you want it in"
  not_called "agent start"
}

no_conversation_starts_nothing_without_fresh() {
  prepare
  worktree web-coord
  workspace w1 "$path" web-coord
  pane p1 w1 "$path"
  leaves
  has "heel resume web-coord --fresh"
  not_called "agent start"
  resume web --fresh
  has "started with a new conversation"
  [[ $(start_of web-coord) != *--resume* ]] || fail "it resumed something"
  called "agent prompt web-coord You have just been started"
}

a_conversation_open_elsewhere_is_left_alone() {
  plain
  local first=$pid
  claude_process
  jq -nc --argjson pid "$pid" '{pid: $pid, sessionId: "c1"}' >"$HOME/.claude/sessions/$pid.json"
  leaves
  has "open in another session too"
  pid=$first
  untouched
}

in_place_the_folder_is_shared_and_the_names_tell() {
  prepare
  mkdir "$T/desk"
  jq -nc '{workspace_id: "w1", label: "desk-coord"}, {workspace_id: "w2", label: "desk-general"}' >>"$FAKE/workspaces"
  pane p1 w1 "$T/desk"; pane p2 w2 "$T/desk"
  chat c1 "$T/desk" desk; chat c2 "$T/desk" desk-general
  resume
  [[ $(start_of desk-coord) == *"--pane p1 "*"--resume c1" ]] || fail "$(cat "$FAKE/calls")"
  [[ $(start_of desk-general) == *"--pane p2 "*"--resume c2" ]] || fail "$(cat "$FAKE/calls")"
  lacks "git fetch"
}

a_renamed_conversation_keeps_its_new_name() {
  plain
  chat c1 "$path" web "Web shop"
  resume
  called "--remote-control Web shop --name Web shop"
}

a_slow_herdr_is_tried_again_and_another_error_is_told() {
  plain
  printf 'agent_name_taken\nagent_pane_busy\n' >"$FAKE/start-errors"
  resume
  equals "$(grep -c 'agent start' "$FAKE/calls")" 3
  runs_claude p1 idle --resume c1
  echo timeout >"$FAKE/start-errors"
  leaves
  has "didn't come up ready in pane p1"
}

a_missing_role_ends_nothing() {
  plain
  rm "$HOME/.config/heel/coordinator.md"
  leaves
  has "run Heel's install.sh again"
  untouched
}

another_folder_ends_nothing() {
  plain
  jq -c --arg cwd "$T" '.cwd = $cwd' "$FAKE/panes" >"$T/panes"; mv "$T/panes" "$FAKE/panes"
  leaves
  has "in another folder: go to $path"
  untouched
  rm "$FAKE/panes"
  pane p1 w1 "$path" c2
  chat c2 "$T" web
  runs_claude p1 idle --resume c2
  leaves
  has "belongs to another folder"
  untouched
}

from_its_own_pane_it_ends_nothing() {
  plain
  HERDR_PANE_ID=p1 leaves
  has "this runs inside its Claude, which has to end first: type /exit there, then heel resume in the same pane"
  untouched
  HERDR_PANE_ID=p2 resume
  ended
}

topics_are_not_looked_at() {
  plain
  worktree feat/x
  workspace w2 "$path" feat-x
  pane p9 w2 "$path"
  resume
  not_called "--pane p9"
}

# typed_in <pane> [<argument>...]: heel resume as someone types it there: it's in front in that pane for as long as it runs.
typed_in() {
  local pane=$1; shift
  HERDR_PANE_ID=$pane HERDR_WORKSPACE_ID=w1 python3 -I "$root/tests/terminal.py" -- bash -c '
    jq -c --arg id "$1" --argjson pid "$$" "if .pane_id == \$id then . + {pid: \$pid, argv: [\"bash\", \"heel\"]} else . end" "$FAKE/panes" >"$FAKE/p" && mv "$FAKE/p" "$FAKE/panes"
    exec "${@:2}"' _ "$pane" "$root/bin/heel" resume "$@"
}
# soon_called <text>: by what it left behind, which goes on when it has ended.
soon_called() { local n; for ((n = 0; n < 60; n++)); do if grep -F -- "$1" "$FAKE/calls" >/dev/null; then return; fi; /bin/sleep 0.25; done; fail "never called: $1" "calls: $(cat "$FAKE/calls")"; }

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

# --- In its pane, as its hook has told herdr to ---

# becomes <name> <conversation>: what Claude is started with then, in $out, by the very process that herdr started.
becomes() {
  printf '#!/bin/sh\necho "$$" "$@"\n' >"$T/bin/claude"; chmod +x "$T/bin/claude"
  run bash -c 'echo $$; exec "$@"' _ "$root/bin/heel" resume "$1" --back "$2"
  equals "$status" 0; mark=$(sed -n 1p <<<"$out"); equals "$(tail -1 <<<"$out" | cut -d' ' -f1)" "$mark"; args=$(tail -1 <<<"$out" | cut -d' ' -f2-)
  mark="$HOME/.config/heel/state/back/$mark"; not_called "agent start"
}

herdr_starts_it_once_with_the_options_of_now() {
  local mark args; prepare; worktree web-coord; chat c1 "$path" web; cd "$T" || exit 1
  by_hand "Coordinator model" opus
  becomes web-coord c1; [[ $args == "--remote-control web --name web --permission-mode auto --append-system-prompt-file $HOME/.config/heel/coordinator.md --settings "*" --model opus --resume c1" ]] || fail "$args"
  [[ -e $mark ]] || fail "nothing says that it came back"
  worktree web-general; chat g1 "$path" web-general; becomes web-general g1; [[ $args == "--remote-control web-general --name web-general "*"You are the general session for web,"*" --resume g1" ]] || fail "$args"
}

# Then it's as herdr would have started it by itself, and heel resume can do the rest.
one_that_cant_or_shouldnt_be_complete_becomes_the_plain_one() {
  local mark args value; prepare; worktree web-coord; chat c1 "$path" web
  for value in off maybe; do by_hand Resume "$value"; becomes web-coord c1; equals "$args" "--resume c1"; [[ ! -e $mark ]] || fail "it counts as back"; done
  by_hand Resume on; mv "$HOME/.config/heel/coordinator.md" "$T/role"; becomes web-coord c1; equals "$args" "--resume c1"; mv "$T/role" "$HOME/.config/heel/coordinator.md"
  chmod 000 "$HOME/.config/heel/projects/app.md"; becomes web-coord c1; equals "$args" "--resume c1"; chmod 644 "$HOME/.config/heel/projects/app.md"
  "$root/skills/heel-settings/settings.sh" --project app set Permissions auto >/dev/null; by_hand Permissions yolo; becomes web-coord c1; equals "$args" "--resume c1"
  exits 1 "$root/bin/heel" resume web-coord --back c9; has "the conversation c9 isn't there any more"
}

# --back asks Claude about the effort first, in the same pane.
a_claude_that_only_answers_something_is_left_to_end() {
  plain; runs_claude p1 idle --safe-mode -p "/effort status"
  leaves; has "something else runs in its pane: left alone"; untouched
}

one_with_wrong_permissions_isnt_ended() { plain; by_hand Permissions yolo; leaves; has "Permissions is wrong in its settings: yolo"; untouched; }

# Its hook runs that when it's there.
what_belongs_to_it_comes_once() {
  shell_of_its_own; ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"; cd "$path" || exit 1
  runs_claude p1 idle --remote-control web --append-system-prompt-file role --resume c1
  jq -nc '{workspace_id: "w1", pane_id: "p1", name: "web-coord", agent: "claude", agent_status: "idle"}' >>"$FAKE/agents"
  local back="$HOME/.config/heel/state/back"; export HERDR_PANE_ID=p1 HERDR_WORKSPACE_ID=w1
  passes "$root/bin/heel" resume web-coord --settle 4711; equals "$out" ""; not_called "pane "
  mkdir -p "$back"; : >"$back/4711"; exits 2 "$root/bin/heel" resume web-coord --settle 4711; has "You have just been restarted"; called "pane rename"
  not_called "agent prompt"; : >"$FAKE/calls"; passes "$root/bin/heel" resume web-coord --settle 4711; equals "$out" ""; not_called "pane "
  : >"$back/4711"; passes "$root/bin/heel" resume web-general --settle 4711; equals "$out" ""
}

# Beside a coordinator there may be a terminal of the user's own.
a_terminal_beside_it_is_not_its_pane() {
  prepare
  worktree web-coord; workspace w1 "$path" web-coord; chat c1 "$path" web
  pane p1 w1 "$path"; pane p2 w1 "$path" "" terminal
  passes typed_in p2
  has "web-coord: back, with its conversation"; called "agent start web-coord --kind claude --pane p1"
}

# --- After a restart of herdr, as its plugin runs it ---

after_restart() { passes env HERDR_PANE_ID=p1 "$root/bin/heel" resume --after-restart; }

after_a_restart_each_comes_back_by_itself() {
  plain  # herdr says the pane with the focus, which is the coordinator's here
  after_restart
  ended
  has "web-coord: back, with its conversation, as web on the phone"
  equals "$(ls "$HOME/.config/heel/state")" ""
}

only_a_clear_on_or_no_line_brings_it_back_by_itself() {
  local value
  plain
  for value in no Off maybe "off for now"; do
    by_hand Resume "$value"; : >"$FAKE/calls"
    after_restart
    has "web-coord: left as it is, as Resume is neither on nor off in its settings, but: $value. To bring it back: heel resume"
    called "notification show web-coord isn't back yet"; untouched
  done
  # One that can't be read isn't taken for on either.
  chmod 000 "$HOME/.config/heel/projects/app.md"
  after_restart; has "left as it is, as Resume can't be read in its settings"; untouched
  chmod 644 "$HOME/.config/heel/projects/app.md"
  by_hand Resume on; after_restart; ended; has "web-coord: back"
}
what_is_typed_in_the_report_stays() {
  shell_of_its_own; ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"; echo "❯ {}" >"$FAKE/prompt"
  pane p2 w1 "$path" "" report; pane p3 w1 "$path" "" usage; echo '❯ git commit -m "half a' >"$FAKE/screen-p2"
  after_restart; has "web-coord: back"
  has "something may be typed in the report pane: left alone"; has "started the usage again"
  called "pane run p3 "; not_called "pane run p2"; not_called "send-keys"
}

with_resume_off_the_project_is_left_alone() {
  plain; by_hand Resume off
  after_restart
  has "web-coord: left as it is, as Resume is off"; untouched
  # Typed, it still does it.
  resume; ended
}

# input <text>: what the box of the Claude in p1 holds.
input() { printf 'talk\n%s\n\033[39m❯\302\240%s\n%s\n  auto mode on\n' "────────────────────────" "$1" "────────────────────────" >"$FAKE/screen-p1"; }

text_that_isnt_sent_yet_is_not_lost() {
  plain; input "fix the typo in"
  leaves; has "you typed something there that isn't sent yet"; untouched
  # The plugin gives up after a while, and says so in herdr.
  HEEL_IN_USE_SECONDS=0 exits 0 "$root/bin/heel" resume --after-restart
  untouched; called "notification show web-coord isn't back yet"
  input $'\033[2mTry "fix lint errors"\033[0m'
  resume; ended
}

one_that_is_busy_is_waited_for() {
  plain working
  printf '#!/bin/bash\njq -c ".agent_status = \\"idle\\"" "$FAKE/panes" >"$FAKE/p"; mv "$FAKE/p" "$FAKE/panes"\n' >"$T/bin/sleep"
  after_restart; ended; has "web-coord: back"
}

# name_is_taken <n>: herdr says so that many times.
name_is_taken() { local n; for ((n = 0; n < $1; n++)); do echo '{"error":{"code":"agent_name_taken"}}'; done >"$FAKE/start-errors"; }
# herdrs_own <pane>: what is in one where herdr's own claude --resume found no conversation.
# Or our own, that herdr typed there: herdrs_own <pane> <command> <its answer>
herdrs_own() {
  local prompt typed=${2:-claude --resume c9}; prompt="me@mac $(basename "$path") %"
  printf '%s\n' "$typed" "$prompt $typed" "${3:-No conversation found with session ID: c9}" "$prompt " >"$FAKE/screen-$1"
}
# real_shell <pane> [<what is typed>...]: a real one is the shell of that pane, in a terminal of its own, for half a minute.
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
end = time.time() + 30
while time.time() < end and os.path.exists(sys.argv[1]):
    if select.select([fd], [], [], 0.2)[0]: os.read(fd, 4096)
' "$T/shell-$1" "${@:2}" >/dev/null 2>&1 &
  while [[ ! -s $T/shell-$1 ]]; do /bin/sleep 0.1; done
  [[ $# -eq 1 || -n $(ps -axo ppid= | awk -v shell="$(cat "$T/shell-$1")" '$1 == shell') ]] || fail "the shell has no job"
  jq -c --arg id "$1" --argjson shell "$(cat "$T/shell-$1")" 'if .pane_id == $id then .shell = $shell else . end' "$FAKE/panes" >"$T/p"; mv "$T/p" "$FAKE/panes"
}
# stuck [<what is typed>...]: herdr leaves the name on such a pane for as long as that is there.
stuck() {
  prepare
  worktree web-general; workspace w1 "$path" web-general; pane w1 w1 "$path" c9; agent w1 web-general unknown
  herdrs_own w1; real_shell w1 "$@"; name_is_taken 10
}
a_pane_with_only_herdrs_own_in_it_gives_the_name_back() {
  stuck
  after_restart; has "web-general: started with a new conversation"
  called "pane close w1"; called "agent start web-general --kind claude --pane p2"
}
# As when Claude Code has deleted it, after 30 days: then it isn't there for our own command either.
so_does_one_where_ours_found_no_conversation() {
  stuck; run env HERDR_ENV=1 "$root/bin/heel" resume web-general --back c9; [[ $status != 0 ]] || fail "c9 is there"
  herdrs_own w1 "heel resume web-general --back c9" "$out"
  after_restart; has "web-general: started with a new conversation"
  called "pane close w1"; called "agent start web-general --kind claude --pane p2"
}
# herdr was told by a session from before the name Heel.
and_where_that_was_typed_by_its_old_name() {
  # shellcheck source=bin/old-names.sh
  source "$root/bin/old-names.sh"
  stuck; run env HERDR_ENV=1 "$root/bin/${old_commands[0]}" resume web-general --back c9; [[ $status != 0 ]] || fail "c9 is there"
  herdrs_own w1 "${old_commands[0]} resume web-general --back c9" "$out"
  after_restart; has "web-general: started with a new conversation"; called "pane close w1"
}
# The focus goes to the new pane when the old one closes, without anyone having typed there.
also_when_the_user_looks_at_it_and_the_prompt_isnt_known() {
  stuck; echo "> {}" >"$FAKE/prompt"; change_pane w1 '.focused = true'
  after_restart; has "web-general: started with a new conversation"
  called "pane close w1"; equals "$(jq -r .pane_id "$FAKE/panes")" p2
}
# As with a slow start of the shell that only then draws its whole prompt. It's nobody's text, as nobody was there.
a_new_pane_can_draw_its_prompt_again() {
  plain; echo "> {}" >"$FAKE/prompt"
  echo '{"error":{"code":"agent_start_input_failed","message":"wait for the shell prompt and retry"}}' >"$FAKE/start-errors"
  # Once when Claude has ended, and once when the first start was refused.
  printf '#!/bin/bash\nif grep -q "^herdr agent start" "$FAKE/calls"; then echo "web on main > {}" >"$FAKE/prompt"; elif ! kill -0 %s 2>/dev/null; then echo "web > {}" >"$FAKE/prompt"; fi\n' "$pid" >"$T/bin/sleep"
  resume; ended; beside p1; equals "$(grep -c '^herdr agent start' "$FAKE/calls")" 2
}
# Who only goes there has typed nothing yet.
nor_does_the_focus_alone_stop_it() {
  plain; echo "> {}" >"$FAKE/prompt"
  printf '#!/bin/bash\nkill -0 %s 2>/dev/null || { jq -c ".focused = (.pane_id == \\"p2\\")" "$FAKE/panes" >"$FAKE/p"; mv "$FAKE/p" "$FAKE/panes"; }\n' "$pid" >"$T/bin/sleep"
  resume; ended; beside p1
}
but_text_in_it_does() {
  plain; echo "> {}" >"$FAKE/prompt"; they_type "! kill -0 $pid 2>/dev/null" "rm -r build"
  leaves; has "its Claude has ended, and something may be typed in pane p2 too"; not_called "agent start"
}
# The focus goes there by itself when the old one closes, so who then types and leaves can't be told from the shell.
also_after_the_old_pane_has_closed() {
  stuck; echo "> {}" >"$FAKE/prompt"; change_pane w1 '.focused = true'; name_is_taken 11
  they_type 'grep -q "^herdr pane close w1" "$FAKE/calls"' "ls" false
  leaves web-general --fresh; has "something may be typed in pane p2 too"; called "pane close w1"
  equals "$(grep -c '^herdr agent start' "$FAKE/calls")" 11
}
# That takes a moment longer where the children change at every look. Someone comes and goes just then.
nor_does_that_go_unseen_while_its_children_are_told() {
  plain; echo "> {}" >"$FAKE/prompt"; touch "$FAKE/children-change"
  cat >"$T/bin/sleep" <<'STUB'
#!/bin/bash
[[ $(grep -c "^herdr pane split" "$FAKE/calls") == 2 ]] || exit 0
echo >>"$FAKE/waits"
case $(grep -c "" "$FAKE/waits") in 2) does='.focused = true | .typed = "ls"' ;; 4) does='.focused = false' ;; *) exit 0 ;; esac
jq -c "if .pane_id == \"p3\" then $does else . end" "$FAKE/panes" >"$FAKE/p"; mv "$FAKE/p" "$FAKE/panes"
STUB
  leaves; left_running; equals "$(jq -r 'select(.pane_id == "p3") | .typed' "$FAKE/panes")" ls
}
a_known_prompt_can_change_too() {
  # The one it had shows the whole prompt at once. As the children change, the first new pane stays, and the next one opens early.
  plain; echo "DIR ❯ {}" >"$FAKE/prompt"; echo "web-coord main ❯ " >"$FAKE/screen-p1"; touch "$FAKE/children-change"
  printf '#!/bin/bash\nkill -0 %s 2>/dev/null || echo "DIR main ❯ {}" >"$FAKE/prompt"\n' "$pid" >"$T/bin/sleep"
  resume; ended; beside p1; called "--pane p3 "
}
a_new_pane_that_isnt_needed_is_told() {
  plain; touch "$FAKE/children-change"; echo "agent start timed out" >"$FAKE/start-errors"
  leaves; has "didn't come up ready in pane p1"; has "pane p3, opened for it, stays open, as something may be in it"
}
# herdr may still say so then. Without the new pane, there would be none left.
where_the_name_is_lost_the_new_pane_stays() {
  stuck; name_is_taken 30
  leaves web-general --fresh; has "herdr still has its name, although the pane with it is closed"; has "Pane p2 is open for it: run heel resume web-general --fresh again"
  called "pane close w1"; equals "$(jq -r .pane_id "$FAKE/panes")" p2
}
# stays <what is in the way>: that pane isn't closed, nor is a second one left there, and it says so.
stays() {
  : >"$FAKE/calls"; leaves web-general --fresh
  has "herdr still has its name on pane w1"; has "so it's still open: close it, then run heel resume web-general --fresh"
  not_called "pane close w1"; equals "$(jq -r .pane_id "$FAKE/panes")" w1
}
# greeted [<line>]...: every new shell says something first, as a Mac's own bash does. In the pane w1 stands that, or these lines.
greeted() {
  local says=("" "The default interactive shell is now zsh." "For more details, please visit HT208050.")
  printf '%s\n' "${says[@]}" "me@mac DIR % {}" >"$FAKE/prompt"
  [[ $# -eq 0 ]] || says=("$@")
  { printf '%s\n' "${says[@]}"; tail -n +2 "$FAKE/screen-w1"; } >"$T/s"; cp "$T/s" "$FAKE/screen-w1"
}
what_the_shell_says_first_keeps_no_pane() {
  stuck; greeted
  after_restart; has "web-general: started with a new conversation"
  called "pane close w1"; called "agent start web-general --kind claude --pane p2"
}
other_text_in_that_place_does() { stuck; greeted "" "The default interactive shell is now zsh." "call them back"; stays; }
as_does_more_than_that() { stuck; greeted "" "The default interactive shell is now zsh." "For more details, please visit HT208050." "call them back"; stays; }
# herdr only says what is in front, so neither of these shows there.
a_job_in_the_background_keeps_its_pane() { stuck '/bin/sleep 300 &\n'; stays; }
a_stopped_job_keeps_its_pane() { stuck '/bin/sleep 300\n' '\x1a'; stays; }
anything_else_in_it_keeps_a_pane() {
  stuck
  { echo "me@mac web-general % cat notes"; echo "call them back"; cat "$FAKE/screen-w1"; } >"$T/s"; cp "$T/s" "$FAKE/screen-w1"; stays
  herdrs_own w1; name_is_taken 10; change_pane w1 '.scrollback = 3'; stays
  change_pane w1 'del(.scrollback)'; jq -c '.shell = 99999999' "$FAKE/panes" >"$T/p"; cp "$T/p" "$FAKE/panes"; name_is_taken 10; stays  # a shell that isn't there
}
change_pane() { jq -c --arg id "$1" "if .pane_id == \$id then $2 else . end" "$FAKE/panes" >"$T/p"; mv "$T/p" "$FAKE/panes"; }

a_pane_with_a_conversation_is_never_closed() {
  prepare
  worktree web-coord; workspace w1 "$path" web-coord; pane w1 w1 "$path" c1; agent w1 web-coord unknown; chat c1 "$path" web
  name_is_taken 4
  resume; has "web-coord: back, with its conversation"; called "--pane w1 "; not_called "pane close w1"
}

# typed <pane> <text>: at the prompt of the shell there.
typed() { echo "me@mac $(basename "$path") % $2" >"$FAKE/screen-$1"; }
# beside <pane>: it came back next to that one, which is still as it was.
beside() {
  has "web-coord: back, with its conversation"; has "The pane it had is still open beside it, as something may be typed there"
  called "agent start web-coord --kind claude --pane p"; not_called "--pane $1 --timeout"; not_called "pane close $1"
}
# herdr types the command that starts Claude, and Enter: in that pane, both would run as one.
text_at_a_prompt_is_never_run() {
  prepare
  worktree web-coord; workspace w1 "$path" web-coord; pane p1 w1 "$path" c1; chat c1 "$path" web
  typed p1 "git push --force origin main:release"
  after_restart; beside p1
}

nor_what_is_typed_while_it_comes_back() {
  prepare
  worktree web-coord; workspace w1 "$path" web-coord; pane p1 w1 "$path"; chat c1 "$path" web; cd "$path" || exit 1
  # In the moment that it looks twice.
  printf '#!/bin/bash\n[[ $1 != 2 ]] || echo "me@mac web-coord %% rm -r build" >"$FAKE/screen-p1"\n' >"$T/bin/sleep"
  passes typed_in p1
  soon_called "agent start web-coord --kind claude --pane p2"; not_called "pane close p1"
}

nor_what_is_typed_to_its_claude_meanwhile() {
  plain; input "wait, first"; mv "$FAKE/screen-p1" "$T/typed"
  # In the moment that it learns how a prompt looks here.
  printf '#!/bin/bash\n[[ $1 != 0.25 ]] || cp "$T/typed" "$FAKE/screen-p1"\n' >"$T/bin/sleep"; export T
  leaves; has "you typed something there that isn't sent yet"; untouched
}

# shell_of_its_own: the coordinator web, whose Claude has ended, in p1.
shell_of_its_own() { prepare; worktree web-coord; workspace w1 "$path" web-coord; pane p1 w1 "$path" c1; chat c1 "$path" web; }
a_prompt_can_look_like_anything() {
  shell_of_its_own
  printf '%s\n' "DIR on main" "❯ {}" "-- INSERT -- 10:05" >"$FAKE/prompt"
  # Text above a status line, and then the same prompt without, at another time and after something that took a while.
  printf '%s\n' "web-coord on main" "❯ make deploy" "-- INSERT -- 09:41" >"$FAKE/screen-p1"
  resume; beside p1
  : >"$FAKE/calls"; : >"$FAKE/panes"; pane p1 w1 "$path" c1
  printf '%s\n' "bye" "web-coord on main took 2h" "❯" "-- INSERT -- 09:41" "" "" >"$FAKE/screen-p1"
  resume; called "agent start web-coord --kind claude --pane p1"; lacks "still open"
}
and_have_something_on_the_right() {
  shell_of_its_own; echo "DIR % {}      main 09:41" >"$FAKE/prompt"
  resume; called "agent start web-coord --kind claude --pane p1"; lacks "still open"
  : >"$FAKE/calls"; echo "web-coord % ls   main 09:41" >"$FAKE/screen-p1"; resume; beside p1
}
# Some shells suggest the rest of a line, a moment after what is typed.
the_pane_to_learn_from_closes_again() {
  shell_of_its_own
  # shellcheck disable=SC2016  # for that script
  printf '#!/bin/bash\n[[ $1 == 0.25 ]] || exit 0\njq -c "if .typed == \\"x\\" then .typed = \\"xargs rm\\" else . end" "$FAKE/panes" >"$FAKE/p"; mv "$FAKE/p" "$FAKE/panes"\n' >"$T/bin/sleep"
  resume; called "agent start web-coord --kind claude --pane p1"; called "pane close p2"; lacks "stays open"
  equals "$(jq -r .pane_id "$FAKE/panes")" p1
}
# they_type <once that is so> <text> [<whether they stay there>]: someone types that in the new pane, p2.
they_type() {
  printf '#!/bin/bash\n{ %s; } || exit 0\njq -c "if .pane_id == \\"p2\\" then .focused = %s | .typed = \\"%s\\" else . end" "$FAKE/panes" >"$FAKE/p"; mv "$FAKE/p" "$FAKE/panes"\n' \
    "$1" "${3:-true}" "$2" >"$T/bin/sleep"
}
# used_as_it_opens <which split> <jq filter> [<what is there at the next look>]: someone goes to the pane of that split, and does
# that there, before it has settled.
used_as_it_opens() {
  printf '%s' "$2" >"$T/does"; printf '%s' "${3:-.}" >"$T/then"; rm -f "$T/did"; export T
  printf '#!/bin/bash\n[[ $1 == 0.25 && $(grep -c "^herdr pane split" "$FAKE/calls") == %s ]] || exit 0\n' "$1" >"$T/bin/sleep"
  cat >>"$T/bin/sleep" <<'STUB'
if [[ -e $T/did ]]; then does=$(cat "$T/then"); else does=".focused = true | $(cat "$T/does")"; touch "$T/did"; fi
jq -c "if .pane_id == \"p2\" then $does else . end" "$FAKE/panes" >"$FAKE/p"; mv "$FAKE/p" "$FAKE/panes"
STUB
}
the_pane_to_learn_from_stays_if_someone_uses_it() {
  shell_of_its_own; used_as_it_opens 1 '.runs = "vim notes"'
  resume; has "pane p2, opened to see how an empty prompt looks here, stays open"; not_called "pane close p2"; beside p1
  # Without another program too: what is typed there would be gone with it.
  : >"$FAKE/calls"; : >"$FAKE/panes"; pane p1 w1 "$path" c1; used_as_it_opens 1 '.typed = "xrm -r build"'
  resume; has "pane p2, opened to see how an empty prompt looks here, stays open"; not_called "pane close p2"
}
# In the first second, and then somewhere else again: nothing but the focus tells it from a prompt.
also_if_they_have_left_it_again() {
  shell_of_its_own; used_as_it_opens 1 '.typed = "rm -rf build"' '.focused = false'
  resume; has "pane p2, opened to see how an empty prompt looks here, stays open"; not_called "pane close p2"
  equals "$(jq -r 'select(.pane_id == "p2") | .typed' "$FAKE/panes")" "rm -rf buildx"; beside p1
}
nor_is_anything_typed_behind_text_in_one_they_have_left() {
  # A prompt that can't be learned, so what the new pane shows is all there is to go by.
  shell_of_its_own; echo "> {}" >"$FAKE/prompt"; used_as_it_opens 2 '.typed = "rm -rf build"' '.focused = false'
  leaves; has "something may be typed in pane p2 too, so it wasn't started there"; not_called "agent start"
}
# Some prompts start something of their own, which is there from the beginning. What comes later can be the user's.
a_job_in_the_pane_to_learn_from_keeps_it_open() {
  shell_of_its_own; echo 4700 >"$FAKE/children"
  resume; called "pane close p2"; lacks "stays open"
  : >"$FAKE/calls"; : >"$FAKE/panes"; pane p1 w1 "$path" c1
  # shellcheck disable=SC2016  # for that script
  printf '#!/bin/bash\n[[ $1 != 0.25 ]] || ! grep -q "^herdr pane send-text p2" "$FAKE/calls" || printf "4700\\n4711\\n" >"$FAKE/children"\n' >"$T/bin/sleep"
  resume; has "pane p2, opened to see how an empty prompt looks here, stays open"; not_called "pane close p2"
}
nor_is_anything_typed_behind_text_from_before_it_settled() {
  shell_of_its_own; typed p1 "make deploy"; used_as_it_opens 2 '.typed = "rm -rf build"'
  leaves; has "something may be typed in pane p2 too, so it wasn't started there"
  not_called "agent start"; not_called "pane close p1"; equals "$(grep -c '^herdr pane close' "$FAKE/calls")" 1  # the one to learn from
}
# small_linux: one without ps, as in a container. What runs is only in /proc then: here just the shell that each pane has.
small_linux() {
  touch "$FAKE/no-ps"; mkdir -p "$HEEL_PROC/self"; : >"$HEEL_PROC/self/status"
  runs_there 100 1
}
runs_there() { mkdir -p "$HEEL_PROC/$1"; printf 'Name:\tzsh (a) b\nState:\tS\nPid:\t%s\nPPid:\t%s\n' "$1" "$2" >"$HEEL_PROC/$1/status"; }
without_ps_it_comes_back_too() {
  plain; small_linux
  resume; ended; has "web-coord: back, with its conversation"; lacks "stays open"; lacks "ps: "
  called "agent start web-coord --kind claude --pane p1"; called "pane close p2"
  # And a job is seen there as well.
  : >"$FAKE/calls"; : >"$FAKE/panes"; pane p1 w1 "$path" c1; runs_there 4711 100; mv "$HEEL_PROC/4711" "$T/job"
  # shellcheck disable=SC2016  # for that script
  printf '#!/bin/bash\n[[ $1 != 0.25 || ! -e $T/job ]] || ! grep -q "^herdr pane send-text p2" "$FAKE/calls" || mv "$T/job" "$HEEL_PROC/4711"\n' >"$T/bin/sleep"; export T
  resume; has "pane p2, opened to see how an empty prompt looks here, stays open"; not_called "pane close p2"
}
# As this machine really says it: from /proc on Linux, even without ps, and from ps on a Mac.
the_jobs_of_a_real_shell_are_found() {
  prepare; worktree web-general; pane w1 w1 "$path"; pane w2 w1 "$path"
  real_shell w1; real_shell w2 '/bin/sleep 300 &\n'
  export HEEL_PROC=/proc; [[ ! -r /proc/self/status ]] || touch "$FAKE/no-ps"
  # shellcheck disable=SC2016  # that bash's own arguments
  children() { bash -c 'set -euo pipefail; source "$1/bin/prompt.sh"; children_of "{\"shell_pid\": $2}"' _ "$root" "$1"; }
  passes children "$(cat "$T/shell-w1")"; equals "$out" ""
  passes children "$(cat "$T/shell-w2")"; [[ $out =~ ^[0-9]+\ $ ]] || fail "its job: $out"
  exits 1 children 99999999
  # And which group a process is in: whether heel resume is what runs in front of a pane.
  # shellcheck disable=SC2016
  local script='set -euo pipefail; self=$1/bin/heel; source "$1/bin/resume.sh"; is_this "{\"foreground_process_group_id\": $2}" && ! is_this "{\"foreground_process_group_id\": 1}"'
  passes python3 -I -c 'import os, sys; os.setpgid(0, 0); os.execvp("bash", ["bash", "-c", sys.argv[1], "_", sys.argv[2], str(os.getpid())])' "$script" "$root"
}
# Such as with a prompt that moves, or a machine that is very busy: the second pane would be no better.
where_a_new_pane_never_rests_nothing_ends() {
  plain; echo "a {}" >"$FAKE/prompt"
  # shellcheck disable=SC2016  # for that script
  printf '#!/bin/bash\n[[ $1 == 0.25 ]] || exit 0\nif [[ $(cat "$FAKE/prompt") == a* ]]; then echo "b {}"; else echo "a {}"; fi >"$FAKE/p"; mv "$FAKE/p" "$FAKE/prompt"\n' >"$T/bin/sleep"
  leaves; left_running
}
left_running() { has "no new pane beside its own is surely free for another Claude, so this one was left as it is"; untouched; }
nor_where_a_new_pane_gets_the_focus_by_itself() {
  plain; touch "$FAKE/split-focus"
  leaves; left_running; not_called "pane close"
}
# What its shell has started only matters for closing a pane.
children_that_cant_be_told_stop_no_start() {
  local how
  prepare
  for how in no-ps children-change; do
    worktree "$how-coord"; workspace w1 "$path" "$how-coord"; pane p1 w1 "$path" "c-$how"; chat "c-$how" "$path" "$how"; runs_claude p1 idle --resume "c-$how"; touch "$FAKE/$how"
    resume; has "$how-coord: back, with its conversation"; has "stays open, as something may be in it"
    called "agent start $how-coord --kind claude --pane p1"; not_called "pane close"
    rm "$FAKE/$how"; : >"$FAKE/calls"; : >"$FAKE/panes"; : >"$FAKE/workspaces"
  done
}
# With a prompt that can't be learned, there is a pane for the next one before this one ends.
an_unknown_prompt_has_its_new_pane_first() {
  plain; echo "> {}" >"$FAKE/prompt"
  resume; ended; beside p1; equals "$(jq -r .pane_id "$FAKE/panes" | tr '\n' ' ')" "p1 p2 "
}
# A long line, like the one that starts Claude, needs a shell that is ready.
a_new_pane_gets_the_time_it_needs() {
  shell_of_its_own; typed p1 "make deploy"
  echo '{"error":{"code":"agent_start_input_failed","message":"wait for the shell prompt and retry"}}' >"$FAKE/start-errors"
  resume; beside p1; equals "$(grep -c '^herdr agent start' "$FAKE/calls")" 2
}
nor_is_anything_typed_behind_text_in_that_one() {
  shell_of_its_own; typed p1 "make deploy"; name_is_taken 10
  they_type 'grep -q "^herdr agent start" "$FAKE/calls"' "rm -r build"
  leaves; has "something may be typed in pane p2 too, so it wasn't started there"
  equals "$(grep -c '^herdr agent start' "$FAKE/calls")" 1; not_called "pane close p1"; equals "$(jq -r .pane_id "$FAKE/panes" | tr "\n" " ")" "p1 p2 "
}
one_that_is_scrolled_up_is_not_typed_in() { shell_of_its_own; change_pane p1 '.scrolled = 5'; resume; beside p1; }
nor_one_that_looks_like_a_line_that_goes_on() { shell_of_its_own; echo "> {}" >"$FAKE/prompt"; resume; beside p1; }

# Its Claude has ended by then, so that has to be said, and what is there to do.
a_name_that_herdr_keeps_is_said_so() {
  plain; echo "143 me@mac web-coord %" >"$FAKE/screen-p1"; name_is_taken 10
  leaves; ended; lacks "left alone"
  has "its Claude has ended, and herdr still has its name on pane p1, so it couldn't be started"; has "close it, then run heel resume web-coord again"
  not_called "pane close p1"; equals "$(jq -r .pane_id "$FAKE/panes")" p1
}

without_room_for_a_new_pane_it_ends_nothing() {
  plain; echo 1 >"$FAKE/split-fails"
  leaves; has "herdr opened no new pane beside its own, so nothing was changed"; untouched
}

one_that_the_user_ended_stays_ended() {
  prepare
  worktree web-coord; workspace w1 "$path" web-coord; pane p1 w1 "$path"; chat c1 "$path" web
  after_restart
  has "web-coord: left as it is, as it had ended before"; not_called "agent start"; not_called "notification show"
  # Typed, it still does it.
  resume; has "web-coord: back"
}

# Without a repo, other panes there can be in other projects.
without_a_repo_the_settings_of_its_own_folder_count() {
  prepare
  mkdir "$T/desk" "$T/other"
  jq -nc '{workspace_id: "w1", label: "desk-coord"}' >>"$FAKE/workspaces"
  pane p1 w1 "$T/other" "" notes; pane p2 w1 "$T/desk" c1; chat c1 "$T/desk" desk
  "$root/skills/heel-settings/settings.sh" --project desk set Resume off >/dev/null
  after_restart; has "desk-coord: left as it is, as Resume is off"; not_called "agent start"
  "$root/skills/heel-settings/settings.sh" --project desk set Resume on >/dev/null
  "$root/skills/heel-settings/settings.sh" --project other set Resume off >/dev/null
  after_restart; has "desk-coord: back, with its conversation"
}

# As herdr's own claude --resume, which ends by itself where there is no conversation yet.
what_runs_there_for_a_moment_is_waited_for() {
  prepare
  worktree web-general; workspace w1 "$path" web-general; pane w1 w1 "$path"; agent w1 web-general unknown
  worktree web-coord; workspace w2 "$path" web-coord; pane p2 w2 "$path" c1; chat c1 "$path" web
  jq -c '.runs = "something"' "$FAKE/panes" >"$T/p"; cp "$T/p" "$FAKE/panes"
  # Typed, it doesn't wait.
  leaves; has "web-coord: something else runs in its pane: left alone"; has "web-general: something else runs in its pane: left alone"
  printf '#!/bin/bash\nherdr pane run w1 ""; herdr pane run p2 ""\n' >"$T/bin/sleep"
  after_restart; has "web-general: started with a new conversation"; has "web-coord: back, with its conversation"; not_called "notification show"
}

a_general_session_nobody_wrote_to_starts_again() {
  prepare
  worktree web-general; workspace w1 "$path" web-general; pane w1 w1 "$path"; agent w1 web-general unknown
  after_restart
  has "web-general: started with a new conversation"
  # A coordinator without its conversation is for the user to decide.
  worktree app-coord; workspace w2 "$path" app-coord; pane w2 w2 "$path"; agent w2 app-coord unknown
  after_restart; has "app-coord: its conversation can't be found"; not_called "agent start app-coord"
}

wrong_calls_are_refused() {
  prepare
  exits 2 "$root/bin/heel" resume web more
  leaves --fresh
  has "--fresh needs a name"
  leaves nobody
  has "no coordinator or general session named nobody"
  HERDR_ENV="" leaves
  has "in a terminal inside herdr"
}

no_dashboard_pane_is_taken_for_claudes() {
  plain
  jq -c 'del(.agent, .agent_session, .pid, .argv)' "$FAKE/panes" >"$T/panes"; mv "$T/panes" "$FAKE/panes"
  local name
  # shellcheck source=dashboard/workspace.sh
  source "$root/dashboard/workspace.sh"
  for name in $beside_it; do pane "at-$name" w1 "$path" "" "$name"; done
  resume
  called "agent start web-coord --kind claude --pane p1 "
}

if [[ $# -gt 0 ]]; then for name in "$@"; do check "$name"; done; finish; fi
check a_plain_one_is_ended_and_continued
check one_that_ends_by_itself_meanwhile_is_continued_too
check a_size_in_the_callers_environment_is_not_passed_on
check a_wrong_size_in_the_settings_file_sets_none
check with_settings_that_cant_be_read_its_left_alone
check its_options_are_those_of_a_new_start
check a_complete_one_is_left_alone
check tabs_without_a_name_get_one
check a_tab_the_user_named_keeps_its_name
check a_busy_one_is_left_alone
check with_claude_gone_the_conversation_is_found
check two_shells_are_not_guessed_between
check no_conversation_starts_nothing_without_fresh
check a_conversation_open_elsewhere_is_left_alone
check in_place_the_folder_is_shared_and_the_names_tell
check a_renamed_conversation_keeps_its_new_name
check a_slow_herdr_is_tried_again_and_another_error_is_told
check a_missing_role_ends_nothing
check another_folder_ends_nothing
check from_its_own_pane_it_ends_nothing
check topics_are_not_looked_at
check typed_in_its_own_pane_it_comes_back_there
check the_others_come_back_as_before
check what_fails_there_is_said_before_or_in_herdr
check herdr_starts_it_once_with_the_options_of_now
check one_that_cant_or_shouldnt_be_complete_becomes_the_plain_one
check a_claude_that_only_answers_something_is_left_to_end
check one_with_wrong_permissions_isnt_ended
check what_belongs_to_it_comes_once
check a_terminal_beside_it_is_not_its_pane
check after_a_restart_each_comes_back_by_itself
check only_a_clear_on_or_no_line_brings_it_back_by_itself
check what_is_typed_in_the_report_stays
check with_resume_off_the_project_is_left_alone
check text_that_isnt_sent_yet_is_not_lost
check one_that_is_busy_is_waited_for
check a_pane_with_only_herdrs_own_in_it_gives_the_name_back
check what_the_shell_says_first_keeps_no_pane
check other_text_in_that_place_does
check as_does_more_than_that
check so_does_one_where_ours_found_no_conversation
check and_where_that_was_typed_by_its_old_name
check also_when_the_user_looks_at_it_and_the_prompt_isnt_known
check a_new_pane_can_draw_its_prompt_again
check nor_does_the_focus_alone_stop_it
check but_text_in_it_does
check also_after_the_old_pane_has_closed
check nor_does_that_go_unseen_while_its_children_are_told
check a_known_prompt_can_change_too
check a_new_pane_that_isnt_needed_is_told
check where_the_name_is_lost_the_new_pane_stays
check a_job_in_the_background_keeps_its_pane
check a_stopped_job_keeps_its_pane
check anything_else_in_it_keeps_a_pane
check a_pane_with_a_conversation_is_never_closed
check text_at_a_prompt_is_never_run
check nor_what_is_typed_while_it_comes_back
check nor_what_is_typed_to_its_claude_meanwhile
check a_prompt_can_look_like_anything
check and_have_something_on_the_right
check the_pane_to_learn_from_closes_again
check the_pane_to_learn_from_stays_if_someone_uses_it
check also_if_they_have_left_it_again
check nor_is_anything_typed_behind_text_in_one_they_have_left
check a_job_in_the_pane_to_learn_from_keeps_it_open
check nor_is_anything_typed_behind_text_from_before_it_settled
check without_ps_it_comes_back_too
check the_jobs_of_a_real_shell_are_found
check where_a_new_pane_never_rests_nothing_ends
check nor_where_a_new_pane_gets_the_focus_by_itself
check children_that_cant_be_told_stop_no_start
check an_unknown_prompt_has_its_new_pane_first
check a_new_pane_gets_the_time_it_needs
check nor_is_anything_typed_behind_text_in_that_one
check one_that_is_scrolled_up_is_not_typed_in
check nor_one_that_looks_like_a_line_that_goes_on
check a_name_that_herdr_keeps_is_said_so
check without_room_for_a_new_pane_it_ends_nothing
check one_that_the_user_ended_stays_ended
check without_a_repo_the_settings_of_its_own_folder_count
check what_runs_there_for_a_moment_is_waited_for
check a_general_session_nobody_wrote_to_starts_again
check wrong_calls_are_refused
check no_dashboard_pane_is_taken_for_claudes
finish
