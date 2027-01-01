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
# The program does it: dashboard/src/review/. But it's called only if this session has a review: most turns end without one. While it isn't
# there, as after a `git pull` that changed it, the one from before does it.
set -uo pipefail
here=$(CDPATH='' cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd) || exit 0
# shellcheck source=bin/installed.sh
source "$here/../../bin/installed.sh"
shopt -s nullglob
files=("$data/state/reviews/${CLAUDE_PID:-none}"-*.json)
(( ${#files[@]} )) || exit 0
# shellcheck source=dashboard/binary.sh
source "$here/../../dashboard/binary.sh"
if [[ -x $program ]]; then run_program review-hook; fi

input=$(cat)
# shellcheck source=bin/before.sh
source "$here/../../bin/before.sh"
# shellcheck disable=SC2329  # from_before calls it
does() { "$1" review-hook <<<"$input" 2>/dev/null; }
if from_before does; then exit 0; fi

# None can. A subagent that has answered does that only once, so this waits for the program. All else it sees later by itself.
transcript=$(jq -r 'select(.hook_event_name == "SubagentStop") | .agent_transcript_path // empty' <<<"$input" 2>/dev/null)
[[ -r $transcript ]] || exit 0
ended=()
for file in "${files[@]}"; do
  id=${file##*/}
  if grep -qF "Review ${id%.json}:" "$transcript"; then ended+=("$file"); fi
done
(( ${#ended[@]} )) || exit 0
fetch_again
if comes; then run_program review-hook <<<"$input"; fi

# It must never help a commit through that nobody knows its verdict. So that of a final check is a no, whatever it was, and an earlier ok
# for the same commit counts no more: may-merge.sh has git keep what is in these files before it looks there. What it has let through
# already, it would for some more minutes: that goes at once.
but="" still=" An earlier ok still counts, as nothing could be written down: do not merge before that."
for file in "${ended[@]}"; do
  (umask 077; jq -c 'if .kind == "check" then .said = "fix" | .said_at = (now * 1000 | floor) else . end' "$file" >"$file.new" \
    && mv -f "$file.new" "$file") 2>/dev/null || but=$still
  commit=$(jq -r 'select(.kind == "check") | .commit' "$file" 2>/dev/null)
  if [[ $commit =~ ^[0-9a-f]+$ ]]; then rm -f "$data/state/may-merge/$commit" 2>/dev/null || but=$still; fi
done
jq -nc --arg fetch "$program_dir/fetch.sh" --arg but "$but" \
  '{systemMessage: "Heel: its program is missing, so what a reviewer has said does not count. Get it with \($fetch), then have it reviewed again.\($but)"}'
exit 0
