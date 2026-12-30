#!/usr/bin/env bash
# Wait until every CI run of the head commit of any of the given branches has finished, and
# print one line for each such branch: "<branch> <sha> <conclusion> <run id>". It's success only if
# no run went wrong. Else it's the conclusion and the id of one that did, a failure before a run that
# was cancelled or never got a runner, with the name of its workflow at the end.
# It goes through `gh run list`, which works with tokens that can't read
# `gh pr checks`. If none of them gets a run at all, it says "no CI run" and exits
# 1 after WAIT_LOOKS looks, rather than wait for ever. Run it from inside the repo, in the background.
#
#   watch-ci.sh <branch>...
#
# On a branch called try/... each run ends as a success, whatever failed in it: it says so, and exits 1.
#
# The program does it: dashboard/src/watch_ci/.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program watch-ci "$@"
