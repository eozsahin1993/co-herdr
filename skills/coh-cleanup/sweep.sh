#!/usr/bin/env bash
# List the worktrees of the topics of the repo you run it in, each marked:
#   done  nothing open: removable
#   keep  an open pull request, a working or blocked agent or its background
#         job, uncommitted files, a hold, or a branch with nothing committed yet
#   ask   commits that are in no merged pull request and not in the default
#         branch: only the user can say they're abandoned
# and remove the ones you name, each only if it is still "done" then.
#
#   sweep.sh                          list
#   sweep.sh --remove <workspace>...  remove: worktree, its agents, local and remote branch
#   sweep.sh --remove-done            remove every "done" one whose agents are
#                                     idle, done or gone; for sweep-loop.sh
#
# The main checkout, the worktree you run it from, any coordinator's (a
# workspace labelled coordinator or <name>-coord) and the general session's
# (labelled general) are never listed. Whether something still waits on the
# user (a design to look at, a talk with its lead) is for you to judge before
# naming a worktree to --remove. To keep one from --remove-done too, put a hold on
# its branch, as leads do: git config branch.<branch>.coordHold true
set -euo pipefail
# shellcheck source=skills/coh-watch/background-job.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../coh-watch/background-job.sh"

usage() { echo "usage: sweep.sh [--remove <workspace>... | --remove-done]" >&2; exit 2; }
mode=list
case ${1:-} in
  "") ;;
  --remove) mode=remove; shift; [[ $# -ge 1 ]] || usage ;;
  --remove-done) mode=remove-done; [[ $# -eq 1 ]] || usage ;;
  *) usage ;;
esac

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

# Whether a pane of workspace $1 shows an agent with a background job, or can't be read.
background() {
  local panes pane kind shown
  panes=$(herdr pane list --workspace "$1" | jq -r '.result.panes[] | "\(.pane_id) \(.agent // "-")"') || return 0
  while IFS=' ' read -r pane kind; do  # its caller has set IFS to a tab
    [[ -n $pane ]] || continue
    shown=$(herdr pane read "$pane" --source visible 2>/dev/null </dev/null) || return 0
    shows_background_job "$kind" <<<"$shown" && return 0
  done <<<"$panes"
  return 1
}

# Prints "<verdict>\t<branch>\t<reason>" for workspace $1, whose agent status is $2, at $3.
# Prints nothing if git or GitHub can't say: no answer must never read as "done".
classify() {
  local ws=$1 status=$2 path=$3 branch shown head changes open merged_head
  branch=$(git -C "$path" branch --show-current) || return 1
  shown=${branch:-(detached)}  # never empty: an empty field is lost when the line is read back
  head=$(git -C "$path" rev-parse HEAD) || return 1
  if [[ $status == working ]]; then printf 'keep\t%s\tits lead or a worker is working\n' "$shown"; return; fi
  if [[ $status == blocked ]]; then printf 'keep\t%s\tits lead or a worker is blocked: it waits on an answer\n' "$shown"; return; fi
  if background "$ws"; then printf 'keep\t%s\tits lead or a worker has a background job running\n' "$shown"; return; fi
  changes=$(git -C "$path" status --porcelain) || return 1
  if [[ -n $changes ]]; then printf 'keep\t%s\tuncommitted files\n' "$shown"; return; fi
  if [[ -n $branch ]]; then
    if [[ $(git config --get "branch.$branch.coordHold") == true ]]; then printf 'keep\t%s\ton hold\n' "$shown"; return; fi
    open=$(gh pr list -R "$repo" --state open --head "$branch" --json number --jq '.[0].number // empty') || return 1
    if [[ -n $open ]]; then printf 'keep\t%s\tpull request #%s is open\n' "$shown" "$open"; return; fi
  fi
  if [[ -z $branch ]]; then printf 'keep\t%s\tdetached HEAD: look at it yourself\n' "$shown"; return; fi
  if git -C "$path" merge-base --is-ancestor "$head" "origin/$default"; then
    # A branch whose only reflog entry is its creation has had no work yet:
    # a lead just started, or not briefed yet. Its HEAD is in the default
    # branch only because nothing was committed.
    if [[ $(git -C "$path" reflog show --format=%H "refs/heads/$branch" 2>/dev/null | wc -l) -le 1 ]]; then
      printf 'keep\t%s\tnothing committed yet\n' "$shown"; return
    fi
    printf 'done\t%s\tall in %s\n' "$shown" "$default"; return
  fi
  if [[ -n $branch ]]; then
    merged_head=$(gh pr list -R "$repo" --state merged --head "$branch" --json number,headRefOid \
      --jq "map(select(.headRefOid == \"$head\")) | .[0].number // empty") || return 1
    if [[ -n $merged_head ]]; then printf 'done\t%s\tpull request #%s is merged\n' "$shown" "$merged_head"; return; fi
  fi
  printf 'ask\t%s\tcommits in no merged pull request\n' "$shown"
}

# remove <workspace> <agent status> <path> <label>: removes it if it's "done",
# and says what it did. With --remove-done, says nothing of one it leaves alone.
remove() {
  local ws=$1 status=$2 path=$3 label=$4 verdict branch reason active msg based
  IFS=$'\t' read -r verdict branch reason < <(classify "$ws" "$status" "$path") \
    || { echo "$ws $label: can't tell what's open in it, left alone"; return; }
  # Asked again now, for each agent in it: the list above may be minutes old, and
  # gives one status for several tabs. No agent left is fine: it's gone.
  # --remove-done also leaves one alone whose state herdr can't tell.
  active=$(herdr agent list | jq --arg ws "$ws" --arg mode "$mode" '
    [.result.agents[] | select(.workspace_id == $ws and (.agent_status | . == "working" or . == "blocked"
      or ($mode == "remove-done" and . != "idle" and . != "done")))] | length')
  if [[ $mode == remove-done ]]; then [[ $verdict == "done" && $active == 0 ]] || return 0; fi
  if [[ $verdict == "done" && $active != 0 ]]; then verdict=keep reason="an agent in it is working or blocked"; fi
  if [[ $verdict != "done" ]]; then echo "$ws $label: $verdict ($reason), left alone"; return; fi
  herdr worktree remove --workspace "$ws" >/dev/null
  msg="$ws $label: removed"
  git branch -d "$branch" >/dev/null 2>&1 && msg+=", local branch deleted"
  if git ls-remote --exit-code --heads origin "$branch" >/dev/null 2>&1; then
    # GitHub closes a pull request whose base branch is deleted this way.
    if ! based=$(gh pr list -R "$repo" --state open --base "$branch" --json number --jq '.[0].number // empty') || [[ -n $based ]]; then
      msg+=", remote branch kept${based:+: pull request #$based is based on it}"
    else
      gh api -X DELETE "repos/$repo/git/refs/heads/$branch" >/dev/null 2>&1 && msg+=", remote branch deleted"
    fi
  fi
  echo "$msg"
}

listing=$(worktrees)
case $mode in
  list)
    while IFS=$'\t' read -r ws status path label; do
      [[ -n $ws ]] || continue
      IFS=$'\t' read -r verdict branch reason < <(classify "$ws" "$status" "$path") \
        || { verdict=keep branch='?' reason="can't tell what's open in it"; }
      printf '%-5s %-6s %-36s %-40s %s\n' "$verdict" "$ws" "$label" "$branch" "$reason"
    done <<<"$listing" ;;
  remove)
    for ws in "$@"; do
      line=$(awk -F'\t' -v ws="$ws" '$1 == ws' <<<"$listing")
      [[ -z $line ]] && { echo "$ws: not a topic's worktree of this repo, left alone"; continue; }
      IFS=$'\t' read -r _ status path label <<<"$line"
      remove "$ws" "$status" "$path" "$label"
    done ;;
  remove-done)
    failed=0
    while IFS=$'\t' read -r ws status path label <&3; do
      [[ -n $ws ]] || continue
      # One that fails must not keep the others from being cleaned up. Not
      # `|| failed=1`: that would switch off set -e inside.
      set +e
      (set -e; remove "$ws" "$status" "$path" "$label")
      code=$?
      set -e
      (( code == 0 )) || failed=1
    done 3<<<"$listing"
    exit "$failed" ;;
esac
