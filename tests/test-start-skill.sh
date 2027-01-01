#!/usr/bin/env bash
# skills/heel/start.sh, which /heel runs, with a real git and with heel init. What it decides, in every case, is checked in
# dashboard/src/open/tests/, and what init and resume do themselves in test-init.sh and
# dashboard/tests/program/resume.rs.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

start="$root/skills/heel/start.sh"
prepare() {
  mkdir -p "$HOME/.config/heel" "$T/bin"
  echo role >"$HOME/.config/heel/coordinator.md"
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

without_a_repository_or_a_commit_it_makes_none() {
  prepare
  mkdir "$T/plain"; cd "$T/plain" || exit 1
  exits 1 "$start"
  has "heel --no-repo <name> $T/plain"
  [[ ! -e .git ]] || fail "it made a repository"
  git init -q
  exits 1 "$start"
  has "has no commit yet"
  nothing_started
}

# Not hidden by name-only either: with this, the description is in no session's context.
only_the_user_can_start_it() {
  grep -qx 'disable-model-invocation: true' "$root/skills/heel/SKILL.md" || fail "Claude could start it"
}

check the_first_time_it_sets_the_project_up
check a_running_one_is_only_pointed_to
check its_namesake_in_another_project_is_left_alone
check a_closed_workspace_is_opened_again
check without_a_repository_or_a_commit_it_makes_none
check only_the_user_can_start_it
finish
