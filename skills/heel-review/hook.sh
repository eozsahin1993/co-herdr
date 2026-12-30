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
reviews="$data/state/reviews"
files=("$reviews/${CLAUDE_PID:-none}"-*.json)
(( ${#files[@]} )) || exit 0
# shellcheck source=dashboard/binary.sh
source "$here/../../dashboard/binary.sh"
if [[ -x $program ]]; then run_program review-hook; fi

# It isn't there, as after an update, and getting it can take longer than Claude Code gives a hook. So an answer that can have a
# verdict is kept first, as nothing else would tell that later. The next run of the program takes it: ask/reviews.rs.
input=$(cat)
keep() {
  local new n=1
  new=$(mktemp "$reviews/late.XXXXXX") || return
  if printf '%s\n' "$input" >"$new"; then until ln "$new" "$reviews/$CLAUDE_PID.$n.late" 2>/dev/null || (( ++n > 100 )); do :; done; else n=101; fi
  rm -f "$new"
  (( n <= 100 ))
}
if ! grep -qi verdict <<<"$input"; then told=""
elif keep; then told="It is kept, and counts once the program was fetched and a later turn has ended. Until then, an earlier verdict stands."
else told="It could not be kept either: have it reviewed again."; fi
fetch_later
for _ in {1..40}; do
  if [[ -x $program || -z $(jobs -r) ]]; then break; fi
  sleep 0.2
done
if [[ -x $program ]]; then run_program review-hook <<<"$input"; fi
[[ -z $told ]] || printf '{"systemMessage": "Heel: its program is missing, so the verdict of a reviewer that has just ended does not count yet. %s"}\n' "$told"
exit 0
