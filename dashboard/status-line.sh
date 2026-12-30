#!/usr/bin/env bash
# Claude Code's status line command for coordinators, leads and workers. Claude Code
# gives the plan limits to a status line only, so this saves them for the usage
# pane, in state/limits.json of Heel's folder: one file, as limits are per
# account. Then it runs the user's own status line, if they have one, with the
# same input, and prints what that prints. It costs no tokens.
#
#   status-line.sh                       Claude Code runs this, with JSON on stdin
#   status-line.sh --settings <folder>   prints what to pass to `claude --settings`
#                                        for a session started in that folder
#
# The program does it: dashboard/src/status_line/. If that isn't there, as after a `git pull` that changed it, it's fetched in the
# background, as Claude Code waits for the line, and a session that starts for its settings. Until then there is no line, and such a
# session gets this one without the user's own padding: it keeps its settings for as long as it's open.
set -uo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/binary.sh"
if [[ ! -x $program ]]; then
  fetch_later
  [[ ${1:-} == --settings ]] || exit 0
  # shellcheck source=bin/installed.sh
  source "$program_dir/../bin/installed.sh"
  exec jq -nc --arg script "$data/dashboard/status-line.sh" '{statusLine: {type: "command", command: ($script | @sh)}}'
fi
run_program status-line "$@"
