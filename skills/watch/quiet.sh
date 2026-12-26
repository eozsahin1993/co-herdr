#!/usr/bin/env bash
# List the workers of the repo you run it in that have gone quiet: idle, done
# or unknown for a while with no background job of their own, or blocked at
# all. Each line: the worker, its status, minutes in it, and its open pull
# request, if any. Coordinators and the general session aren't workers, and are
# left out.
#
#   quiet.sh [--minutes <n>]     quiet for at least n minutes (default 60)
#   quiet.sh --all               every worker, quiet or not
#
# herdr reports no times, so this keeps when it first saw each status in
# ~/.claude/herdr-coord/state/<project>.tsv: run it once to start the clock.
set -euo pipefail

minutes=60 all=false
while [[ $# -gt 0 ]]; do
  case $1 in
    --minutes) minutes=${2:?}; shift 2 ;;
    --all) all=true; shift ;;
    *) echo "usage: quiet.sh [--minutes <n>] [--all]" >&2; exit 2 ;;
  esac
done

common=$(git rev-parse --path-format=absolute --git-common-dir)
here=$(git rev-parse --show-toplevel)
project=$(basename "$(dirname "$common")")
state="$HOME/.claude/herdr-coord/state/$project.tsv"
mkdir -p "$(dirname "$state")"
touch "$state"
now=$(date +%s)

# Whether a pane of workspace $1 shows an agent with background shells still running.
background() {
  local pane
  for pane in $(herdr pane list --workspace "$1" | jq -r '.result.panes[].pane_id'); do
    herdr pane read "$pane" --source visible 2>/dev/null | grep -qE 'shells? still running|[0-9]+ shells?( ·|$)' && return 0
  done
  return 1
}

workspaces=$(herdr workspace list | jq -r --arg common "$common" --arg here "$here" '
  .result.workspaces[]
  | select(.worktree.is_linked_worktree == true and .worktree.repo_key == $common and .worktree.checkout_path != $here and ((.label // "") | (endswith("-coord") or . == "coordinator" or . == "general") | not))
  | [.workspace_id, .worktree.checkout_path] | @tsv')
agents=$(herdr agent list | jq -r '.result.agents[] | [.workspace_id, (.name // "-"), .agent_status, .state_change_seq] | @tsv')

next=$(mktemp)
while IFS=$'\t' read -r ws path; do
  [[ -n $ws ]] || continue
  while IFS=$'\t' read -r aws name status seq; do
    [[ $aws == "$ws" ]] || continue
    # When this status was first seen: kept while the state hasn't changed.
    since=$(awk -F'\t' -v ws="$ws" -v name="$name" -v seq="$seq" \
      '$1 == ws && $2 == name && $3 == seq { print $4; exit }' "$state")
    since=${since:-$now}
    printf '%s\t%s\t%s\t%s\n' "$ws" "$name" "$seq" "$since" >>"$next"
    age=$(( (now - since) / 60 ))
    branch=$(git -C "$path" branch --show-current 2>/dev/null || true)
    pr=""
    [[ -n $branch ]] && pr=$(gh pr list --state open --head "$branch" --json number --jq '.[0].number // empty' 2>/dev/null || true)
    quiet=false
    case $status in
      blocked) quiet=true ;;
      idle|done|unknown) (( age >= minutes )) && ! background "$ws" && quiet=true ;;
    esac
    if $quiet || $all; then
      printf '%-32s %-8s %5s min  %s\n' "$name" "$status" "$age" "${pr:+#$pr}"
    fi
  done <<<"$agents"
done <<<"$workspaces"
mv "$next" "$state"
