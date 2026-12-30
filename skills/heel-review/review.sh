#!/usr/bin/env bash
# What a reviewer of a topic reads, all in one go. As every reviewer needs it, it's also what makes the
# user's report say `reviewing`, and in the end what keeps the commit as reviewed: nobody has to say so.
#
#   review.sh diff [<branch>]     for a lead's reviewer: the commits and the diff, as they are here
#   review.sh check <branch>      for the coordinator's final check: the same as pushed, with the pull request
#   review.sh done <id> <verdict> ends it with ok or fix, or with none if there was no answer. In Claude
#                                 Code hook.sh does that. Elsewhere the reviewer: `diff` and `check` say so
#
# After its verdict, the reviewer of a check can still say fix, as when it finds a mistake while it's asked something. An ok counts only
# for what it has read since.
#
# While it runs, the lead's pane has a label in herdr, with the reviewer's process: the report believes
# it only as long as that one lives, and herdr drops it after two hours. Each has a label of its own.
#
# What stays is in git's config, and goes with the branch. Each is the full id of a commit, so it's no
# longer true once there is a new one. The report, may-merge.sh and others read them, only this writes them:
#   branch.<branch>.coordReviewed   a lead's reviewer has reviewed it, whatever it found
#   branch.<branch>.coordChecked    it passed the final check
#   branch.<branch>.coordSentBack   its final check found something to fix
# Only this reads the next one, for a verdict that git can't take at once, and that another one can follow meanwhile:
#   branch.<branch>.coordVerdict    of the final check that counted last: its commit, ok or fix, and since when that counts
# And one that is the folder of a worktree, without the path to it:
#   branch.<branch>.coordLead       whose lead had it reviewed, if it isn't checked out there: so sweep.sh knows whose it is
#
# The program does it: dashboard/src/review/.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program review "$@"
