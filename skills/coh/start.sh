#!/usr/bin/env bash
# What /coh runs: starts the coordinator of the project in this folder, or
# brings it back, and says where it is. The `coh` command does the work;
# this only picks between bringing back what is there, as ../../bin/existing.sh says, and, where
# there is nothing yet, coh init. That is only for a git repository here.
# With report, usage or settings, as in /coh report, it starts nothing: it opens that
# pane of the dashboard if it was closed, and prints what it shows as a list for the chat.
set -euo pipefail

die() { echo "$*" >&2; exit 1; }

# The command of the same checkout as this skill, also when that isn't on PATH.
coordinator="$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../bin/coh"
[[ -x $coordinator ]] || die "Can't find the coh command beside this skill: in a terminal, run co-herdr's install.sh again."
if [[ $# -gt 0 ]]; then
  # shellcheck source=dashboard/workspace.sh
  source "$(dirname "$coordinator")/../dashboard/workspace.sh"
  if [[ $# -eq 1 ]] && { is_tile "$1" || [[ $1 == settings || $1 == config ]]; }; then exec "$coordinator" "$1" --chat; fi
  die "Nothing was started: in Claude, type /coh to start the coordinator, /coh report or /coh usage for a pane of its dashboard, /coh settings, /coh kickoff <topic>, /coh cleanup or, to a coordinator, /coh yourself <task>."
fi
[[ ${HERDR_ENV:-} == 1 ]] || die "Nothing was started: this session isn't in herdr. Open the project in herdr, start claude in a pane there, and type /coh in Claude."
# As in bin/coh: a size to compact at in this session isn't meant for whom this starts.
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

[[ -n $common ]] || die "Nothing was started: $dir isn't a git repository. For a code project, make it one in a terminal (git init, and a first commit), then type /coh in Claude again. For a folder without code, such as notes, run in a terminal: coh --no-repo <name> $(printf %q "$dir")"
git -C "$dir" rev-parse --quiet --verify 'HEAD^{commit}' >/dev/null \
  || die "Nothing was started: the repository in $dir has no commit yet, and the coordinator's worktree needs one. Commit something, then type /coh in Claude again."

"$coordinator" init "$dir"
