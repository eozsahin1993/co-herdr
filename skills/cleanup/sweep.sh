#!/usr/bin/env bash
# List the herdr worker worktrees of the repo you run it in, each marked:
#   done  nothing open: removable
#   keep  an open pull request, a working worker or its background job,
#         uncommitted files, or a branch with nothing committed yet
#   ask   commits that are in no merged pull request and not in the default
#         branch: only the user can say they're abandoned
# and remove the ones you name, each only if it is still "done" then.
#
#   sweep.sh                          list
#   sweep.sh --remove <workspace>...  remove: worktree, its worker, local and remote branch
#
# The main checkout, the worktree you run it from, any coordinator's (a
# workspace labelled coordinator or <name>-coord) and the general session's
# (labelled general) are never listed. Whether
# something still waits on the user (a question, a design to look at) is for
# you to judge before naming a worktree to --remove.
set -euo pipefail

remove=false
if [[ ${1:-} == --remove ]]; then remove=true; shift; [[ $# -ge 1 ]] || { echo "usage: sweep.sh [--remove <workspace>...]" >&2; exit 2; }; fi

common=$(git rev-parse --path-format=absolute --git-common-dir)
here=$(git rev-parse --show-toplevel)
repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner)
default=$(git symbolic-ref --quiet --short refs/remotes/origin/HEAD 2>/dev/null || true)
default=${default#origin/}
default=${default:-$(gh repo view --json defaultBranchRef --jq .defaultBranchRef.name)}
git fetch --quiet --prune origin

# One line per linked worktree of this repo: workspace id, agent status, path, label.
worktrees() {
  herdr workspace list | jq -r --arg common "$common" --arg here "$here" '
    .result.workspaces[]
    | select(.worktree.is_linked_worktree == true and .worktree.repo_key == $common and .worktree.checkout_path != $here and ((.label // "") | (endswith("-coord") or . == "coordinator" or . == "general") | not))
    | [.workspace_id, (.agent_status // "none"), .worktree.checkout_path, .label] | @tsv'
}

# Whether a pane of workspace $1 shows an agent with background shells still
# running: a worker can be idle while its long job runs.
background() {
  local pane
  for pane in $(herdr pane list --workspace "$1" | jq -r '.result.panes[].pane_id'); do
    herdr pane read "$pane" --source visible 2>/dev/null | grep -qE 'shells? still running|[0-9]+ shells?( ·|$)' && return 0
  done
  return 1
}

# Prints "<verdict>\t<branch>\t<reason>" for workspace $1, whose agent status is $2, at $3.
classify() {
  local ws=$1 status=$2 path=$3 branch shown head open merged_head
  branch=$(git -C "$path" branch --show-current)
  shown=${branch:-(detached)}  # never empty: an empty field is lost when the line is read back
  head=$(git -C "$path" rev-parse HEAD)
  if [[ $status == working ]]; then printf 'keep\t%s\tits worker is working\n' "$shown"; return; fi
  if background "$ws"; then printf 'keep\t%s\tits worker has a background job running\n' "$shown"; return; fi
  if [[ -n $(git -C "$path" status --porcelain) ]]; then printf 'keep\t%s\tuncommitted files\n' "$shown"; return; fi
  if [[ -n $branch ]]; then
    open=$(gh pr list -R "$repo" --state open --head "$branch" --json number --jq '.[0].number // empty')
    if [[ -n $open ]]; then printf 'keep\t%s\tpull request #%s is open\n' "$shown" "$open"; return; fi
  fi
  if [[ -z $branch ]]; then printf 'keep\t%s\tdetached HEAD: look at it yourself\n' "$shown"; return; fi
  if git -C "$path" merge-base --is-ancestor "$head" "origin/$default"; then
    # A branch whose only reflog entry is its creation has had no work yet:
    # a worker just started, or not briefed yet. Its HEAD is in the default
    # branch only because nothing was committed.
    if [[ $(git -C "$path" reflog show --format=%H "refs/heads/$branch" 2>/dev/null | wc -l) -le 1 ]]; then
      printf 'keep\t%s\tnothing committed yet\n' "$shown"; return
    fi
    printf 'done\t%s\tall in %s\n' "$shown" "$default"; return
  fi
  if [[ -n $branch ]]; then
    merged_head=$(gh pr list -R "$repo" --state merged --head "$branch" --json number,headRefOid \
      --jq "map(select(.headRefOid == \"$head\")) | .[0].number // empty")
    if [[ -n $merged_head ]]; then printf 'done\t%s\tpull request #%s is merged\n' "$shown" "$merged_head"; return; fi
  fi
  printf 'ask\t%s\tcommits in no merged pull request\n' "$shown"
}

if ! $remove; then
  worktrees | while IFS=$'\t' read -r ws status path label; do
    IFS=$'\t' read -r verdict branch reason < <(classify "$ws" "$status" "$path")
    printf '%-5s %-6s %-36s %-40s %s\n' "$verdict" "$ws" "$label" "$branch" "$reason"
  done
  exit 0
fi

listing=$(worktrees)
for ws in "$@"; do
  line=$(awk -F'\t' -v ws="$ws" '$1 == ws' <<<"$listing")
  [[ -z $line ]] && { echo "$ws: not a worker worktree of this repo, left alone"; continue; }
  IFS=$'\t' read -r _ status path label <<<"$line"
  IFS=$'\t' read -r verdict branch reason < <(classify "$ws" "$status" "$path")
  if [[ $verdict != "done" ]]; then echo "$ws $label: $verdict ($reason), left alone"; continue; fi
  herdr worktree remove --workspace "$ws" >/dev/null
  msg="$ws $label: removed"
  if [[ -n $branch ]]; then
    git branch -d "$branch" >/dev/null 2>&1 && msg+=", local branch deleted"
    if git ls-remote --exit-code --heads origin "$branch" >/dev/null 2>&1; then
      gh api -X DELETE "repos/$repo/git/refs/heads/$branch" >/dev/null 2>&1 && msg+=", remote branch deleted"
    fi
  fi
  echo "$msg"
done
