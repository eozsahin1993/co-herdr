#!/usr/bin/env bash
# Claude Code's hook for the turns of a lead or a worker, and the only one it gets from co-herdr besides
# the coordinator's guard: agents/claude.sh gives it to each session it starts. It reads JSON on stdin.
# First the coh-review skill's hook.sh has its say, as a review may have ended. Then it writes down
# what turn.sh describes, in $TURN_FILE. Without that, as in a coordinator, there is only the first.
#
#   SessionStart             which process it is
#   UserPromptSubmit         a turn begins, or someone writes during one: the coordinator, the user, or
#                            Claude Code itself, as when a background job has ended
#   Stop                     it's over: what still runs, and the last message
#   StopFailure, Interrupt   it ended by an error, or by Esc
#
# hook.sh begun runs beside a session that has just begun, a moment later. It tells herdr how to start this
# one again after a restart of herdr: by itself herdr would leave out our settings, and so this hook too. And it wakes
# one that a restart has cut off in the middle of what it was asked for.
#
# A lead that ends its turn without handing over is sent back, once for each time the coordinator wrote, and never
# if the user wrote to it since, if a job of its own still runs, or if the topic is on hold.
# In doubt it does nothing, and it never fails: the agent goes on without it.
set -uo pipefail
begun=false; if [[ ${1:-} == begun ]]; then begun=true; fi
here=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd) || exit 0
input=$(cat)

answers=""
$begun || answers=$("$here/../coh-review/hook.sh" <<<"$input" 2>/dev/null) || answers=""
# say [<JSON>]: all the answers as one, as Claude Code reads only one. Exits.
say() {
  answers+=${1:-}
  [[ -z $answers ]] || jq -sc 'add + (map(.systemMessage // empty) | if . == [] then {} else {systemMessage: join("\n")} end)' <<<"$answers"
  exit 0
}
# It sends a reviewer back: then the turn goes on.
if [[ -n $answers && $(jq -s 'any(.[]; .decision == "block")' <<<"$answers") == true ]]; then say; fi
[[ -n ${TURN_FILE:-} ]] || say

# shellcheck source=skills/coh-watch/turn.sh
source "$here/turn.sh"
event=$(jq -r 'if .agent_id then "" else .hook_event_name // "" end' <<<"$input" 2>/dev/null) || say  # not a subagent's

