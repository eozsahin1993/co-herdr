#!/usr/bin/env bash
# skills/heel-kickoff/order.sh through each kind of start: general first in herdr's sidebar, then the coordinator, then the
# topics. What it moves is in dashboard/src/order/tests/ too, in a made-up world.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

coordinator="$root/bin/heel"
order="$root/skills/heel-kickoff/order.sh"

# herdr_moves: herdr's socket. It keeps each request in $FAKE/told and does the move in $FAKE/workspaces.
herdr_moves() { touch "$FAKE/lists-new" "$FAKE/told"; listening; }
role() { mkdir -p "$HOME/.config/heel"; echo role >"$HOME/.config/heel/coordinator.md"; }
other() { workspace "$1" "$T/elsewhere/$1" "${2:-$1}" idle "$T/code/other/.git"; }
ours() { workspace "$1" "$T/worktrees/$1" "${2:-$1}"; }
# sidebar <id>...: the workspaces, in that order.
sidebar() { equals "$(jq -r .workspace_id "$FAKE/workspaces" | xargs)" "$*"; }

init_orders_a_new_project() {
  role; herdr_moves
  other o1
  passes "$coordinator" init "$repo"
  sidebar o1 w-general w-coordinator
}

init_orders_a_project_that_has_worktrees() {
  role; herdr_moves
  other o1; ours a; other o2 coordinator; ours b; other o3
  passes "$coordinator" init "$repo"
  sidebar o1 w-general w-coordinator a o2 b o3
}

without_general_the_coordinator_is_first() {
  role; herdr_moves
  ours a; other o1
  passes "$coordinator" init "$repo" --no-general
  sidebar w-coordinator a o1
}

a_named_coordinator_goes_after_general() {
  role; herdr_moves
  other o1; ours g general; ours a
  passes "$coordinator" web "$repo"
  sidebar o1 g w-web-coord a
}

without_a_repository_general_is_first_too() {
  role; herdr_moves
  mkdir "$T/desk"
  other o1
  passes "$coordinator" init "$T/desk"
  sidebar o1 w-desk-general w-desk-coord
}

a_new_topic_goes_after_them() {
  herdr_moves
  ours a; ours c coordinator; other o1; ours g general
  passes "$root/skills/heel-kickoff/start-lead.sh" fix/x
  sidebar g c a o1 w-fix-x
}

resume_orders_even_what_it_leaves_alone() {
  role; herdr_moves
  other o1; ours a
  worktree app-coord; workspace c "$path" coordinator
  worktree app-general; workspace g "$path" general
  run "$coordinator" resume
  sidebar o1 g c a
}

slash_heel_orders_too() {
  role; herdr_moves
  ours a; other o1
  passes "$root/skills/heel/start.sh"
  sidebar w-general w-coordinator a o1
}

slash_heel_orders_one_it_opens_again() {
  role; herdr_moves
  other o1; ours g general; ours a
  worktree app-coord
  passes "$root/skills/heel/start.sh"
  called "worktree open "
  sidebar o1 g w-coordinator a
}

a_start_goes_on_without_the_order() {
  role
  touch "$FAKE/lists-new"
  ours a
  passes "$coordinator" one "$repo"  # no socket known
  HERDR_SOCKET_PATH="$T/nowhere" passes "$coordinator" two "$repo"
  lacks nowhere; lacks "No such file"
  called "agent prompt two-coord"
  HERDR_SOCKET_PATH="$T/nowhere" passes "$root/skills/heel-kickoff/start-lead.sh" fix/x
  lacks "No such file"
  called "agent start fix-x"
  HERDR_SOCKET_PATH="$T/nowhere" passes "$order" a
  equals "$out" ""
}

# As after a `git pull` that changed the program: it comes in the background, for the next time.
without_the_program_nothing_waits_for_it() {
  local clone="$T/clone"
  mkdir -p "$clone/skills/heel-kickoff" "$clone/dashboard"
  cp "$order" "$clone/skills/heel-kickoff/"; cp "$root/dashboard/binary.sh" "$root/dashboard/sources.sh" "$clone/dashboard/"
  printf '#!/bin/bash\necho "it is fetched"; touch %q; sleep 5\n' "$T/fetched" >"$clone/dashboard/fetch.sh"; chmod +x "$clone/dashboard/fetch.sh"
  SECONDS=0
  passes "$clone/skills/heel-kickoff/order.sh" a 2>/dev/null; lacks "it is fetched"
  (( SECONDS < 4 )) || fail "it waited for it"
  for _ in {1..50}; do [[ ! -e $T/fetched ]] || return 0; sleep 0.1; done
  fail "it isn't fetched"
}

a_wrong_call_prints_the_usage() { exits 2 "$order"; equals "$out" "usage: order.sh <workspace id>"; exits 2 "$order" a b; }

check init_orders_a_new_project
check init_orders_a_project_that_has_worktrees
check without_general_the_coordinator_is_first
check a_named_coordinator_goes_after_general
check without_a_repository_general_is_first_too
check a_new_topic_goes_after_them
check resume_orders_even_what_it_leaves_alone
check slash_heel_orders_too
check slash_heel_orders_one_it_opens_again
check a_start_goes_on_without_the_order
check without_the_program_nothing_waits_for_it
check a_wrong_call_prints_the_usage
finish
