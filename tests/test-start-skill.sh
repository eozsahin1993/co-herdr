#!/usr/bin/env bash
# skills/coh/start.sh, which /coh runs. What init and resume do
# themselves is checked in test-coordinator.sh and test-resume.sh.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

start="$root/skills/coh/start.sh"
prepare() {
  mkdir -p "$HOME/.config/co-herdr" "$T/bin"
  echo role >"$HOME/.config/co-herdr/coordinator.md"
  printf '#!/bin/sh\n:\n' >"$T/bin/sleep"; chmod +x "$T/bin/sleep"  # no waiting
  export PATH="$T/bin:$PATH"
}
nothing_started() { not_called " create "; not_called "worktree open"; not_called "agent start"; }
# running <workspace> <folder>: a complete coordinator there. The test itself is the process.
running() {
  jq -nc --arg ws "$1" --arg cwd "$2" --argjson pid "$$" '{pane_id: ("p-" + $ws), workspace_id: $ws, cwd: $cwd, runs: "", agent: "claude",
    pid: $pid, argv: ["claude", "--remote-control", "x", "--append-system-prompt-file", "role"]}' >>"$FAKE/panes"
}
# chat <folder> <title>: a conversation on disk, c1.
chat() {
  local project="$HOME/.claude/projects/${1//[^A-Za-z0-9]/-}"
  mkdir -p "$project"
  jq -nc --arg cwd "$1" --arg title "$2" '{type: "custom-title", customTitle: $title}, {type: "user", cwd: $cwd}' >"$project/c1.jsonl"
}

the_first_time_it_sets_the_project_up() {
  prepare
  passes "$start"
  called "agent start app-coord "
  called "agent start app-general "
  has "coordinator app (app-coord in herdr): workspace wNew"
}

a_running_one_is_only_pointed_to() {
  prepare
  worktree app-coord
  workspace w1 "$path" coordinator; running w1 "$path"
  passes "$start"
  has "already complete"
  has "app-coord runs in herdr workspace coordinator (w1), and is app on the phone"
  nothing_started
}

it_finds_one_with_another_name_from_a_topics_worktree() {
  prepare
  worktree web-coord
  workspace w1 "$path" web-coord; running w1 "$path"
  worktree feat/x
  cd "$path" || exit 1
  passes "$start"
  has "web-coord runs in herdr workspace web-coord (w1)"
  nothing_started
}

one_in_the_folder_itself_counts() {
  prepare
  workspace w1 "$repo" desk-coord
  jq -c '.worktree.is_linked_worktree = false' "$FAKE/workspaces" >"$T/ws"; mv "$T/ws" "$FAKE/workspaces"
  running w1 "$repo"
  passes "$start"
  has "desk-coord runs in herdr workspace desk-coord (w1)"
  nothing_started
  # And in a folder without a repository.
  mkdir "$T/desk"; cd "$T/desk" || exit 1
  jq -nc '{workspace_id: "w2", label: "notes-coord"}' >>"$FAKE/workspaces"; running w2 "$T/desk"
  passes "$start"
  has "notes-coord runs in"
  lacks "desk-coord"
  nothing_started
}

# As in a clone of this repo in its old folder, herdr-coord: its own workspace is labeled like a coordinator's.
a_repo_named_coord_isnt_taken_for_a_coordinator() {
  prepare
  git clone -q "$T/origin.git" "$T/code/my-coord"; cd "$T/code/my-coord" || exit 1
  jq -nc --arg path "$PWD" '{workspace_id: "w1", label: "my-coord", worktree: {is_linked_worktree: false, repo_key: ($path + "/.git"), checkout_path: $path}}' >>"$FAKE/workspaces"
  jq -nc --arg cwd "$PWD" '{pane_id: "p1", workspace_id: "w1", cwd: $cwd, runs: ""}' >"$FAKE/panes"
  passes "$start"
  called "agent start my-coord-coord "
  lacks "my-coord: "
}

another_projects_coordinator_doesnt_count() {
  prepare
  workspace w1 "$T/other" coordinator idle "$T/other/.git"; running w1 "$T/other"
  passes "$start"
  called "agent start app-coord "
}

