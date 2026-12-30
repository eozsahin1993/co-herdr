#!/usr/bin/env bash
# Wait, with herdr's own event-based wait and no polling, until an agent has finished
# its turn: blocked on a question, or done/idle with no background job of its
# own still running. Then say what it handed over. With --commit, also say whether it has made a
# new commit and left a clean tree, for one whose job ends in a commit.
#
#   wait-agent.sh <agent> [--commit] [--next]
#   wait-agent.sh <agent> --now
#
# --next is for one that waits on an answer: it first waits, however long,
# for it to go on, whoever answers it. Without it, one still blocked
# returns "blocked" again at once.
# With the hook below, one that has gone on already, and whose end nobody was told, returns too.
# --now doesn't wait: what it handed over or said last.
#
# The first line it prints is "<agent> <word>", and what the agent said is below it. The words:
#   blocked                  it waits on an answer or an approval
#   ready, answered, stuck   a lead handed over: see handover.sh
#   settled                  its turn is over without that; with --commit it can be "done", and the new commits
#   failed, stopped          its turn ended by an error, such as a usage limit, or by Esc in its pane
#   cut off                  it was started again in the middle of its work. The line says if it goes on by itself
#   died                     its process is gone in the middle of its work: in a turn, or as it waited for a job of
#                            its own. herdr counts that as done
#   gone                     it isn't there any more, or not by that name. What it had come to is below it
# A handover counts for the turn that it ended, and for the commit that the branch is at. After any later turn or
# commit it's one of the other words, with a line that says what it had handed over.
#
# How its turn ended comes from what hook.sh writes down. One that was started without that
# hook is read by its screen: then it's blocked, settled, done or gone, and nothing about what it said.
#
# With a lead whose turn is over, it also prints the settings in force, for its coordinator, who may
# have forgotten them in a long chat. And below that what else can go on or start now: see waiting.sh. That also
# after gone and died, as its place is free.
#
# Run it in the background and act when it returns. The agent is a lead or a lead's worker.
#
# The program does it: dashboard/src/wait_agent/.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program wait-agent "$@"
