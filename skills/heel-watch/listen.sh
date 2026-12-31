#!/usr/bin/env bash
# For a coordinator: wait for whatever comes first of all leads of the repo, say what it is, and end. So one of these in
# the background is enough, however many leads there are, also those that start while it runs. Run it from
# inside the repo, and again as soon as it has ended.
#
#   listen.sh [<branch>...]
#
# With branches, also until every CI run of the head commit of one of them has finished, as after a merge. It goes on
# waiting for them the next time, without their names, until it has told that. Names go to one that runs already, too.
#
# What it tells, in the words of wait-agent.sh, with the lead's name first:
#   feat-x blocked                    and all other words of that one, with what the lead handed over or said
#   feat-x: the user wrote to it      once until you write to it again. What they write after that comes with the end of its turn
#   feat-x: it hasn't read what it was told
#   feat-x idle                       it has never begun a turn
#   main <sha> success <run id>       as watch-ci.sh has it, or "no CI run for main"
# After the end of a turn also the settings in force, and what else can go on or start now: see waiting.sh.
#
# It goes by how all stands and by what it told before, which is in heel-listen.json in the repo's git folder. So what happens while
# none runs is told by the next one, and nothing twice. Only what it told last is told again if the session
# ended before it ran this once more, as nobody knows then whether it was read. What isn't certain, such as that a lead is gone,
# has to look the same for half a minute. If it can't write that file, it ends with an error: each new one would tell the same, so don't
# start it again until that is fixed.
#
# There is one per repo: a second one says so and ends. If the session ends that started it, it ends too, and tells nothing.
#
# The program does it: dashboard/src/listen/.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program listen "$@"
