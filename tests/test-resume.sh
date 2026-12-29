#!/usr/bin/env bash
# bin/resume.sh, through `coh resume`. A "Claude" here is a real process of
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
resume() { passes "$root/bin/coh" resume "$@"; }
leaves() { exits 1 "$root/bin/coh" resume "$@"; }
start_of() { grep "^herdr agent start $1 " "$FAKE/calls"; }

a_plain_one_is_ended_and_continued() {
  plain
  resume
  ended
  has "web-coord: back, with its conversation, as web on the phone"
  local start settings; start=$(start_of web-coord)
  settings=${start#* --settings }; settings=${settings% --resume c1}
  equals "${start/"$settings"/JSON}" "herdr agent start web-coord --kind claude --pane p2 --timeout 60000 -- --remote-control web --name web --permission-mode auto --append-system-prompt-file $HOME/.config/heel/coordinator.md --settings JSON --resume c1"
  # As light as a new one.
  equals "$(jq -c '[.autoCompactWindow, .env, .enableArtifact, (.permissions.deny | length), .skillOverrides["code-review"]]' <<<"$settings")" \
    '[null,{"COH_REVIEW_HOOK":"1"},false,6,"name-only"]'
  # And held to its role by the same hook.
  equals "$(jq -r '.hooks.PreToolUse[0].hooks[0].command' <<<"$settings")" "'$root/bin/guard.sh'"
  called "agent prompt web-coord You have just been restarted"; called "pane close p1"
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
  "$root/skills/coh-settings/settings.sh" --shared set "Coordinator model" opus >/dev/null
  chmod 000 "$HOME/.config/heel/settings.md"
  leaves
  has "web-coord: can't read $HOME/.config/heel/settings.md, so it was left alone"
  untouched
}

its_options_are_those_of_a_new_start() {
  prepare
  ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"
  "$root/skills/coh-settings/settings.sh" --project app set Permissions manual >/dev/null
  "$root/skills/coh-settings/settings.sh" --project app set "Compact at" 150k >/dev/null
  "$root/skills/coh-settings/settings.sh" --project app set "Message color" teal >/dev/null
  "$root/skills/coh-settings/settings.sh" --project app set "Coordinator model" "opus xhigh" >/dev/null
  mkdir -p "$HOME/.claude/themes"; ln -s "$root/themes/co-herdr-teal.json" "$HOME/.claude/themes/"
  passes "$root/bin/coh" init "$repo"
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
  # Each in a pane of its own.
  equals "$(start_of app-coord)" "${coord/--pane pNew /--pane p1 } --resume c1"; called "--model opus --effort xhigh --resume c1"
  equals "$(start_of app-general)" "${general/--pane pNew /--pane p2 } --resume c2"
  not_called "agent prompt app-general"
  [[ $(start_of app-coord) == *'"autoCompactWindow":150000'* ]] || fail "it doesn't compact at 150k: $(start_of app-coord)"
  [[ $(start_of app-coord) == *co-herdr-teal* && $(start_of app-general) == *co-herdr-teal* ]] || fail "not both have the color"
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
  [[ $(start_of web-coord) == *"--pane p3 "*"--resume c1" ]] || fail "$(cat "$FAKE/calls")"
  called "pane close p1"; not_called "pane close p2"
}

two_shells_are_not_guessed_between() {
  prepare
  worktree web-coord
  workspace w1 "$path" web-coord
  pane p1 w1 "$path"; pane p2 w1 "$path"
  chat c1 "$path" web
  leaves
  has "more than one shell"; has "type coh resume in the one you want it in"
  not_called "agent start"
}

no_conversation_starts_nothing_without_fresh() {
  prepare
  worktree web-coord
  workspace w1 "$path" web-coord
  pane p1 w1 "$path"
  leaves
  has "coh resume web-coord --fresh"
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
  [[ $(start_of desk-coord) == *"--resume c1" ]] || fail "$(cat "$FAKE/calls")"
  [[ $(start_of desk-general) == *"--resume c2" ]] || fail "$(cat "$FAKE/calls")"
  called "pane close p1"; called "pane close p2"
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
  : >"$FAKE/panes"; pane p1 w1 "$path" c1; runs_claude p1 idle --resume c1
  echo timeout >"$FAKE/start-errors"
  leaves
  has "didn't come up ready in pane p2"
}

a_missing_role_ends_nothing() {
  plain
  rm "$HOME/.config/heel/coordinator.md"
  leaves
  has "run co-herdr's install.sh again"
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
  has "this runs inside its Claude, which has to end first: type /exit there, then coh resume in the same pane"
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

# typed_in <pane> [<argument>...]: coh resume as someone types it there: it's in front in that pane for as long as it runs.
typed_in() {
  local pane=$1; shift
  HERDR_PANE_ID=$pane HERDR_WORKSPACE_ID=w1 python3 -I "$root/tests/terminal.py" -- bash -c '
    jq -c --arg id "$1" --argjson pid "$$" "if .pane_id == \$id then . + {pid: \$pid, argv: [\"bash\", \"coh\"]} else . end" "$FAKE/panes" >"$FAKE/p" && mv "$FAKE/p" "$FAKE/panes"
    exec "${@:2}"' _ "$pane" "$root/bin/coh" resume "$@"
}
# soon_called <text>: by what it left behind, which goes on when it has ended.
soon_called() { local n; for ((n = 0; n < 60; n++)); do if grep -F -- "$1" "$FAKE/calls" >/dev/null; then return; fi; /bin/sleep 0.25; done; fail "never called: $1" "calls: $(cat "$FAKE/calls")"; }

# As after /exit in its chat.
typed_in_its_own_pane_it_comes_back_there() {
  prepare
  worktree web-coord; workspace w1 "$path" web-coord; chat c1 "$path" web
  pane p1 w1 "$path"; pane p2 w1 "$path"
  exits 1 typed_in p1; has "the shell in its pane is in another folder: go to $path there"; cd "$path" || exit 1
  # In that one, even though there is another shell: a new pane takes its place.
  passes typed_in p1
  has "web-coord: comes back in this pane in a moment, with its conversation"
  soon_called "agent start web-coord --kind claude --pane p3"; called "--resume c1"; called "pane close p1"; not_called "pane close p2"
  soon_called "agent prompt web-coord You have just been restarted"
}

the_others_come_back_as_before() {
  prepare
  worktree web-general; workspace w2 "$path" web-general; chat c2 "$path" web-general; pane p2 w2 "$path"
  worktree web-coord; workspace w1 "$path" web-coord; chat c1 "$path" web; pane p1 w1 "$path"; cd "$path" || exit 1
  passes typed_in p1
  has "web-general: back, with its conversation"; has "web-coord: comes back in this pane"
  soon_called "agent start web-coord --kind claude"; called "pane close p1"
}

what_fails_there_is_said_before_or_in_herdr() {
  prepare
  worktree web-coord; workspace w1 "$path" web-coord; pane p1 w1 "$path"; cd "$path" || exit 1
  exits 1 typed_in p1
  has "coh resume web-coord --fresh"; not_called "agent start"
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
  has "web-coord: back, with its conversation"; called "pane close p1"; not_called "pane close p2"
}

# --- After a restart of herdr, as its plugin runs it ---

after_restart() { passes env HERDR_PANE_ID=p1 "$root/bin/coh" resume --after-restart; }

after_a_restart_each_comes_back_by_itself() {
  plain  # herdr says the pane with the focus, which is the coordinator's here
  after_restart
  ended
  has "web-coord: back, with its conversation, as web on the phone"
  equals "$(ls "$HOME/.config/heel/state")" ""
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
  COH_IN_USE_SECONDS=0 exits 0 "$root/bin/coh" resume --after-restart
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
# herdr leaves it on the pane where its own claude --resume found no conversation, for as long as that pane is there.
a_name_that_an_empty_pane_still_has_is_freed() {
  prepare
  worktree web-general; workspace w1 "$path" web-general; pane w1 w1 "$path"; agent w1 web-general unknown
  name_is_taken 4
  after_restart; has "web-general: started with a new conversation"
  called "pane close w1"; called "agent start web-general --kind claude --pane p1"
  # With something typed there, that pane stays, and the new one goes again.
  : >"$FAKE/calls"; : >"$FAKE/panes"; pane w1 w1 "$path"; typed w1 "make deploy"; name_is_taken 10
  leaves web-general --fresh; has "something seems to be typed in its pane"
  not_called "pane close w1"; called "pane close p1"
  equals "$(grep -c '^herdr pane split' "$FAKE/calls")" 1
}

# typed <pane> <text>: at the prompt of the shell there.
typed() { echo "me@mac $(basename "$path") % $2" >"$FAKE/screen-$1"; }
# herdr types the command that starts Claude, and Enter: in that pane, both would run as one.
text_at_a_prompt_is_never_run() {
  prepare
  worktree web-coord; workspace w1 "$path" web-coord; pane p1 w1 "$path" c1; chat c1 "$path" web
  typed p1 "git push --force origin main:release"
  after_restart
  has "web-coord: back, with its conversation"; has "Something seems to be typed in the pane it had, so that one is still open"
  called "agent start web-coord --kind claude --pane p2"; not_called "--pane p1 --timeout"; not_called "pane close"
}

nor_what_is_typed_while_it_comes_back() {
  prepare
  worktree web-coord; workspace w1 "$path" web-coord; pane p1 w1 "$path"; chat c1 "$path" web; cd "$path" || exit 1
  # In the moment that it looks twice.
  printf '#!/bin/bash\n[[ $1 != 2 ]] || echo "me@mac web-coord %% rm -r build" >"$FAKE/screen-p1"\n' >"$T/bin/sleep"
  passes typed_in p1
  soon_called "agent start web-coord --kind claude --pane p2"; not_called "pane close"
}

# Another time, or another number of an exit status, is no text.
a_clock_in_the_prompt_is_no_text() {
  plain; echo "09:41 me@mac web-coord %" >"$FAKE/screen-p1"; echo "10:05 me@mac web-coord % " >"$FAKE/screen-p2"
  resume; called "pane close p1"; lacks "seems to be typed"
}

without_room_for_a_new_pane_it_ends_nothing() {
  plain; echo 1 >"$FAKE/split-fails"
  leaves; has "herdr opened no new pane for it, so nothing was changed"; untouched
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
  "$root/skills/coh-settings/settings.sh" --project desk set Resume off >/dev/null
  after_restart; has "desk-coord: left as it is, as Resume is off"; not_called "agent start"
  "$root/skills/coh-settings/settings.sh" --project desk set Resume on >/dev/null
  "$root/skills/coh-settings/settings.sh" --project other set Resume off >/dev/null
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
  printf '#!/bin/bash\njq -c ".runs = \\"\\"" "$FAKE/panes" >"$FAKE/p"; mv "$FAKE/p" "$FAKE/panes"\n' >"$T/bin/sleep"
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
  exits 2 "$root/bin/coh" resume web more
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
  called "pane close p1"
}

if [[ $# -gt 0 ]]; then for name in "$@"; do check "$name"; done; finish; fi
check a_plain_one_is_ended_and_continued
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
check a_terminal_beside_it_is_not_its_pane
check after_a_restart_each_comes_back_by_itself
check with_resume_off_the_project_is_left_alone
check text_that_isnt_sent_yet_is_not_lost
check one_that_is_busy_is_waited_for
check a_name_that_an_empty_pane_still_has_is_freed
check text_at_a_prompt_is_never_run
check nor_what_is_typed_while_it_comes_back
check a_clock_in_the_prompt_is_no_text
check without_room_for_a_new_pane_it_ends_nothing
check one_that_the_user_ended_stays_ended
check without_a_repo_the_settings_of_its_own_folder_count
check what_runs_there_for_a_moment_is_waited_for
check a_general_session_nobody_wrote_to_starts_again
check wrong_calls_are_refused
check no_dashboard_pane_is_taken_for_claudes
finish
