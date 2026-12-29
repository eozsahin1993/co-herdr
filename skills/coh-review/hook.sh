#!/usr/bin/env bash
# Claude Code's hook that ends a review: agents/claude.sh gives it to each session that co-herdr starts.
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
set -uo pipefail
here=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd) || exit 0
# shellcheck source=bin/installed.sh
source "$here/../../bin/installed.sh"
shopt -s nullglob
files=("$data/state/reviews/${CLAUDE_PID:-none}"-*.json)
input=$(cat)
(( ${#files[@]} )) || exit 0

get() { jq -r "$1 // empty" <<<"$input" 2>/dev/null; }
# finish <id> <verdict>: if git can't take it now, review.sh keeps it, and the end of the next turn tries again.
finish() {
  "$here/review.sh" "done" "$1" "$2" >/dev/null 2>&1 \
    || jq -nc --arg id "$1" '{systemMessage: "co-herdr: the verdict of review \($id) could not be written to the git config yet. It is tried again at the end of the next turn."}'
}
# The verdict of the message that this is about. The last line that begins with "verdict:" decides, whatever markdown or
# list dash is around it, and anything in it but a plain ok is a fix. An ok also has to be the last line of all, and the
# only verdict: after another one it may be a quote, so it's asked for again. Lines in a code block, also in one that is
# only indented, count as quotes. So what a reviewer quotes from the change or the pull request never passes a check.
verdict() {
  get .last_assistant_message | LC_ALL=C awk '
    { line = tolower($0); sub(/\r$/, "", line) }
    line ~ /^[ \t]*(```|~~~)/ { code = !code; last = NR; next }
    line ~ /^( ? ? ?\t|    )/ { if (line ~ /[^ \t]/) last = NR; next }
    { gsub(/[*_`]/, "", line); sub(/^[ \t#-]+/, "", line); sub(/[ \t]+$/, "", line) }
    line == "" { next }
    { last = NR }
    !code && line ~ /^verdict[ \t]*:/ { at = NR; said = line; sub(/^verdict[ \t]*:[ \t]*/, "", said); sub(/[.!]+$/, "", said); if (said != "ok") other = 1 }
    END { if (at && said != "ok") print "fix"; else if (at && at == last && !other) print "ok" }'
}
# answered <id>: ends it with that verdict, or asks for one, once. Without one it has no reviewer any more, but a later
# answer of the same one still counts.
answered() {
  local said; said=$(verdict)
  if [[ -z $said && $(get .stop_hook_active) != true && $(jq -r .ended "$data/state/reviews/$1.json") != true ]]; then
    jq -nc '{decision: "block", reason: "Your answer does not end with a verdict. If you are finished, give it again, and let its last line be the only verdict in it, as plain text: verdict: ok if nothing has to be fixed before this is merged, or verdict: fix. If you are not, go on."}'
    exit 0
  fi
  finish "$1" "${said:-none}"
}
# latest <transcript>: the review that was begun last in it. Of a reviewer that began another one, the older is over.
latest() {
  local file id at newest=0
  latest=""
  [[ -r $1 ]] || return 0
  for file in "${files[@]}"; do
    id=${file##*/}; id=${id%.json}
    grep -qF "Review $id:" "$1" || continue
    at=$(jq -r '.at // 0' "$file" 2>/dev/null) || continue
    if (( at >= newest )); then newest=$at; latest=$id; fi
  done
}
event=$(get .hook_event_name)
main=$(get .transcript_path); agents="${main%.jsonl}/subagents"

if [[ $event == SubagentStop ]]; then
  latest "$(get .agent_transcript_path)"
  [[ -z $latest ]] || answered "$latest"
  exit 0
fi
for file in "${files[@]}"; do
  id=${file##*/}; id=${id%.json}
  { read -r ended; read -r said; read -r by; } < <(jq -r '.ended // false, .said // "", (select(.kind == "diff" and .by != "" and .by != .pane) | .by) // ""' "$file" 2>/dev/null)
  if [[ -n $said ]]; then finish "$id" "$said"; continue; fi   # git couldn't take it before
  case $event in
    PostToolUse)
      its="$agents/agent-$(get .tool_input.task_id).jsonl"
      if [[ -r $its ]] && grep -qF "Review $id:" "$its"; then finish "$id" none; fi ;;
    Stop|StopFailure|Interrupt)
      # A worker can be the reviewer itself, but a lead or a coordinator can't.
      if [[ $event == Stop && $by == "${HERDR_PANE_ID:-none}" ]] && grep -qF "Review $id:" "$main" 2>/dev/null; then
        latest "$main"; [[ $latest != "$id" ]] || answered "$id"
        continue
      fi
      [[ $ended != true && $(jq 'has("background_tasks")' <<<"$input" 2>/dev/null) == true ]] || continue  # it's over, or can't be told
      runs=false
      while read -r agent; do
        if [[ -n $agent ]] && grep -qF "Review $id:" "$agents/agent-$agent.jsonl" 2>/dev/null; then runs=true; fi
      done < <(get '.background_tasks[]? | select(.status == "running") | .id')
      $runs || finish "$id" none ;;
    SessionEnd) finish "$id" none; rm -f "$file" ;;
  esac
done
exit 0
