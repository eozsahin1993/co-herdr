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
finish() { "$here/review.sh" "done" "$1" "$2" >/dev/null 2>&1; }
verdict() { get .last_assistant_message | tr -d '*`' | sed -nE 's/^[[:space:]]*[Vv]erdict:[[:space:]]*(ok|fix)[[:space:].]*$/\1/p' | tail -n 1; }
# answered <id>: ends it with the verdict of the message that this is about, or asks for one.
answered() {
  local said; said=$(verdict)
  if [[ -z $said && $(get .stop_hook_active) != true ]]; then
    jq -nc '{decision: "block", reason: "Your answer has no verdict. If you are finished, give it again and end it with a line of its own: verdict: ok if nothing has to be fixed before this is merged, or verdict: fix. If you are not, go on."}'
    exit 0
  fi
  finish "$1" "${said:-none}"
}
event=$(get .hook_event_name)
main=$(get .transcript_path); agents="${main%.jsonl}/subagents"

for file in "${files[@]}"; do
  id=${file##*/}; id=${id%.json}
  case $event in
    SubagentStop)
      its=$(get .agent_transcript_path)
      if [[ -r $its ]] && grep -qF "Review $id:" "$its"; then answered "$id"; fi ;;
    PostToolUse)
      its="$agents/agent-$(get .tool_input.task_id).jsonl"
      if [[ -r $its ]] && grep -qF "Review $id:" "$its"; then finish "$id" none; fi ;;
    Stop|StopFailure|Interrupt)
      [[ $(jq 'has("background_tasks")' <<<"$input" 2>/dev/null) == true ]] || continue  # can't tell
      runs=false
      while read -r agent; do
        if [[ -n $agent ]] && grep -qF "Review $id:" "$agents/agent-$agent.jsonl" 2>/dev/null; then runs=true; fi
      done < <(get '.background_tasks[]? | select(.status == "running") | .id')
      $runs && continue
      # A worker can be the reviewer itself, but a lead or a coordinator can't.
      if [[ $event == Stop && $(jq -r 'select(.kind == "diff" and .by != "" and .by != .pane) | .by' "$file") == "${HERDR_PANE_ID:-none}" ]] \
        && grep -qF "Review $id:" "$main" 2>/dev/null; then answered "$id"; else finish "$id" none; fi ;;
    SessionEnd) finish "$id" none ;;
  esac
done
exit 0
