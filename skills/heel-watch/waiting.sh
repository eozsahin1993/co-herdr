#!/usr/bin/env bash
# The topics that stand still on purpose, and what of them can go on now: those that wait until another topic is
# merged (topic.sh <branch> waits <other>), and those queued because of the limit Busy at once (the heel-kickoff
# skill's queue.sh). Each line: what to do, the topic, and why.
#   go     what it waited for is merged: have its lead go on
#   ask    what it waits for won't be merged any more, as it was closed or is gone: ask the user
#   start  a queued one that there's a place for: start its lead
#   still, queue   nothing to do yet. Only with --all
# It asks GitHub, git and herdr each time, so nobody has to remember that a wait is over.
#
#   waiting.sh              what can go on; nothing if nothing can
#   waiting.sh --all        the others too
#   waiting.sh --facts      for the report: a line for each that waits, "<branch> <other> <state>", with tabs. Changes nothing
#   waiting.sh --of <branch>   the state of one that a topic is to wait for
#
# The states: open, merged, closed (its pull request was, without a merge), gone (so is its branch), unknown (GitHub can't
# be read), and over: it's merged, and the one that waited has that commit. --of also knows default: that branch is never merged.
#
# What waits for what is in git's config, as branch.<branch>.coordWaits (the other's name), coordWaitsAt (since when) and,
# once that is known, coordWaitsDone (the commit that has the other's work). Only topic.sh and this write it. The other has
# its own name as branch.<other>.coordName: git takes that along when the branch is renamed. All goes with the branch.
#
# The program does it: dashboard/src/waiting/.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program waiting "$@"
