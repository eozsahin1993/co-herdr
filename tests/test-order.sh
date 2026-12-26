#!/usr/bin/env bash
# skills/kickoff/order.sh, by itself and through each kind of start: general first in
# herdr's sidebar, then the coordinator, then the workers.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

coordinator="$root/bin/coordinator"
order="$root/skills/kickoff/order.sh"

# herdr_moves: herdr's socket. It keeps each request in $FAKE/told and does the move in $FAKE/workspaces.
herdr_moves() {
  export HERDR_SOCKET_PATH="$T/s"
  touch "$FAKE/lists-new" "$FAKE/told"
  python3 -I - "$T/s" "$FAKE" <<'PY' &
import json, socket, sys
server = socket.socket(socket.AF_UNIX)
server.bind(sys.argv[1])
server.listen(20)
while True:
    client, _ = server.accept()
    with client:
        line = client.makefile('r').readline()
        with open(sys.argv[2] + '/told', 'a') as told:
            told.write(line)
        ask = json.loads(line)
        assert ask['method'] == 'workspace.move_block'
        ids, before = ask['params']['workspace_ids'], ask['params'].get('before_workspace_id')
        with open(sys.argv[2] + '/workspaces') as file:
            spaces = [json.loads(line) for line in file]
        rest = [s for s in spaces if s['workspace_id'] not in ids]
        at = [s['workspace_id'] for s in rest].index(before) if before else len(rest)
        rest[at:at] = [s for i in ids for s in spaces if s['workspace_id'] == i]
        with open(sys.argv[2] + '/workspaces', 'w') as file:
            file.writelines(json.dumps(s) + '\n' for s in rest)
        client.sendall(b'{}\n')
PY
  socket_pid=$!
  disown   # so bash doesn't report its end
  trap 'kill "$socket_pid"; rm -rf "$T"' EXIT
  while [[ ! -S $T/s ]]; do sleep 0.1; done
}
role() { mkdir -p "$HOME/.claude/herdr-coord"; echo role >"$HOME/.claude/herdr-coord/coordinator.md"; }
other() { workspace "$1" "$T/elsewhere/$1" "${2:-$1}" idle "$T/code/other/.git"; }
ours() { workspace "$1" "$T/worktrees/$1" "${2:-$1}"; }
# sidebar <id>...: the workspaces, in that order.
sidebar() { equals "$(jq -r .workspace_id "$FAKE/workspaces" | xargs)" "$*"; }
moves() { equals "$(wc -l <"$FAKE/told" | xargs)" "$1"; }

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

a_new_worker_goes_after_them() {
  herdr_moves
  ours a; ours c coordinator; other o1; ours g general
  passes "$root/skills/kickoff/start-worker.sh" fix/x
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

slash_coordinator_orders_too() {
  role; herdr_moves
  ours a; other o1
  passes "$root/skills/coordinator/start.sh"
  sidebar w-general w-coordinator a o1
}

slash_coordinator_orders_one_it_opens_again() {
  role; herdr_moves
  other o1; ours g general; ours a
  worktree app-coord
  passes "$root/skills/coordinator/start.sh"
  called "worktree open "
  sidebar o1 g w-coordinator a
}

what_is_in_order_is_not_moved() {
  herdr_moves
  other o1; ours g general; other o2; ours c coordinator; ours a
  passes "$order" a
  moves 0
  # Neither for a workspace that is no project's, or isn't there.
  jq -nc '{workspace_id: "plain", label: "notes"}' >>"$FAKE/workspaces"
  passes "$order" plain
  passes "$order" gone
  moves 0
}

only_two_out_of_order_stay_where_they_are() {
  herdr_moves
  other o1; ours c coordinator; ours g general; other o2
  passes "$order" c
  sidebar o1 g c o2
}

a_topic_named_general_is_a_worker() {
  herdr_moves
  ours a; ours d docs-foo-general; ours c coordinator
  passes "$order" d
  sidebar c a d
}

# As in herdr-coord itself: the main checkout's label ends like a coordinator's.
a_repo_named_coord_keeps_its_main_checkout_in_place() {
  herdr_moves
  jq -nc --arg path "$repo" '{workspace_id: "main", label: "herdr-coord",
    worktree: {is_linked_worktree: false, repo_key: ($path + "/.git"), checkout_path: $path}}' >>"$FAKE/workspaces"
  other o1; ours a; ours c coordinator; ours g general
  passes "$order" a
  sidebar main o1 g c a
  equals "$(jq -c .params.workspace_ids "$FAKE/told")" '["g","c"]'
}

a_start_goes_on_without_the_order() {
  role
  touch "$FAKE/lists-new"
  ours a
  passes "$coordinator" one "$repo"  # no socket known
  HERDR_SOCKET_PATH="$T/nowhere" passes "$coordinator" two "$repo"
  lacks nowhere; lacks Traceback
  called "agent prompt two-coord"
  HERDR_SOCKET_PATH="$T/nowhere" passes "$root/skills/kickoff/start-worker.sh" fix/x
  lacks Traceback
  called "agent start fix-x"
  mkdir "$T/bin"; printf '#!/bin/sh\nexit 1\n' >"$T/bin/python3"; chmod +x "$T/bin/python3"
  PATH="$T/bin:$PATH" HERDR_SOCKET_PATH="$T/nowhere" passes "$order" a
  equals "$out" ""
}

check init_orders_a_new_project
check init_orders_a_project_that_has_worktrees
check without_general_the_coordinator_is_first
check a_named_coordinator_goes_after_general
check without_a_repository_general_is_first_too
check a_new_worker_goes_after_them
check resume_orders_even_what_it_leaves_alone
check slash_coordinator_orders_too
check slash_coordinator_orders_one_it_opens_again
check what_is_in_order_is_not_moved
check only_two_out_of_order_stay_where_they_are
check a_topic_named_general_is_a_worker
check a_repo_named_coord_keeps_its_main_checkout_in_place
check a_start_goes_on_without_the_order
finish
