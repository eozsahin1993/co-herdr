# shellcheck shell=bash
# Sourced by wait-agent.sh and the heel-cleanup skill's sweep.sh, so both agree on what a running background job looks like.
# The program knows it from agents/ too, for quiet.sh.

# shellcheck source=agents/load.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../agents/load.sh"

# shows_background_job [<kind of agent>]: whether the screen on stdin shows a background job
# still running: an agent can be idle while its long job runs. How that looks is the
# agent's own. In a subshell, so that the next one can be of another kind. If that
# can't be loaded it says yes, as a missed job can get its worktree removed.
shows_background_job() (use_agent_seen "${1:-}" || exit 0; agent_shows_background_job)