# Two repos in folders of the same name: both coordinators are app-coord.
its_namesake_in_another_project_is_left_alone() {
  prepare
  worktree app-coord
  workspace w1 "$path" coordinator; running w1 "$path"
  git clone -q "$T/origin.git" "$T/other/app"
  git -C "$T/other/app" worktree add -q -b app-coord "$T/other/wt" origin/main
  workspace w2 "$T/other/wt" coordinator idle "$T/other/app/.git"
  jq -nc --arg cwd "$T/other/wt" '{pane_id: "p2", workspace_id: "w2", cwd: $cwd, runs: ""}' >>"$FAKE/panes"
  chat "$T/other/wt" app
  passes "$start"
  has "coordinator (w1)"
  nothing_started
}

one_without_its_claude_is_resumed() {
  prepare
  worktree app-coord
  workspace w1 "$path" coordinator
  jq -nc --arg cwd "$path" '{pane_id: "p1", workspace_id: "w1", cwd: $cwd, runs: ""}' >"$FAKE/panes"
  chat "$path" app
  passes "$start"
  called "--resume c1"
  has "app-coord runs in"
  not_called " create "
}

one_that_cant_be_resumed_isnt_called_running() {
  prepare
  worktree app-coord
  workspace w1 "$path" coordinator
  jq -nc --arg cwd "$path" '{pane_id: "p1", workspace_id: "w1", cwd: $cwd, runs: ""}' >"$FAKE/panes"
  exits 1 "$start"
  has "coh resume app-coord --fresh"
  lacks "runs in herdr"
  nothing_started
}

a_closed_workspace_is_opened_again() {
  prepare
  worktree app-coord
  chat "$path" app
  export CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS=120000 CLAUDE_CODE_AUTO_COMPACT_WINDOW=120000
  passes "$start"
  called "worktree open --cwd $repo --branch app-coord --label coordinator --no-focus"
  [[ ! -s $FAKE/compact-env ]] || fail "herdr was called with $(cat "$FAKE/compact-env")"
  called "--resume c1"
  called "tab rename wNew:t1 coordinator"
  has "app-coord runs in herdr workspace coordinator (w-coordinator)"
  not_called " create "
}

a_closed_one_without_its_conversation_starts_anew() {
  prepare
  worktree app-coord
  passes "$start"
  called "agent start app-coord "
  not_called "--resume"
}

with_several_closed_it_asks_which() {
  prepare
  worktree app-coord; worktree web-coord
  exits 1 "$start"
  has "--branch app-coord "
  has "coh resume web-coord --fresh"
  nothing_started
}

outside_herdr_it_says_what_to_do() {
  prepare
  HERDR_ENV="" exits 1 "$start"
  has "Open the project in herdr"
  equals "$(cat "$FAKE/calls")" ""
}

without_a_repository_or_a_commit_it_makes_none() {
  prepare
  mkdir "$T/plain"; cd "$T/plain" || exit 1
  exits 1 "$start"
  has "coh --no-repo <name> $T/plain"
  [[ ! -e .git ]] || fail "it made a repository"
  git init -q
  exits 1 "$start"
  has "has no commit yet"
  nothing_started
}

# Not hidden by name-only either: with this, the description is in no session's context.
only_the_user_can_start_it() {
  grep -qx 'disable-model-invocation: true' "$root/skills/coh/SKILL.md" || fail "Claude could start it"
}

check the_first_time_it_sets_the_project_up
check a_running_one_is_only_pointed_to
check it_finds_one_with_another_name_from_a_topics_worktree
check one_in_the_folder_itself_counts
check a_repo_named_coord_isnt_taken_for_a_coordinator
check another_projects_coordinator_doesnt_count
check its_namesake_in_another_project_is_left_alone
check one_without_its_claude_is_resumed
check one_that_cant_be_resumed_isnt_called_running
check a_closed_workspace_is_opened_again
check a_closed_one_without_its_conversation_starts_anew
check with_several_closed_it_asks_which
check outside_herdr_it_says_what_to_do
check without_a_repository_or_a_commit_it_makes_none
check only_the_user_can_start_it
finish
