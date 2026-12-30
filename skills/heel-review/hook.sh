#!/usr/bin/env bash
# Claude Code's hook that ends a review: agents/claude.sh gives it to each session that Heel starts.
# It runs when a subagent or a turn ends, however that happens, and reads JSON on stdin. review.sh has
# written down which reviews run, and printed the id of each: the subagent that has it in its transcript
# is the reviewer. So one that a lead does by itself, without a reviewer, counts for nothing.
#
#   SubagentStop           it has answered: its verdict is kept. Without one it's asked for it, once
#   PostToolUse, TaskStop  it was stopped
#   Stop, StopFailure,     the turn is over: a review whose subagent doesn't run any more has failed
#   Interrupt
#   SessionEnd             so have all
#
# In doubt it does nothing. A session that is killed runs no hook: then review.sh's label ends with it.
#
# The program does it: dashboard/src/review/. But it's called only if this session has a review: most turns end without one.
set -uo pipefail
here=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd) || exit 0
# shellcheck source=bin/installed.sh
source "$here/../../bin/installed.sh"
shopt -s nullglob
files=("$data/state/reviews/${CLAUDE_PID:-none}"-*.json)
(( ${#files[@]} )) || exit 0
# shellcheck source=dashboard/binary.sh
source "$here/../../dashboard/binary.sh"
run_program review-hook
