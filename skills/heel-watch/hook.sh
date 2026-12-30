#!/usr/bin/env bash
# Claude Code's hook for the turns of a lead or a worker, and the only one it gets from Heel besides
# the coordinator's guard: agents/claude.sh gives it to each session it starts. It reads JSON on stdin.
# First the heel-review skill's hook.sh has its say, as a review may have ended. Then it writes down
# what turn.sh describes, in $TURN_FILE. Without that, as in a coordinator, there is only the first.
#
#   SessionStart             which process it is
#   UserPromptSubmit         a turn begins, or someone writes during one: the coordinator, the user, or
#                            Claude Code itself, as when a background job has ended
#   PostToolUse              the user answered a question of its own in its pane
#   Stop                     it's over: what still runs, and the last message
#   StopFailure, Interrupt   it ended by an error, or by Esc
#
# hook.sh begun runs beside a session that has just begun, a moment later. It tells herdr how to start this
# one again after a restart of herdr: by itself herdr would leave out our settings, and so this hook too. And it wakes
# one that a restart has cut off in the middle of what it was asked for.
#
# A lead that ends its turn without handing over is sent back, once for each time the coordinator wrote, and once more only
# if it did hand over then and has gone on since, but not each time that a schedule of its own begins a turn without a new commit. Never if the user wrote to it since the coordinator did, if a job of its
# own still runs or a wake-up is due, or if the topic is on hold.
# In doubt it does nothing, and it never fails: the agent goes on without it.
set -uo pipefail
begun=false; if [[ ${1:-} == begun ]]; then begun=true; fi
here=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd) || exit 0
input=$(cat)
# Nothing ends it halfway, as when the session ends: it's over in a moment, and what has happened is to be written down.
$begun || trap '' HUP INT TERM

answers=""
$begun || answers=$(trap - HUP INT TERM; "$here/../heel-review/hook.sh" <<<"$input" 2>/dev/null) || answers=""  # it asks herdr, which may not answer
# say [<JSON>]: all the answers as one, as Claude Code reads only one. Exits.
say() {
  answers+=${1:-}
  [[ -z $answers ]] || jq -sc 'add + (map(.systemMessage // empty) | if . == [] then {} else {systemMessage: join("\n")} end)' <<<"$answers"
  exit 0
}
# It sends a reviewer back: then the turn goes on.
if [[ -n $answers && $(jq -s 'any(.[]; .decision == "block")' <<<"$answers") == true ]]; then say; fi

# how_to_start: tells herdr, under a name of its own, as herdr's own hook says it without the settings. It counts until that
# one says it again, at each beginning: so this comes after it, and again after each turn. $TURN_START is the command, as
# JSON, with <conversation> where the id goes.
how_to_start() {
  local id arg command=() start=${TURN_START:-}
  trap - HUP INT TERM  # herdr may not answer
  id=$(jq -r '.session_id // empty' <<<"$input")
  [[ -n $id && -n ${HERDR_PANE_ID:-} && -n $start ]] || return 0
  while IFS= read -r arg; do command+=("$arg"); done < <(jq -r --arg id "$id" '.[] | if . == "<conversation>" then $id else . end' <<<"$start")
  if [[ ${command[0]:-} == heel ]]; then
    # Before its first turn it has no conversation to go on with. And only for the Heel that this belongs to.
    [[ $(jq -r '.source // empty' <<<"$input") != startup && -n $(command -v heel) && $(readlink -f "$(command -v heel)" 2>/dev/null) == "$(readlink -f "$here/../../bin/heel")" ]] || return 0
  else [[ -n ${TURN_FILE:-} && -r ${TURN_FILE%.json}.settings.json ]] || return 0; fi
  herdr pane report-agent-session "$HERDR_PANE_ID" --source turns --agent claude --agent-session-id "$id" -- "${command[@]}" >/dev/null 2>&1 || true
}
if [[ -z ${TURN_FILE:-} ]]; then
  if $begun; then
    sleep "${TURN_BEGUN_AFTER:-2}"
    how_to_start
    exec "$here/../../bin/heel" resume "$(jq -r '.[2]' <<<"${TURN_START:-[]}")" --settle "${CLAUDE_PID:-0}"
  fi
  if [[ $(jq -r '.hook_event_name // empty' <<<"$input") == Stop ]]; then how_to_start; fi
  say
fi

