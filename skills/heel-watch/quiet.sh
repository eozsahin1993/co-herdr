#!/usr/bin/env bash
# List the leads of the repo you run it in, for when a wait on one may have
# been lost: at a start, a restart or a compaction. Each line: what to do, the
# lead, its herdr status, its open pull request, if any, and whether it's held or
# the user reviews it, in their words (topic.sh), or wrote to its lead since the coordinator did. Such a topic is listed
# even when its lead is gone.
# One that has handed over (handover.sh) says as what.
#   read  its turn is over, or it's blocked, or herdr can't tell: read it, with wait-agent.sh <lead> --now
#   wait  it's working, or a background job of its own is: wait for it again
# Below them, what waits for another topic or for a place, and what of that can go on: see waiting.sh.
# Coordinators and the general session are left out, and so are a lead's workers:
# they are its own to watch. Without a live lead, all in its worktree are listed.
#
#   quiet.sh
#
# The program does it: dashboard/src/quiet/.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program quiet "$@"
