#!/usr/bin/env bash
# Start the lead of one topic: a new herdr worktree on branch <type>/<slug> from
# the latest default branch, the project's setup run in it, and the lead
# in its first tab, "lead", named <type>-<slug>. Then brief it with `herdr agent prompt`.
#
#   start-lead.sh <type>/<slug> [--base <branch>] [--setup '<command>'] [--model <model>]
#
# Run it from inside the repo, from a herdr pane. Worktrees go to
# ~/.herdr/worktrees/<repo>/<type>-<slug>. --setup runs in the new worktree
# before the lead starts, and prints only if it fails, e.g. --setup 'npm ci' or
# --setup 'python3 -m venv .venv && .venv/bin/pip install -r requirements.txt'.
# --model is the model for this lead, e.g. sonnet or opus. Without it, the lead
# gets the project's `Worker model:`, or the agent's default.
set -euo pipefail

usage() { echo "usage: start-lead.sh <type>/<slug> [--base <branch>] [--setup '<command>'] [--model <model>]" >&2; exit 2; }

[[ $# -ge 1 ]] || usage
branch=$1; shift
base="" setup="" model=""
while [[ $# -gt 0 ]]; do
  case $1 in
    --base) base=${2:?}; shift 2 ;;
    --setup) setup=${2:?}; shift 2 ;;
    --model) model=${2:?}; shift 2 ;;
    *) usage ;;
  esac
done

# shellcheck source=skills/coh-kickoff/start-agent.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/start-agent.sh"

[[ $branch =~ ^[a-z]+/[a-z0-9][a-z0-9._-]*$ ]] || die "branch must look like <type>/<slug>, e.g. fix/login-timeout"
name=${branch//\//-}
[[ $name =~ ^[a-z][a-z0-9_-]{0,31}$ ]] || die "$name is too long for a herdr name (32 characters at most) or has other characters"
[[ $name != *-coord ]] || die "a name ending in -coord is a coordinator's, and $name would be taken for one: pick another slug"
herdr agent get "$name" >/dev/null 2>&1 && die "a live herdr agent is already named $name"

# The herdr workspace of the main checkout, which new worktrees hang off. herdr
# knows it from `worktree list` even before `workspace list` shows it as git.
# If none is open, open one, without taking the focus.
main_checkout=$(dirname "$common")
workspace=$(herdr worktree list --cwd "$main_checkout" | jq -r '
  [.result.worktrees[] | select(.is_linked_worktree == false) | .open_workspace_id // empty][0] // empty')
if [[ -z $workspace ]]; then
  workspace=$(herdr workspace create --cwd "$main_checkout" --label "$repo" --no-focus | jq -er '.result.workspace.workspace_id') \
    || die "couldn't open a herdr workspace for the main checkout of $repo"
fi

# Not counting the worktree this runs from: the coordinator's own.
check_limit "$(topics "$here")"
choose_model "$model"

git fetch --quiet origin
if [[ -z $base ]]; then
  base=$(git symbolic-ref --quiet --short refs/remotes/origin/HEAD 2>/dev/null || echo origin/main)
  base=${base#origin/}
fi
path="$HOME/.herdr/worktrees/$repo/$name"
[[ -e $path ]] && die "$path already exists"

# herdr's sidebar is narrow, so there the type is left out. Not if that would read as
# the coordinator's or general's.
label=${branch#*/}
case $label in coordinator|general|*-coord) label=$name ;; esac
created=$(herdr worktree create --workspace "$workspace" --branch "$branch" --base "origin/$base" \
  --path "$path" --label "$label" --no-focus)
pane=$(jq -er '.result.root_pane.pane_id' <<<"$created") || die "unexpected herdr reply: $created"
# After general and the coordinator in herdr's sidebar.
"$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/order.sh" "$(jq -r '.result.workspace.workspace_id' <<<"$created")" || true
# The lead's tab, beside those it opens for workers and terminals.
{ tab=$(jq -er '.result.tab.tab_id' <<<"$created") && herdr tab rename "$tab" lead >/dev/null; } \
  || echo "start-lead: couldn't name the first tab lead" >&2

if [[ -n $setup ]]; then
  # An install can print thousands of lines: they go to a file, not to the chat.
  log="$data/state/$repo.$name.setup.log"
  mkdir -p "$(dirname "$log")"
  (cd "$path" && bash -c "$setup") >"$log" 2>&1 \
    || { tail -n 15 "$log" >&2; die "the setup failed in $path; the worktree is there, without a lead. All it printed: $log"; }
  rm -f "$log"
fi

start_agent "$name" "$pane" lead
echo "lead $name: branch $branch from origin/$base, pane $pane, $path, permissions $mode, model $model_note"
