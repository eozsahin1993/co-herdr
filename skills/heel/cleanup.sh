#!/usr/bin/env bash
# What /heel cleanup runs. It works out where it was typed, from this session's herdr workspace:
#   in a topic          cleans up that one, if it's finished, once this session's turn is over:
#                       its worktree, tabs and branches. Else it says what is still open
#   in the coordinator  lists the topics, or checks the one named. Which of the finished ones to
#                       remove is for the coordinator to judge: see the heel-cleanup skill
#   anywhere else       says what to do instead
#
#   cleanup.sh [<topic>]
#   cleanup.sh --drop <state>    in a topic: also one that isn't finished, after the user has seen what
#                                would be lost and agreed. <state> is what the first run printed
#
# A lead that runs this is working, and sweep.sh leaves a topic alone while an agent works. So
# this only looks, and leaves the rest to a process of its own: that waits until this turn is
# over, and then sweep.sh checks all of it again, this agent included. If this session gets
# another turn first, also a short one during that check, nothing is removed. What it did is in ~/.config/heel/state/<project>.sweep.log.
#
# The program does it: dashboard/src/cleanup/.
set -euo pipefail

# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program cleanup "$@"
