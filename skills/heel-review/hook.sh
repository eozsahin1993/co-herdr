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

# It isn't there, as after an update, and getting it can take longer than Claude Code gives a hook.
input=$(cat)
fetch_later
# asks <filter>: of what Claude Code says.
asks() { jq -r "$1 // empty" <<<"$input" 2>/dev/null; }
event=$(asks .hook_event_name) transcript=""
case $event in
  SubagentStop) transcript=$(asks .agent_transcript_path) ;;
  Stop) transcript=$(asks .transcript_path) ;;
esac
# Those whose reviewer has ended now: a subagent, or a worker that does it itself.
ended=()
for file in "${files[@]}"; do
  id=${file##*/} id=${id%.json}
  if [[ ! -r $transcript ]] || ! grep -qF "Review $id:" "$transcript"; then continue; fi
  [[ $event == SubagentStop || $(jq --arg by "${HERDR_PANE_ID:-}" '.kind == "diff" and $by != "" and .by == $by and .pane != $by' "$file" 2>/dev/null) == true ]] || continue
  ended+=("$file")
done
(( ${#ended[@]} )) || exit 0
for (( n = 0; n < ${REVIEW_WAITS:-40}; n++ )); do [[ ! -x $program ]] || break; sleep 0.2; done
if [[ -x $program ]]; then run_program review-hook <<<"$input"; fi

# So nobody knows what this one has said, and it may be a no: an earlier ok for the same commit doesn't count any more.
for file in "${ended[@]}"; do
  { IFS= read -r kind; IFS= read -r repo; IFS= read -r branch; IFS= read -r commit; } < <(jq -r '.kind, .repo, .branch, .commit' "$file" 2>/dev/null)
  [[ ${kind:-} == check ]] || continue
  for _ in {1..20}; do
    [[ $(git --git-dir "$repo" config --get "branch.$branch.coordChecked") == "$commit" ]] || break
    git --git-dir "$repo" config --unset-all "branch.$branch.coordChecked" 2>/dev/null || sleep 0.1
  done
done
jq -nc --arg fetch "$program_dir/fetch.sh" '{systemMessage: "Heel: its program is missing, so the verdict of the reviewer that has just ended does not count. Get it with \($fetch), then have it reviewed again."}'
exit 0
