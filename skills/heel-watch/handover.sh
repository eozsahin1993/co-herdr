#!/usr/bin/env bash
# What a lead tells the coordinator at the end of a turn that the coordinator began: in fixed fields, and
# checked, as the coordinator goes by it. Not a message to the user: that is the lead's last message.
#
#   handover.sh ready      the topic is done, and its pull request can have the final check
#   handover.sh answered   it asked something, or for something without a pull request: the last message has it
#   handover.sh stuck      it can't go on by itself
#
# The fields go in as lines on stdin, each as long as it needs to be, but at most 800 characters:
#
#   handover.sh ready <<'END'
#   user: what the user can see or do now, in plain words, as it's passed on to them
#   tested: what you ran, with the results, and what you didn't run
#   review: what the review found, and what you did about it
#   open: what the user or the coordinator should decide or know, or: nothing
#   END
#
# `ready` needs user, tested and review; `stuck` needs user, and open for what's in the way. It looks up
# the pull request, the commit, CI and the reviewed commit itself. For `ready` they have to be
# right: all is committed and pushed, CI is green, or there is none, and the branch was reviewed, unless
# the project's Review setting is none. If not, it says what's missing, and nothing was handed over.
#
# The program does it: dashboard/src/handover/.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program handover "$@"
