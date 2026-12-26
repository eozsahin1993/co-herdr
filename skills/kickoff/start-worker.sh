#!/usr/bin/env bash
# Start a worker for one task: a new herdr worktree on branch <type>/<slug> from
# the latest default branch, the project's setup run in it, and a Claude worker
# in its root pane, named <type>-<slug>. Then brief it with `herdr agent prompt`.
#
#   start-worker.sh <type>/<slug> [--base <branch>] [--setup '<command>'] [--model <model>]
#
# Run it from inside the repo, from a herdr pane. Worktrees go to
# ~/.herdr/worktrees/<repo>/<type>-<slug>. --setup runs in the new worktree
# before the worker starts, e.g. --setup 'npm ci' or
# --setup 'python3 -m venv .venv && .venv/bin/pip install -r requirements.txt'.
# --model is the Claude model for this worker, e.g. sonnet or opus. Without it,
# the worker gets the project's `Worker model:`, or Claude Code's default.
set -euo pipefail

usage() { echo "usage: start-worker.sh <type>/<slug> [--base <branch>] [--setup '<command>'] [--model <model>]" >&2; exit 2; }
die() { echo "start-worker: $*" >&2; exit 1; }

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

[[ ${HERDR_ENV:-} == 1 ]] || die "run this from inside a herdr pane"
[[ $branch =~ ^[a-z]+/[a-z0-9][a-z0-9._-]*$ ]] || die "branch must look like <type>/<slug>, e.g. fix/login-timeout"
name=${branch//\//-}
[[ $name =~ ^[a-z][a-z0-9_-]{0,31}$ ]] || die "$name is too long for a herdr name (32 characters at most) or has other characters"
herdr agent get "$name" >/dev/null 2>&1 && die "a live herdr agent is already named $name"

common=$(git rev-parse --path-format=absolute --git-common-dir)
repo=$(basename "$(dirname "$common")")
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

# The project's limit on workers at once (Workers: <n>; none by default): count
# this repo's workers that are working or blocked, the ones holding a task.
settings_sh="$HOME/.claude/skills/coord-settings/settings.sh"
max=$([[ -x $settings_sh ]] && "$settings_sh" --project "$repo" get Workers || true)
max=${max:-none}
if [[ $max =~ ^[0-9]+$ && $max -gt 0 ]]; then
  # Not counting the worktree this runs from: the coordinator's own. Nor
  # other coordinators and the general session, known by their labels.
  here=$(git rev-parse --show-toplevel)
  ours=$(herdr workspace list | jq -c --arg common "$common" --arg here "$here" '
    [.result.workspaces[] | select(.worktree.is_linked_worktree == true and .worktree.repo_key == $common
      and .worktree.checkout_path != $here and ((.label // "") | (endswith("-coord") or . == "coordinator" or . == "general") | not)) | .workspace_id]')
  busy=$(herdr agent list | jq --argjson ours "$ours" '
    [.result.agents[] | select((.workspace_id as $w | $ours | index($w)) and (.agent_status == "working" or .agent_status == "blocked"))] | length')
  (( busy < max )) || die "$busy workers are already busy, and the project allows $max at once (Workers: $max). Start this one when one finishes, or raise it with coord-settings"
fi

# The worker's model: --model, else the project's `Worker model:`. Unset, or
# `auto` with no --model, means Claude Code's default. Checked here, because
# Claude starts even with a bad name and fails only on the first prompt.
[[ -n $model || ! -x $settings_sh ]] || model=$("$settings_sh" --project "$repo" get "Worker model")
model_note=${model:-default}
if [[ $model == auto ]]; then
  model="" model_note="default (Worker model is auto, and no --model was given)"
fi
[[ -z $model || $model =~ ^[A-Za-z0-9][^[:space:]]*$ ]] || die "the worker's model must be one word, such as sonnet or opus, not: $model"

git fetch --quiet origin
if [[ -z $base ]]; then
  base=$(git symbolic-ref --quiet --short refs/remotes/origin/HEAD 2>/dev/null || echo origin/main)
  base=${base#origin/}
fi
path="$HOME/.herdr/worktrees/$repo/$name"
[[ -e $path ]] && die "$path already exists"

created=$(herdr worktree create --workspace "$workspace" --branch "$branch" --base "origin/$base" \
  --path "$path" --label "$name" --no-focus)
pane=$(jq -er '.result.root_pane.pane_id' <<<"$created") || die "unexpected herdr reply: $created"

if [[ -n $setup ]]; then
  (cd "$path" && bash -c "$setup") || die "the setup failed in $path; the worktree is there, without a worker"
fi

# Workers get the project's permission mode, auto by default.
settings_sh="$HOME/.claude/skills/coord-settings/settings.sh"
mode=$([[ -x $settings_sh ]] && "$settings_sh" --project "$repo" get Permissions || true)
mode=${mode:-auto}
claude_args=(--permission-mode "$mode")
[[ -z $model ]] || claude_args+=(--model "$model")
# A status line that saves the plan limits for the coordinator's usage pane.
status_line_sh="$HOME/.claude/herdr-coord/dashboard/status-line.sh"
claude_settings='{}'
if [[ -x $status_line_sh ]] && status_line=$("$status_line_sh" --settings "$path"); then
  claude_settings=$(jq -c --argjson more "$status_line" '. + $more' <<<"$claude_settings")
fi
# One --settings for all of them. Anything else a worker needs goes into the same object.
[[ $claude_settings == '{}' ]] || claude_args+=(--settings "$claude_settings")

herdr agent start "$name" --kind claude --pane "$pane" -- "${claude_args[@]}" >/dev/null \
  || die "Claude didn't come up ready in pane $pane (a trust prompt?); check it with: herdr agent read $name"
echo "worker $name: branch $branch from origin/$base, pane $pane, $path, permissions $mode, model $model_note"
