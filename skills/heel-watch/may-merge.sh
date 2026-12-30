#!/usr/bin/env bash
# Whether a coordinator may merge a topic's pull request now. Run it from inside
# the repo right before every merge, with the commit you did the final check on.
#
#   may-merge.sh <branch> <checked commit>
#
# It prints the settings in force and the user's rules, then one line per finding, and exits 1 if any of them is a "no":
#   no   why it may not be merged
#   if   something only you know: merge only if it's so
#   yes  the pull request, and the option that merges that commit and no later one
# Without a yes, the coordinator's hook lets no merge through.
# That the user wrote to the lead since the coordinator did is a no, whether that lead is still there or not. It goes by what
# the lead's hook wrote down (dashboard/src/shared/turn.rs). For a lead without that hook it's an if. So is what they answered to its questions, and what
# that lead was told and hasn't read.
#
# The program does it: dashboard/src/may_merge/.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program may-merge "$@"
