#!/usr/bin/env bash
# What /heel runs: starts the coordinator of the project in this folder, or brings it back, and says where it is. Where there is
# nothing yet, `heel init` starts one, but only for a git repository here.
# With report, usage or settings, as in /heel report, it starts nothing: it opens that
# pane of the dashboard if it was closed, and prints what it shows as a list for the chat.
#
# The program does it: dashboard/src/open/.
set -euo pipefail

# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program start-coordinator "$@"