# shellcheck source=skills/heel-watch/turn.sh
source "$here/turn.sh"
event=$(jq -r 'if .agent_id then "" else .hook_event_name // "" end' <<<"$input" 2>/dev/null) || { turn_unknown "$TURN_FILE"; say; }  # not a subagent's

# Who wrote: what isn't known to be from someone else is the user's. The hook gets only the text. What Claude Code itself
# types goes by how it begins, or, for what the agent has scheduled, by being the same as in its list at the end of the turn before.
# shellcheck disable=SC2016  # the $names are jq's
filter='$with as $e | .agent = $agent | .role = $role
  | ($pid != "" and (.pid | tostring) == $pid and .pid_began == $began) as $same | .pid = (if $pid == "" then null else ($pid | tonumber) end) | .pid_began = $began | .session = ($e.session_id // .session)
  | def waits: [$e.background_tasks[]? | select(.status == "running") | {type, what: (.command // .description // .name // "")[:200]}]
      + [$e.session_crons[]? | {type: "cron", what: (.prompt // "")[:200]} + (if .recurring == false then {once: true} else {} end)];
    def over($how; $why): .turn = ((.turn // {n: 1, by: "itself", began: now}) + {ended: now, how: $how, why: $why, waits: waits, said: ($e.last_assistant_message // null)})
      | if .handover != null and .handover.turn == .turn.n then .handover.said = .turn.said else . end;
  if $e.hook_event_name == "SessionStart" then
    # Not if a prompt of this very process came first, as start-lead.sh sends the brief right after the start.
    if $e.source == "startup" then if $same and .turn != null and .turn.ended == null then . else .turn = null | .handover = null | .owed = false | .asked = false | .cut = null end
    elif $e.source == "clear" then .turn = null | .handover = null | .owed = false | .asked = false | .user_wrote = now | .cut = null
    elif $e.source == "resume" and .turn != null then
      # Its background jobs ended with its process: if it waited for one of them, nothing would ever wake it. What comes
      # again and again goes on, unless the user closed it: that stops it. What comes once can be lost, as a wake-up of /loop is.
      # What was cut goes on by itself, if it was asked for, and the user has not written since. Nor one that was closed, however
      # often it is started again before its next turn.
      (.turn.waits // []) as $all | (.turn.left != null) as $left | (if $left then [] else $all | map(select(.type == "cron")) end) as $on
      | (if .turn.ended == null or .turn.how == "died"
          or (.turn.how == "done" and ($on != $all or any($on[]; .once)) and .handover.turn != .turn.n)
        then .turn += {ended: now, how: "cut"} else . end) | .turn.waits = $on
      | .cut = (if .turn.how == "cut" and .owed == true and ($left | not) then now else null end)
    else . end
  elif $e.hook_event_name == "UserPromptSubmit" then
    (.turn.waits // [] | map(select(.type == "cron"))) as $scheduled
    | ($e.prompt // "" | sub("^\\s*<pasted_content[^>]*>\\s*"; "")) as $text | [$scheduled[] | select(.what == $text[:200])] as $due
    # Words typed after something pasted are always from the user: a prompt sent through herdr has none.
    | ($e.prompt // "" | if test("^\\s*<pasted_content[^>]*>") and test("</pasted_content[^>]*>") then sub("[\\s\\S]*</pasted_content[^>]*>"; "") else "" end | test("\\S")) as $more
    | ($text | if $more then "user" elif test("^\\s*From the coordinator:") then "coordinator"
        elif test("^\\s*(<(task-notification|agent-message|system-reminder)|<<autonomous-loop|Another Claude session sent|Your claude\\.ai usage (limit has reset|is available again))") or $due != [] then "itself"
        elif $role == "worker" and test("^\\s*(From your lead:|You are a worker of )") then "lead" else "user" end) as $by
    | if .turn == null or .turn.ended != null then .turn = {n: ((.turn.n // 0) + 1), by: $by, began: now, ended: null, due: any($due[]; .once | not), waits: $scheduled}
      elif $by != "itself" then .turn += {by: $by, due: false} else . end
    | .cut = null
    | if $by == "coordinator" then .owed = true | .asked = false | .handover = null | .ordered = now | .answers = []
      elif $by == "lead" then .owed = true | .ordered = now
      elif $by == "user" then .owed = false | .user_wrote = now else . end
  elif $e.hook_event_name == "PostToolUse" then
    ([$e.tool_response | objects | .annotations][0]) as $notes
    | .answers = ((.answers // []) + [$e.tool_response | objects | .answers | objects | to_entries[] | .key as $q
        | {at: now, question: .key, answer: ([(.value | if type == "array" then join(", ") else tostring end), ($notes | objects | .[$q]? | objects | .notes // empty)] | join(" · "))}])[-20:]
  elif $e.hook_event_name == "SessionEnd" and .turn != null and $e.reason == "prompt_input_exit" then .turn.left = now
  elif $e.hook_event_name == "Stop" then over("done"; null) | if $role == "worker" and .turn.waits == [] then .owed = false else . end
  elif $e.hook_event_name == "StopFailure" then over("failed"; $e.error // null)
  elif $e.hook_event_name == "Interrupt" then over("stopped"; $e.reason // null)
  else . end'
agent=${TURN_FILE##*/}; agent=${agent%.json}
role=lead; [[ -z ${HEEL_WORKER:-} ]] || role=worker
failed=false
change() {
  turn_change "$TURN_FILE" "$1" "$input" --arg agent "$agent" --arg role "$role" --arg pid "${CLAUDE_PID:-}" --arg began "$([[ -z ${CLAUDE_PID:-} ]] || started "$CLAUDE_PID")" \
    || { failed=true; return 1; }
}

# note: what has happened goes into the file. If that can't be done, nobody is to go by what is there: it isn't so any more. It isn't
# tried a second time: the first may have waited long, and there are 20 seconds for all.
note() { { ! $failed && change "$filter"; } || turn_unknown "$TURN_FILE"; }

# held: whether the topic is on hold, as when the user talks with its lead.
held() {
  local tree branch
  tree=$(turn_tree "$TURN_FILE") && branch=$(git -C "$tree" branch --show-current 2>/dev/null) || return 1
  [[ -n $branch && $(git -C "$tree" config --get "branch.$branch.coordHold") == true ]]
}

if $begun; then
  sleep "${TURN_BEGUN_AFTER:-2}"
  how_to_start
  [[ $(jq -r .source <<<"$input") == resume && $(turn_read "$TURN_FILE" '.cut != null') == true ]] || exit 0
  # On hold it waits for a prompt, and wait-agent.sh says so. So it does without the setting Resume, as the coordinator does.
  if held || [[ $("$here/../heel-settings/settings.sh" get Resume 2>/dev/null) != on ]]; then turn_change "$TURN_FILE" '.cut = null' null; exit 0; fi
  # This wakes it, as a turn that Claude Code itself begins.
  echo "This session was started again while you were in the middle of what you were asked for. Background jobs and subagents of yours are gone, and so is a question that the user hadn't answered: ask it again. Look at what is there, and go on." >&2
  exit 2
fi

case $event in
  SessionStart|UserPromptSubmit|StopFailure|Interrupt) note ;;
  # Any other end of a session changes nothing that somebody goes by.
  SessionEnd) if [[ $(jq -r .reason <<<"$input") == prompt_input_exit ]]; then note; else change "$filter" || true; fi ;;
  PostToolUse) if [[ $(jq -r .tool_name <<<"$input") == AskUserQuestion ]]; then note; fi ;;
  Stop)
    # Not by stop_hook_active, which is also true for a turn that a hook began, as after a restart.
    if [[ $role == lead ]] \
      && [[ $(turn_now "$TURN_FILE" '.owed == true and .pid != null and (gave | not) and ((.turn.due and .handover != null and at_head) | not)
          and ((.asked // false) == false or (.asked != .turn.n and .handover != null and .handover.turn >= .asked))') == true ]] \
      && [[ $(jq '[.background_tasks[]? | select(.status == "running")] + [.session_crons[]? | select(.recurring == false)] | length' <<<"$input") == 0 ]] \
      && ! held && change '.asked = (.turn.n // 1)'; then
      # Only once that is written down, so that it can't go round in circles. As a note, which also has the turn go
      # on: a refusal would look like an error in the pane.
      say "$(jq -nc --arg handover "$here/handover.sh" '{hookSpecificOutput: {hookEventName: "Stop", additionalContext: "The coordinator waits for this topic, and only hears what you hand over at the end of a turn: an earlier handover no longer counts once you had another turn or commit. Run \($handover) ready, answered or stuck: without anything else it says what each needs. Then end your turn with your report in plain words again, as the user reads it here. If you aren'"'"'t finished, go on. If the user has to decide something, ask with the AskUserQuestion tool."}}')"
    fi
    note
    how_to_start ;;
esac
say
