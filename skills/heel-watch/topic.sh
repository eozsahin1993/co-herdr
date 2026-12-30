#!/usr/bin/env bash
# What the user said about a topic that decides whether it may be merged, kept with its branch in
# their own words. For coordinators and leads, from inside the repo.
#
#   topic.sh <branch>                     what is written down about it
#   topic.sh <branch> review '<words>'    the user wants to review it: the words they asked for that in
#   topic.sh <branch> merge '<words>'     they say it can be merged: the words they said it in. Ends their review
#   topic.sh <branch> unreview            it's marked for their review, but they never asked for that
#   topic.sh <branch> hold ['<why>']      they are talking with its lead, or it's to be kept: no merge, no cleanup. Keeps an earlier why
#   topic.sh <branch> release             that is over
#   topic.sh <branch> waits <other>       it's to go on only once that other branch is merged. The coordinator says so
#   topic.sh <branch> go                  it waits for no other any more. Its merge ends that by itself: see waiting.sh
#
# may-merge.sh, quiet.sh, the report and the cleanup read it. It's in git's config, as
# branch.<branch>.coordReview (you), coordReviewWords, coordMergeWords, coordMergeAt (the commit
# it was at then), coordMergeWhen (the time, in seconds since 1970), coordHold (true) and coordHoldWhy, and goes when the branch
# is deleted. What waits for what is there too: see waiting.sh. The branch
# can also be one that is only on GitHub, such as a colleague's: then it stays.
#
# The program does it: dashboard/src/topic/.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program topic "$@"
