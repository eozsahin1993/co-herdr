#!/usr/bin/env bash
# Claude Code's hook for the turns of a lead or a worker, and the only one it gets from Heel besides
# the coordinator's guard: agents/claude-starts.rs gives it to each session it starts. It reads JSON on stdin.
# First the heel-review skill's hook.sh has its say, as a review may have ended. Then it writes down
# what dashboard/src/shared/turn.rs describes, in $TURN_FILE. Without that, as in a coordinator, there is only the first.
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
# A lead that ends its turn without handing over is sent back, once for each time the coordinator wrote, and
# once more only if it did hand over then and has gone on since, but not each time that a schedule of its own
# begins a turn without a new commit. Never if the user wrote to it since the coordinator did, if a job of its
# own still runs or a wake-up is due, or if the topic is on hold.
# What the agent was told with tell-agent.sh counts as read once it's in a prompt. If it couldn't be typed into its pane, or was lost
# there, the agent gets it from here: with the next prompt or answer, or at the end of the turn, which goes on with it then.
# In doubt it does nothing, and the agent goes on without it.
#
# The program does it: dashboard/src/hook/. While it isn't there, as after a `git pull` that changed it, the one from before does. If none
# can, this leaves a mark wherever something should have been written down, and waits some seconds for the program, which writes it down as of
# then. If it doesn't come, the mark stays: nobody knows, and no merge goes by what was there before. The program goes on from there as if
# the user had just written. And this fails, so that the user sees why, once for each try to get it.
set -euo pipefail
# Nothing ends it halfway, as when the session ends. The program sees to that itself as soon as it runs.
[[ ${1:-} == begun ]] || trap '' HUP INT TERM
here=$(CDPATH='' cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=dashboard/binary.sh
source "$here/../../dashboard/binary.sh"
if [[ -x $program ]]; then run_program hook "$@"; fi

input=$(cat)
# shellcheck source=bin/before.sh
source "$here/../../bin/before.sh"
fetches() { if [[ $input == *'"SessionStart"'* ]]; then fetch_again; else fetch_later; fi; }
# shellcheck disable=SC2329  # from_before calls it
does() { "$1" hook <<<"$input" 2>/dev/null; }
# begins: the same beside a session that has just begun. With 2 it wakes that, and says why: any other fault is of one that doesn't know how.
# shellcheck disable=SC2329
begins() { how=0; said=$("$1" hook begun <<<"$input" 2>&1) || how=$?; [[ $how == [02] ]]; }

if [[ ${1:-} == begun ]]; then
  # It comes only once, and has the time to get the new one. For a coordinator it has to: that comes back with `heel resume`.
  if [[ -z ${TURN_FILE:-} ]] || ! from_before begins; then
    # If it can't be had, this says what to run for it. That isn't this hook, as run_program would say by itself.
    "$program_dir/fetch.sh" >&2 || exit 1
    run_program hook begun <<<"$input"
  fi
  fetches
  if [[ -n $said ]]; then printf '%s\n' "$said" >&2; fi
  exit "$how"
fi
if from_before does; then fetches; exit 0; fi

# unknown: leaves the mark, as in dashboard/src/ask/turns.rs: a file beside it, for which it needs no lock, and which says that this process
# waits. If that can't be either, as on a full disk, its file is emptied. Fails if there is nothing to write down.
unknown() {
  [[ -n ${TURN_FILE:-} && ( -z ${HEEL_ONLY_IN:-} || $TURN_FILE == "$HEEL_ONLY_IN"/* ) ]] || return 1
  [[ $(jq '(.agent_id or .hook_event_name == "SubagentStop" or (.hook_event_name == "PostToolUse" and .tool_name != "AskUserQuestion")
    or (.hook_event_name == "SessionEnd" and .reason != "prompt_input_exit"))' <<<"$input" 2>/dev/null) != true ]] || return 1
  mark=$({ umask 077; mkdir -p "${TURN_FILE%/*}" || true; mktemp "$TURN_FILE.unknown.waits-$$.XXXXXX"; } 2>/dev/null) \
    || { mark=""; : >"$TURN_FILE"; } 2>/dev/null || true
}
# First of all the mark, as anything can end this from here on. The program writes that down as of then, and takes the mark away.
if unknown; then
  fetches
  if comes; then run_program hook ${mark:+waited "${mark##*.unknown.}"} <<<"$input"; fi
else
  # Only a review can have ended.
  fetches
  said=$("$here/../heel-review/hook.sh" <<<"$input" 2>/dev/null) || said=""
  if [[ -n $said ]]; then printf '%s\n' "$said"; exit 0; fi
fi
if [[ -x $program ]] || grep -qx said "$program_dir/bin/tried" 2>/dev/null; then exit 0; fi
if { echo said >>"$program_dir/bin/tried"; } 2>/dev/null; then
  # It isn't to count for longer than that it failed: in between each event would wait for nothing.
  touch -r "$program_dir/bin/failed" "$program_dir/bin/tried" 2>/dev/null || true
else
  # Nothing can be noted there, so it goes by the marks: one from before this says that the user has read it. What leaves none says nothing,
  # as all that a coordinator does: each script that it runs says that the program is missing.
  marks=("${TURN_FILE:-}".unknown.*)
  if [[ -z ${mark+left} || ${#marks[@]} -gt 1 ]]; then exit 0; fi
fi
echo "Heel: its program is missing, so nobody knows what happens in this session. This gets it, or says why it can't: $program_dir/fetch.sh" >&2
exit 1
