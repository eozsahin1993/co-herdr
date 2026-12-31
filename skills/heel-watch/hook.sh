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
# In doubt it does nothing, and the agent goes on without it. It fails only if the program is missing and can't be fetched. It says so
# once in two minutes. In between it doesn't ask for it again, unless a session begins, and only leaves its marks.
#
# The program does it: dashboard/src/hook/.
set -euo pipefail
# Nothing ends it halfway, as when the session ends. The program sees to that itself as soon as it runs.
[[ ${1:-} == begun ]] || trap '' HUP INT TERM
here=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=dashboard/binary.sh
source "$here/../../dashboard/binary.sh"

# Without the program, as after a `git pull` that changed it, nobody can write down what the user says until it's fetched. That takes a
# while and can fail, and a merge goes by it. So first of all that leaves a mark: nobody knows. The program goes on from there as if the
# user had just written. Anything else that it would have written down leaves one only if the program can't be had, or this is ended before.
if [[ ! -x $program && ${1:-} != begun ]]; then
  input=$(cat)
  # As in dashboard/src/ask/turns.rs: a file beside it, for which it needs no lock. If that can't be either, as on a full disk, it's emptied.
  unknown() (
    [[ -n ${TURN_FILE:-} && ( -z ${HEEL_ONLY_IN:-} || $TURN_FILE == "$HEEL_ONLY_IN"/* ) ]] || exit 0
    umask 077; mkdir -p "${TURN_FILE%/*}" 2>/dev/null || true
    { mktemp "$TURN_FILE.unknown.XXXXXX" >/dev/null && : >>"$TURN_FILE"; } 2>/dev/null || { : >"$TURN_FILE"; } 2>/dev/null || true
  )
  what=$(jq -r 'if .agent_id or .hook_event_name == "SubagentStop" or (.hook_event_name == "PostToolUse" and .tool_name != "AskUserQuestion")
      or (.hook_event_name == "SessionEnd" and .reason != "prompt_input_exit") then "nothing"
    elif (.hook_event_name == "UserPromptSubmit" and (.prompt | test("^\\s*<task-notification") | not)) or .tool_name == "AskUserQuestion" or .source == "clear" then "word"
    else "turn" end' <<<"$input" 2>/dev/null) || what=""
  case $what in nothing|turn) ;; *) unknown ;; esac
  failed() { [[ $what != turn ]] || unknown; }
  # The download can take longer than Claude Code waits. So it runs in the background, as bash hears a signal only between two commands,
  # and in a group of its own (set -m), so that all of it can be ended. If the program runs by then, it finishes in a moment, and what it
  # asks isn't ended before that: without an answer it would write down something else.
  # shellcheck disable=SC2329  # the trap calls it
  ends() {
    trap '' HUP INT TERM
    pid=${pid:-${!:-}}  # it may have just begun
    if [[ -n $pid ]]; then
      kill "$pid" 2>/dev/null || true
      local how=0; wait "$pid" 2>/dev/null || how=$?
      kill -- "-$pid" 2>/dev/null || true
      [[ $how -ne 0 ]] || exit 0
    fi
    failed
    exit 1
  }
  pid=""; trap ends HUP INT TERM
  set -m
  ( # A review comes first, as with the program: if that is missing, an earlier ok must not count any more.
    answer=$("$here/../heel-review/hook.sh" <<<"$input" 2>/dev/null) || answer=""
    if [[ -n $answer ]]; then
      [[ $(jq -r .decision <<<"$answer" 2>/dev/null) == block ]] || failed  # if it sends a reviewer back, the turn goes on
      printf '%s\n' "$answer"; exit 0
    fi
    # Not as a session begins, which is only once: one that a restart has cut off would never go on.
    if [[ $input != *'"SessionStart"'* ]] && fetch_failed; then failed; exit 0; fi
    run_program hook "$@" <<<"$input" ) & pid=$!
  set +m
  wait "$pid" && exit 0 || status=$?
  failed
  exit "$status"
fi
run_program hook "$@"
