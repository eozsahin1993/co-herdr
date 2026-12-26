#!/usr/bin/env bash
# Put a project's workspaces in order in herdr's sidebar: general first, then the
# coordinator, then the workers, as they were among themselves.
#
#   order.sh <workspace id>   any workspace of that project
#
# herdr lists new worktrees last, and only its socket can move them. Only general
# and the coordinator move, to where the project's first worktree is, so other
# projects keep their place. It's only looks: if it can't be done, as with an older
# herdr, nothing is said and it still exits 0, because a start must go on.
set -uo pipefail

[[ $# -eq 1 ]] || { echo "usage: order.sh <workspace id>" >&2; exit 2; }
[[ -n ${HERDR_SOCKET_PATH:-} ]] || exit 0  # herdr sets it in each of its panes

# Without a worktree (--no-repo), a project is just <name>-general and <name>-coord.
request=$(herdr workspace list 2>/dev/null | jq -c --arg id "$1" '
  def linked: .worktree.is_linked_worktree == true;
  # A worktree labeled docs-foo-general is a topic, on docs/foo-general.
  def rank: linked as $linked | (.label // "")
    | if . == "general" or (endswith("-general") and ($linked | not)) then 0
      elif . == "coordinator" or endswith("-coord") then 1 else 2 end;
  def project: if linked then .worktree.repo_key
    elif rank < 2 then "no repo: " + (.label | sub("-(general|coord)$"; "")) else null end;
  .result.workspaces as $all | $all
  | (.[] | select(.workspace_id == $id) | project | values) as $project
  | map(select(project == $project)) as $now
  | ($now | sort_by(rank)) as $want
  | select($now != $want)
  | ($want | map(select(rank < 2) | .workspace_id)) as $first
  # The first in the whole list that they must come before; none if they belong at the end.
  | ([$all[].workspace_id] | .[index($now[0].workspace_id):] - $first | .[0]) as $next
  | {id: "order", method: "workspace.move_block", params: ({workspace_ids: $first}
      + if $next then {before_workspace_id: $next} else {} end)}' 2>/dev/null)
[[ -n $request ]] || exit 0
# Not nc: some of them know no Unix sockets.
python3 -I - "$HERDR_SOCKET_PATH" "$request" >/dev/null 2>&1 <<'PY'
import socket, sys
with socket.socket(socket.AF_UNIX) as herdr:
    herdr.settimeout(2)
    herdr.connect(sys.argv[1])
    herdr.sendall(sys.argv[2].encode() + b'\n')
    herdr.makefile('rb').readline()  # so that it's done when this ends
PY
exit 0
