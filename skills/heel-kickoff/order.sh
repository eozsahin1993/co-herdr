#!/usr/bin/env bash
# Put a project's workspaces in order in herdr's sidebar: general first, then the
# coordinator, then the topics, as they were among themselves.
#
#   order.sh <workspace id>   any workspace of that project
#
# herdr lists new worktrees last, and only its socket can move them. Only general
# and the coordinator move, to where the project's first worktree is, so other
# projects keep their place. It's only looks: if it can't be done, as with an older
# herdr, nothing is said and it still exits 0, because a start must go on.
#
# The program does it: dashboard/src/order/. If it isn't there yet, nothing waits for it.
set -uo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
fetch_later
[[ ! -x $program ]] || exec "$program" order "$@"
exit 0
