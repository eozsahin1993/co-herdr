#!/usr/bin/env bash
# What /heel runs: starts the coordinator of the project in this folder, or
# brings it back, and says where it is. The `heel` command does the work;
# this only picks between bringing back what is there, as ../../bin/existing.sh says, and, where
# there is nothing yet, heel init. That is only for a git repository here.
# With report, usage or settings, as in /heel report, it starts nothing: it opens that
# pane of the dashboard if it was closed, and prints what it shows as a list for the chat.
set -euo pipefail

die() { echo "$*" >&2; exit 1; }

# The command of the same checkout as this skill, also when that isn't on PATH.
coordinator="$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../bin/heel"
[[ -x $coordinator ]] || die "Can't find the heel command beside this skill: in a terminal, run Heel's install.sh again."
if [[ $# -gt 0 ]]; then
  # shellcheck source=dashboard/workspace.sh
  source "$(dirname "$coordinator")/../dashboard/workspace.sh"
  if [[ $# -eq 1 ]] && { is_tile "$1" || [[ $1 == settings || $1 == config ]]; }; then exec "$coordinator" "$1" --chat; fi
  die "Nothing was started: in Claude, type /heel to start the coordinator, /heel report or /heel usage for a pane of its dashboard, /heel settings, /heel kickoff <topic>, /heel cleanup or, to a coordinator, /heel yourself <task>."
fi
[[ ${HERDR_ENV:-} == 1 ]] || die "Nothing was started: this session isn't in herdr. Open the project in herdr, start claude in a pane there, and type /heel in Claude."
# As in bin/heel: a size to compact at in this session isn't meant for whom this starts.
# shellcheck source=agents/load.sh
source "$(dirname "$coordinator")/../agents/load.sh"
use_agent "$coordinator_agent"
agent_clean_env

dir=$(pwd -P) common=""
if common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null); then dir=$(cd "$(dirname "$common")" && pwd -P); fi

# shellcheck source=bin/existing.sh
source "$(dirname "$coordinator")/existing.sh"
status=0
bring_back_existing "$dir" "$common" || status=$?
[[ $status -eq 2 ]] || exit "$status"

[[ -n $common ]] || die "Nothing was started: $dir isn't a git repository. For a code project, make it one in a terminal (git init, and a first commit), then type /heel in Claude again. For a folder without code, such as notes, run in a terminal: heel --no-repo <name> $(printf %q "$dir")"
git -C "$dir" rev-parse --quiet --verify 'HEAD^{commit}' >/dev/null \
  || die "Nothing was started: the repository in $dir has no commit yet, and the coordinator's worktree needs one. Commit something, then type /heel in Claude again."

"$coordinator" init "$dir"
