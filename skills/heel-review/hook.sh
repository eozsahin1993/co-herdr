#!/usr/bin/env bash
# Claude Code's hook that ends a review: agents/claude-starts.rs gives it to each session that Heel starts.
# It runs when a subagent or a turn ends, however that happens, and reads JSON on stdin. review.sh has
# written down which reviews run, and printed the id of each: the subagent that has it in its transcript
# is the reviewer. So one that a lead does by itself, without a reviewer, counts for nothing.
#
#   SubagentStop           it has answered: its verdict is kept. Without one it's asked for it, once. After a final check it can
#                          still take its ok back, as long as this session runs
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

# It isn't there, as after an update, and getting it can take longer than Claude Code gives a hook. Then no verdict is taken. That
# must never help a commit through: an earlier ok for the same one doesn't count any more. Nor does its own, if its reviewer had said ok
# before and only answers something else now: nobody can tell that here from one that has just found something.
input=$(cat)
fetch_later
# asks <filter>: of what Claude Code says.
asks() { jq -r "$1 // empty" <<<"$input" 2>/dev/null; }
event=$(asks .hook_event_name) transcript=""
case $event in
  SubagentStop) transcript=$(asks .agent_transcript_path) ;;
  Stop) transcript=$(asks .transcript_path) ;;
esac
# no_ok <file>: takes the ok of a check back, for that commit, also one that git couldn't take yet. Fails if git's settings stay locked
# for some seconds.
no_ok() {
  local kind repo branch commit name waits
  { IFS= read -r kind; IFS= read -r repo; IFS= read -r branch; IFS= read -r commit; } < <(jq -r '.kind, .repo, .branch, .commit' "$1" 2>/dev/null)
  [[ $kind == check ]] || return 0
  while IFS= read -r waits; do rm -f "$waits"; done < <(jq -r --slurpfile of "$1" \
    'def about: [.kind, .repo, .branch, .commit]; select(.said == "ok" and about == ($of[0] | about)) | input_filename' "$reviews"/*.json 2>/dev/null)
  name="branch.$branch.coordChecked"
  for _ in {1..40}; do
    [[ $(git --git-dir "$repo" config --get "$name") == "$commit" ]] || return 0
    git -c core.configLockTimeout=0 --git-dir "$repo" config --unset-all "$name" 2>/dev/null || sleep 0.1
  done
  return 1
}
# Those whose reviewer has ended now: a subagent, or a worker that does it itself, once.
ended=() locked=""
for file in "${files[@]}"; do
  # It has said no already, and git couldn't take that yet.
  if [[ $(jq -r '.said // empty' "$file" 2>/dev/null) == fix && -z $locked ]]; then no_ok "$file" || locked=yes; fi
  id=${file##*/} id=${id%.json}
  if [[ ! -r $transcript ]] || ! grep -qF "Review $id:" "$transcript"; then continue; fi
  if [[ $event == Stop ]]; then
    [[ $(jq --arg by "${HERDR_PANE_ID:-}" '.kind == "diff" and $by != "" and .by == $by and .pane != $by and .ended != true' "$file" 2>/dev/null) == true ]] || continue
    (umask 077; jq -c '.ended = true' "$file" >"$file.new" && mv -f "$file.new" "$file") 2>/dev/null
  fi
  ended+=("$file")
done
if (( ${#ended[@]} )); then
  for (( n = 0; n < ${REVIEW_WAITS:-40}; n++ )); do [[ ! -x $program ]] || break; sleep 0.2; done
  if [[ -x $program ]]; then run_program review-hook <<<"$input"; fi
  # One wait for the lock is all that there is time for.
  for file in "${ended[@]}"; do [[ -n $locked ]] || no_ok "$file" || locked=yes; done
fi
[[ -n $locked || ${#ended[@]} -gt 0 ]] || exit 0
jq -nc --arg fetch "$program_dir/fetch.sh" --arg locked "$locked" '{systemMessage: ("Heel: its program is missing, so what a reviewer has said does not count. Get it with \($fetch), then have it reviewed again."
  + if $locked == "" then "" else " An earlier ok still counts, as the git config is locked: do not merge before that." end)}'
exit 0
