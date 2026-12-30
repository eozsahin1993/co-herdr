#!/usr/bin/env bash
# `heel layout`, which runs dashboard/open.sh, with the real git and real processes. What it does with which panes are Rust tests in
# dashboard/src/layout/tests/.
# shellcheck disable=SC2016  # the $names in single quotes are jq's

# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# coordinator_workspace: a coordinator in w1 with its panes.
coordinator_workspace() {
  mkdir -p "$HOME/.config/heel"
  ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"
  export HERDR_WORKSPACE_ID=w1
  worktree web-coord
  workspace w1 "$path" coordinator
  jq -nc '{workspace_id: "w1", pane_id: "claude", agent: "claude", name: "web-coord", agent_status: "idle"}' >>"$FAKE/agents"
  pane claude "" "claude --name web" 0 0 195 80
  pane r report "$program report" 195 0 105 40
  pane u usage "$program usage" 195 40 105 40
}
# pane <id> <name> <what runs in it, or nothing for a shell> <x> <y> <width> <height>
pane() {
  jq -nc --arg id "$1" --arg label "$2" --arg runs "$3" --argjson rect "{\"x\":$4,\"y\":$5,\"width\":$6,\"height\":$7}" --arg cwd "$path" \
    '{pane_id: $id, workspace_id: "w1", tab_id: "w1:t1", label: (if $label == "" then null else $label end), cwd: $cwd, runs: $runs, rect: $rect}' >>"$FAKE/panes"
}
change() { jq -c "$@" "$FAKE/panes" >"$T/panes"; mv "$T/panes" "$FAKE/panes"; }
# closed <id>: the user closed it. a_shell <id>: nothing runs in it any more.
closed() { change --arg id "$1" 'select(.pane_id != $id)'; }
a_shell() { change --arg id "$1" 'if .pane_id == $id then .runs = "" else . end'; }

layout() { : >"$FAKE/calls"; passes "$root/bin/heel" layout "$@"; }
changes() { grep -E '^herdr pane (split|rename|run|swap|close|send|resize)|^herdr (agent|workspace|tab) [^l]' "$FAKE/calls"; }

after_a_restart_of_herdr_what_is_missing_comes_back() {
  coordinator_workspace
  a_shell r; closed u
  layout report
  has "started the report again"; lacks usage
  layout
  has "layout: opened usage"
  equals "$(changes)" "herdr pane split r --direction down --ratio 0.7 --cwd $path --no-focus
herdr pane rename p1 usage
herdr pane run p1 ~/.local/bin/heel usage"
  layout
  has "layout: all panes are there"
  equals "$(changes)" ""
  exits 2 "$root/bin/heel" layout nonsense
  exits 2 "$root/bin/heel" layout report usage
}

# As from another coordinator: herdr's workspace is that of who runs it, and its panes are all there.
in_another_coordinators_folder_it_is_about_that_one() {
  coordinator_workspace
  a_shell r
  local other name
  worktree other-coord; other=$path
  workspace w2 "$other" coordinator
  jq -nc '{workspace_id: "w2", pane_id: "c2", agent: "claude", name: "other-coord", agent_status: "idle"}' >>"$FAKE/agents"
  for name in report usage; do
    jq -nc --arg name "$name" --arg cwd "$other" '{pane_id: "\($name)2", workspace_id: "w2", tab_id: "w2:t1", label: $name, cwd: $cwd,
      runs: "bash /u/.local/bin/heel \($name)", rect: {x: 0, y: 0, width: 9, height: 9}}' >>"$FAKE/panes"
  done
  export HERDR_WORKSPACE_ID=w2
  cd "$other" || exit 1
  layout; has "layout: all panes are there"; lacks "for the coordinator in"; equals "$(changes)" ""
  mkdir -p "$T/worktrees/web-coord/src"; cd "$T/worktrees/web-coord/src" || exit 1
  layout
  has "layout: for the coordinator in $T/worktrees/web-coord (herdr workspace w1)"
  has "started the report again"
  equals "$(changes)" "herdr pane run r ~/.local/bin/heel report"
}

several_at_once_open_nothing_twice() {
  coordinator_workspace
  closed u
  local each pids=()
  for each in 1 2 3 4; do "$root/bin/heel" layout >"$T/said$each" 2>&1 & pids+=($!); done
  for each in "${pids[@]}"; do wait "$each" || fail "$(cat "$T"/said*)"; done
  equals "$(grep -c '^herdr pane split' "$FAKE/calls")" 1
  equals "$(cat "$T"/said* | grep -c "layout: opened usage")" 1
  equals "$(cat "$T"/said* | grep -cE "already at work|all panes are there")" 3
  equals "$(find "$HOME/.config/heel/state" -name "*panes-w1*")" ""
}

check after_a_restart_of_herdr_what_is_missing_comes_back
check in_another_coordinators_folder_it_is_about_that_one
check several_at_once_open_nothing_twice
finish
