# shellcheck shell=bash disable=SC2154,SC2034
# Shared by test-turns.sh and test-handover.sh, on top of lib.sh, which sets root, repo, path and out.

watch="$root/skills/heel-watch"
hook="$watch/hook.sh" handover="$watch/handover.sh" wait_agent="$watch/wait-agent.sh"

export WAIT_DEAD=0  # herdr's fake knows at once who is gone

# lead [<status>]: the lead feat-x on feat/x in its worktree, with the hook, and a process that lives: this one.
lead() {
  worktree feat/x; cd "$path" || exit 1
  agent w1 feat-x "${1:-idle}"
  export CLAUDE_PID=$$ TURN_FILE="$repo/.git/worktrees/feat-x/turns/feat-x.json"
  event SessionStart '{source: "startup"}'
}
# event <name> [<jq object>]: the hook gets that event. What it answers is in $out.
event() { run "$hook" < <(jq -nc --arg name "$1" "{hook_event_name: \$name} + ${2:-{\}}"); [[ $status -eq 0 ]] || fail "the hook failed on $1: $out"; }
prompt() { event UserPromptSubmit "{prompt: $(jq -n --arg text "$1" '$text')}"; }
now_is() { : >"$FAKE/agents"; agent w1 feat-x "$1"; }  # its state in herdr
itself() { prompt "<task-notification>it ended</task-notification>"; }  # a job of its own is over
# killed: its process is gone, and nothing wrote that down.
killed() { ( exit ) & local gone=$!; wait "$gone"; jq -c --argjson pid "$gone" '.pid = $pid' "$TURN_FILE" >"$T/killed"; mv "$T/killed" "$TURN_FILE"; }
# mark: something had to be written down and couldn't.
mark() { bash -c 'source "$0"; turn_unknown "$1"' "$watch/turn.sh" "${1:-$TURN_FILE}"; }
asks() { prompt "From the coordinator: ${1:-do it}"; }
stop() { event Stop "{stop_hook_active: false, last_assistant_message: \"${1:-All done.}\", background_tasks: ${2:-[]}, session_crons: []}"; }
sent_back() { [[ $(jq -r .hookSpecificOutput.hookEventName <<<"$out" 2>/dev/null) == Stop ]] || fail "it wasn't sent back: $out"; has "handover.sh ready, answered or stuck"; }
let_go() { equals "$out" ""; }
kept() { jq -c "$1" "$TURN_FILE"; }
job='[{type: "shell", status: "running", command: "npm test"}]'