# Who wrote: what isn't known to be from someone else is the user's.
# shellcheck disable=SC2016  # the $names are jq's
filter='$with as $e | .agent = $agent | .role = $role
  | .pid = (if $pid == "" then null else ($pid | tonumber) end)
  | def waits: [$e.background_tasks[]? | select(.status == "running") | {type, what: (.command // .description // .name // "")[:200]}]
      + [$e.session_crons[]? | {type: "cron", what: (.prompt // "")[:200]}];
    def over($how; $why): .turn = ((.turn // {n: 1, by: "itself", began: now}) + {ended: now, how: $how, why: $why, waits: waits, said: ($e.last_assistant_message // null)})
      | if .handover != null and .handover.said == null then .handover.said = .turn.said else . end;
  if $e.hook_event_name == "SessionStart" then
    if $e.source == "startup" then .turn = null | .handover = null | .owed = false | .asked = false | .user_wrote = null
    elif $e.source == "clear" then .turn = null | .owed = false | .asked = false
    elif $e.source == "resume" and .turn != null then
      # Its background jobs are gone as well. What was cut stays so until it goes on.
      .cut = (.owed == true and .handover == null and (.turn.ended == null or .turn.how == "cut" or (.turn.waits // [] | length) > 0))
      | if .turn.ended == null then .turn += {ended: now, how: "cut"} else . end | .turn.waits = []
    else . end
  elif $e.hook_event_name == "UserPromptSubmit" then
    ($e.prompt // "" | sub("^\\s*<pasted_content[^>]*>\\s*"; "")
      | if test("^\\s*From the coordinator:") then "coordinator"
        elif test("^\\s*(<(task-notification|agent-message|system-reminder)|Another Claude session sent)") then "itself"
        elif $role == "worker" and test("^\\s*(From your lead:|You are a worker of )") then "lead" else "user" end) as $by
    | if .turn == null or .turn.ended != null then .turn = {n: ((.turn.n // 0) + 1), by: $by, began: now, ended: null}
      elif $by != "itself" then .turn.by = $by else . end
    | .cut = false
    | if $by == "coordinator" or $by == "lead" then .owed = true | .asked = false | .handover = null
      elif $by == "user" then .owed = false | .user_wrote = now else . end
  elif $e.hook_event_name == "Stop" then over("done"; null) | if $role == "worker" and .turn.waits == [] then .owed = false else . end
  elif $e.hook_event_name == "StopFailure" then over("failed"; $e.error // null)
  elif $e.hook_event_name == "Interrupt" then over("stopped"; $e.reason // null)
  else . end'
agent=${TURN_FILE##*/}; agent=${agent%.json}
role=lead; [[ -z ${HERDR_COORD_WORKER:-} ]] || role=worker
change() { turn_change "$TURN_FILE" "$1" "$input" --arg agent "$agent" --arg role "$role" --arg pid "${CLAUDE_PID:-}"; }

# held: whether the topic is on hold, as when the user talks with its lead.
held() {
  local tree branch
  tree=$(turn_tree "$TURN_FILE") && branch=$(git -C "$tree" branch --show-current 2>/dev/null) || return 1
  [[ -n $branch && $(git -C "$tree" config --get "branch.$branch.coordHold") == true ]]
}

# how_to_start: tells herdr, under a name of its own, as herdr's own hook says it without the settings. It counts until that
# one says it again, at each beginning: so this comes after it, and again after each turn.
how_to_start() {
  local id args=()
  id=$(jq -r '.session_id // empty' <<<"$input")
  [[ -n $id && -n ${HERDR_PANE_ID:-} && -n ${TURN_START:-} && -r ${TURN_FILE%.json}.settings.json ]] || return 0
  while IFS= read -r arg; do args+=("$arg"); done < <(jq -r '.[]' <<<"$TURN_START")
  herdr pane report-agent-session "$HERDR_PANE_ID" --source turns --agent claude --agent-session-id "$id" \
    -- claude --resume "$id" ${args[@]+"${args[@]}"} --settings "${TURN_FILE%.json}.settings.json" >/dev/null 2>&1 || true
}

if $begun; then
  sleep "${TURN_BEGUN_AFTER:-2}"
  how_to_start
  [[ $(jq -r .source <<<"$input") == resume && $(turn_read "$TURN_FILE" '.cut == true') == true ]] && ! held || exit 0
  # This wakes it, as a turn that Claude Code itself begins.
  echo "This session was started again while you were in the middle of what you were asked for. Background jobs and subagents of yours are gone, and so is a question that the user hadn't answered: ask it again. Look at what is there, and go on." >&2
  exit 2
fi

case $event in
  SessionStart|UserPromptSubmit|StopFailure|Interrupt) change "$filter" ;;
  Stop)
    # Not by stop_hook_active, which is also true for a turn that a hook began, as after a restart.
    if [[ $role == lead ]] && [[ $(turn_read "$TURN_FILE" '.owed == true and .asked != true and .handover == null and .pid != null') == true ]] \
      && [[ $(jq '[.background_tasks[]? | select(.status == "running")] + (.session_crons // []) | length' <<<"$input") == 0 ]] \
      && ! held && change '.asked = true'; then
      # Only once that is written down, so that it can't go round in circles. As a note, which also has the turn go
      # on: a refusal would look like an error in the pane.
      say "$(jq -nc --arg handover "$here/handover.sh" '{hookSpecificOutput: {hookEventName: "Stop", additionalContext: "The coordinator waits for this topic, and only hears what you hand over. Run \($handover) ready, answered or stuck: without anything else it says what each needs. Then end your turn with your report in plain words again, as the user reads it here. If you aren'"'"'t finished, go on. If the user has to decide something, ask with the AskUserQuestion tool."}}')"
    fi
    change "$filter"
    how_to_start ;;
esac
say
