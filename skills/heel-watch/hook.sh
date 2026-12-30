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
# A lead that ends its turn without handing over is sent back, once for each time the coordinator wrote, and
# once more only if it did hand over then and has gone on since, but not each time that a schedule of its own
# begins a turn without a new commit. Never if the user wrote to it since the coordinator did, if a job of its
# own still runs or a wake-up is due, or if the topic is on hold.
# In doubt it does nothing, and it never fails: the agent goes on without it.
#
# The program does it: dashboard/src/hook/.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"

# Without the program, as after a `git pull` that changed it, nobody writes down that the user wrote, and a merge goes by that. So
# until it's here, the file says that nobody knows, also if this is ended before that.
if [[ ! -x $program && -s ${TURN_FILE:-} ]]; then
  input=$(cat) kept=$(cat "$TURN_FILE")
  if [[ $input == *UserPromptSubmit* ]]; then : >"$TURN_FILE"; fi
  "$program_dir/fetch.sh" >&2 || exit 1
  if [[ ! -s $TURN_FILE ]]; then printf '%s\n' "$kept" >"$TURN_FILE"; fi
  run_program hook "$@" <<<"$input"
fi
run_program hook "$@"
