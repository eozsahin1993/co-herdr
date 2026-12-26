# shellcheck shell=bash
# Sourced by start-lead.sh, which starts a topic's lead, and start-worker.sh,
# which starts a lead's worker: the project, its limit on both at once, and
# how Claude is started. Sets $common, $repo and $here.

die() { echo "$(basename "$0" .sh): $*" >&2; exit 1; }

[[ ${HERDR_ENV:-} == 1 ]] || die "run this from inside a herdr pane"
# start-worker.sh sets this in the tab of each worker it opens. HERDR_COORD_HELPER
# is its old name, still set in tabs opened before the change.
[[ -z ${HERDR_COORD_WORKER:-${HERDR_COORD_HELPER:-}} ]] || die "you are a worker, and only a lead starts workers: say in your report what else is needed"

# Compacting early is for the coordinator that runs this, not for whom it starts.
unset CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS CLAUDE_CODE_AUTO_COMPACT_WINDOW

common=$(git rev-parse --path-format=absolute --git-common-dir)
repo=$(basename "$(dirname "$common")")
# shellcheck disable=SC2034  # for the scripts that source this
here=$(git rev-parse --show-toplevel)

# setting <key>: its value in the project's settings, or nothing. If they can't be
# read, the script ends: a limit or a permission mode must not be skipped silently.
setting() {
  local settings_sh="$HOME/.claude/skills/coord-settings/settings.sh"
  if [[ -x $settings_sh ]]; then "$settings_sh" --project "$repo" get "$1" || die "can't read $1 in the settings of $repo"; fi
}

# topics [<path>]: the herdr workspaces of this repo's topics, as a JSON list of
# ids, without the one at that path. Other coordinators and the general session
# aren't topics; their labels tell.
topics() {
  herdr workspace list | jq -c --arg common "$common" --arg but "${1:-}" '
    [.result.workspaces[] | select(.worktree.is_linked_worktree == true and .worktree.repo_key == $common
      and .worktree.checkout_path != $but and ((.label // "") | (endswith("-coord") or . == "coordinator" or . == "general") | not)) | .workspace_id]'
}

# check_limit <topics>: ends here if the project's limit on leads and workers
# at once (Workers: <n>; none by default) is reached. Both count,
# while they are working or blocked: those hold a task.
check_limit() {
  local max busy
  max=$(setting Workers)
  [[ $max =~ ^[0-9]+$ && $max -gt 0 ]] || return 0
  busy=$(herdr agent list | jq --argjson ours "$1" '
    [.result.agents[] | select((.workspace_id as $w | $ours | index($w)) and (.agent_status == "working" or .agent_status == "blocked"))] | length')
  (( busy < max )) || die "$busy leads and workers are already busy, and the project allows $max at once (Workers: $max). Start this one when one finishes, or raise it with coord-settings"
}

# choose_model <model>: sets $model to that, else to the project's `Worker model:`,
# and $model_note to how to say it. Unset, or `auto` with none given, means Claude
# Code's default. Checked here, because Claude starts even with a bad name and
# fails only on the first prompt.
# shellcheck disable=SC2034  # model_note is for the scripts that source this
choose_model() {
  model=${1:-$(setting "Worker model")}
  model_note=${model:-default}
  if [[ $model == auto ]]; then
    model="" model_note="default (Worker model is auto, and no --model was given)"
  fi
  [[ -z $model || $model =~ ^[A-Za-z0-9][^[:space:]]*$ ]] || die "the model must be one word, such as sonnet or opus, not: $model"
}

# start_claude <name> <pane> [<settings JSON>...]: starts Claude there, on $model
# and in the project's permission mode, auto by default, which it puts in $mode.
# The settings are for that session only, and go into one --settings, with a status
# line that saves the plan limits for the usage pane beside the coordinator.
start_claude() {
  local name=$1 pane=$2 settings status_line="" status_line_sh="$HOME/.claude/herdr-coord/dashboard/status-line.sh"
  shift 2
  mode=$(setting Permissions)
  mode=${mode:-auto}
  local args=(--permission-mode "$mode")
  [[ -z $model ]] || args+=(--model "$model")
  if [[ -x $status_line_sh ]]; then  # a lead's new worktree is $path, and a worker shares its lead's
    status_line=$("$status_line_sh" --settings "${path:-$here}") || status_line=""
  fi
  settings=$(printf '%s\n' "$status_line" "$@" | jq -cs 'reduce .[] as $more ({}; . * $more)')
  [[ $settings == '{}' ]] || args+=(--settings "$settings")
  herdr agent start "$name" --kind claude --pane "$pane" -- "${args[@]}" >/dev/null \
    || die "Claude didn't come up ready in pane $pane (a trust prompt?); check it with: herdr agent read $name"
}
