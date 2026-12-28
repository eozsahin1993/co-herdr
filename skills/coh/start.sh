#!/usr/bin/env bash
# What /coh runs: starts the coordinator of the project in this folder, or
# brings it back, and says where it is. The `coh` command does the work;
# this only picks between:
#   - its workspace is open in herdr:       coh resume, which leaves a complete one alone
#   - its worktree is there, but not open:  opens it, then coh resume --fresh
#   - neither, in a git repository:         coh init
# Coordinators with a name of their own count too, and those started with --no-repo here.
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

# bring_back <name in herdr> <workspace> <label> [--fresh]
bring_back() {
  "$coordinator" resume "$1" --workspace "$2" ${4:+"$4"} || return 1
  echo "$1 runs in herdr workspace $3 ($2), and is ${1%-coord} on the phone"
}

# Those open in herdr: in a worktree of this repo, or in the folder itself.
open=$(herdr workspace list | jq -r --arg common "$common" --arg dir "$dir" '.result.workspaces[]
  | select((.label // "") | . == "coordinator" or endswith("-coord"))
  | if .worktree.is_linked_worktree == true then select(.worktree.repo_key == $common) else . end
  | "\(.workspace_id)|\(.label)|\(if .worktree.is_linked_worktree == true then .worktree.checkout_path else "" end)"') \
  || die "herdr didn't list its workspaces, so nothing was started."
found=false left=0
while IFS='|' read -r ws label path; do
  [[ -n $ws ]] || continue
  who=$label
  if [[ -n $path ]]; then who=$(git -C "$path" branch --show-current 2>/dev/null || true)
  else
    # The main checkout of a repo named like my-coord is no coordinator.
    [[ -z $common || $label != "$(basename "$dir")" ]] || continue
    herdr pane list --workspace "$ws" | jq -e --arg dir "$dir" 'any(.result.panes[]; .cwd == $dir)' >/dev/null || continue
  fi
  [[ $who =~ ^[a-z][a-z0-9_-]*-coord$ ]] || continue
  found=true
  bring_back "$who" "$ws" "$label" </dev/null || left=1
done <<<"$open"
if $found; then exit "$left"; fi

[[ -n $common ]] || die "Nothing was started: $dir isn't a git repository. For a code project, make it one in a terminal (git init, and a first commit), then type /coh in Claude again. For a folder without code, such as notes, run in a terminal: coh --no-repo <name> $(printf %q "$dir")"
git -C "$dir" rev-parse --quiet --verify 'HEAD^{commit}' >/dev/null \
  || die "Nothing was started: the repository in $dir has no commit yet, and the coordinator's worktree needs one. Commit something, then type /coh in Claude again."

# Its worktree, when only its workspace was closed.
closed=() path=""
while IFS= read -r line; do
  case $line in
    "worktree "*) path=${line#worktree } ;;
    "branch refs/heads/"*)
      who=${line#branch refs/heads/}
      if [[ $who =~ ^[a-z][a-z0-9_-]*-coord$ && -d $path && $path != "$dir" ]]; then closed+=("$who"); fi ;;
  esac
done < <(git -C "$dir" worktree list --porcelain)
if [[ ${#closed[@]} -gt 1 ]]; then
  echo "Nothing was started: this project has more than one coordinator, and none is open in herdr. Open the one you want, in a terminal:" >&2
  for who in "${closed[@]}"; do
    echo "  herdr worktree open --cwd $(printf %q "$dir") --branch $who --label $who --no-focus && coh resume $who --fresh" >&2
  done
  exit 1
fi
if [[ ${#closed[@]} -eq 1 ]]; then
  who=${closed[0]}
  opened=$(herdr worktree open --cwd "$dir" --branch "$who" --label coordinator --no-focus) \
    || die "herdr couldn't open the worktree of $who, so nothing was started."
  pane=$(jq -er '.result.root_pane.pane_id' <<<"$opened") || die "unexpected herdr reply: $opened"
  # Its shell needs a moment, and resume leaves a pane alone that isn't at its prompt.
  for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
    if herdr pane process-info --pane "$pane" 2>/dev/null | jq -e '.result.process_info
      | .shell_pid == .foreground_process_group_id and (.foreground_processes | length == 1)' >/dev/null; then break; fi
    sleep 0.5
  done
  # Nothing runs there, so --fresh can only add: it still continues the conversation, if there is one.
  bring_back "$who" "$(jq -r '.result.workspace.workspace_id' <<<"$opened")" coordinator --fresh
  exit
fi

"$coordinator" init "$dir"
