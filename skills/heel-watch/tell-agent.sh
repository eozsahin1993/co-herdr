#!/usr/bin/env bash
# Tell a lead something, or as a lead one of your workers, and hear whether it has read it.
#
#   tell-agent.sh <agent> '<text>'
#   tell-agent.sh <agent> - <<'END'      a longer one, from stdin
#
# It puts "From the coordinator:" before it, or "From your lead:" if a lead runs it, and types it into the
# agent's pane. It says what came of that:
#   has read it        its hook has seen it
#   is working         it reads it between two steps, or right after this turn
#   is blocked         herdr can't type there now. It's kept, and the agent gets it as soon as it goes on, such as
#                      with the user's answer to its question, which stays open until then
# It fails if the agent isn't there, if herdr can't do it, or if an idle agent hasn't read it after 10 seconds.
# Until it's read, wait-agent.sh waits for that too, and says so if it doesn't come.
#
# The program does it: dashboard/src/tell_agent/.
set -euo pipefail
# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../dashboard/binary.sh"
run_program tell-agent "$@"
