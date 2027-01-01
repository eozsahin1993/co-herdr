#!/usr/bin/env bash
# Claude Code's status line for coordinators, leads and workers. The program does it: dashboard/src/status_line/. This isn't a link to
# bin/starter.sh, as Claude Code waits for the line: if the program isn't there, as after a `git pull` that changed it, it's fetched in
# the background, and until then there is no line. --settings fails then, as what started sessions in earlier versions goes by that.
set -uo pipefail
# shellcheck source=dashboard/binary.sh
source "$(CDPATH='' cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/binary.sh"
if [[ -x $program ]]; then run_program status-line "$@"; fi
fetch_later
[[ ${1:-} != --settings ]]
