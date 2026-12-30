#!/usr/bin/env bash
# Every hour, remove the worktrees that sweep.sh calls "done", while the Claude
# session that started it lives. It costs no tokens.
#
#   sweep-loop.sh     starts it, and returns at once
#
# Run it from inside the repo with the Bash tool, in the foreground. The loop
# detaches itself rather than being one of Claude Code's own background commands:
# on some accounts those wake the model when they stay silent. It ends by itself
# when the session does, and starting it again is harmless: one runs per session,
# and only one per repo sweeps. The others stand by, and one of them takes over
# when that session ends. What it did is in ~/.config/heel/state/<project>.sweep.log.
#
# In seconds: SWEEP_EVERY (3600) between rounds, SWEEP_TICK (15) between looks
# at whether the session still lives, SWEEP_LIMIT (900) for one round.
#
# The program does it: dashboard/src/hourly/.
set -euo pipefail

# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program sweep-loop.sh "$@"
