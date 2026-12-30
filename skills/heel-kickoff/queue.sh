#!/usr/bin/env bash
# The topics that wait for a place, as the project's limit on leads and workers at once (Busy at once) is reached:
# the whole brief of each and how to start it, in the order they came. start-lead.sh puts them here by itself, and
# takes one off once its lead has the brief. The report shows them as queued.
#
#   queue.sh                   each of them: whether it can start now, or what it waits for
#   queue.sh --next            only those that can start now
#   queue.sh brief <branch>    its brief
#   queue.sh first <branch>    it goes before the others: the user wants it first
#   queue.sh drop <branch>     the user doesn't want it any more
#
# They are in one file per repository, on this computer alone: two that share their settings would start a topic twice.
# Which file it is, the repository says itself, as coord.queue in its git config: another one can be in a folder of the
# same name, and a folder can be renamed.
#
# The program does it: dashboard/src/queue/.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program queue "$@"
