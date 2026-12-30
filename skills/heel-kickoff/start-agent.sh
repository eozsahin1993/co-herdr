# shellcheck shell=bash
# Sourced by start-lead.sh, which starts a topic's lead: the project, its limit on leads and workers at once, and
# how the agent is started. Sets $common, $repo and $here. A worker is started by the program, dashboard/src/start/,
# by the same rules: what changes here changes there too, until start-lead.sh has moved.

die() { echo "$(basename "$0" .sh): $*" >&2; exit 1; }

[[ ${HERDR_ENV:-} == 1 ]] || die "run this from inside a herdr pane"
# start-worker.sh sets this in the tab of each worker it opens.
[[ -z ${HEEL_WORKER:-} ]] || die "you are a worker, and only a lead starts workers: say in your report what else is needed"

# shellcheck source=bin/installed.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../bin/installed.sh"
# shellcheck source=agents/load.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../../agents/load.sh"
# shellcheck source=skills/heel-watch/turn.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../heel-watch/turn.sh"
common=$(git rev-parse --path-format=absolute --git-common-dir)
repo=$(basename "$(dirname "$common")")
# shellcheck disable=SC2034  # for the scripts that source this
here=$(git rev-parse --show-toplevel)

# setting <key>: its value in the project's settings, or nothing. If they can't be
# read, the script ends: a limit or a permission mode must not be skipped silently.
setting() {
  "$settings_sh" --project "$repo" get "$1" || die "can't read $1 in the settings of $repo"
}

# Which agent leads and workers run on: the project's `Agent:`, or the default.
kind=$(setting Agent)
use_agent "${kind:-$default_agent}" || die "nothing was started: change Agent in the settings of $repo with heel-settings, or remove it"
# The program has to know it too: else nobody could read what its leads do, however well they start.
if [[ $agent_kind != "$default_agent" ]] && ! told=$("$settings_sh" --project "$repo" check Agent "$agent_kind" 2>&1); then
  die "${told%%$'\n'*}. Nothing was started: change Agent in the settings of $repo with heel-settings, or remove it"
fi
# This may run in a coordinator, whose environment isn't meant for whom it starts.
agent_clean_env

# shellcheck source=skills/heel-kickoff/queue.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/queue.sh"

# check_limit <topics>: ends here if the project's limit on leads and workers
# at once (Workers: <n>; none by default) is reached.
check_limit() {
  local max busy
  max=$(busy_limit)
  [[ -n $max ]] || return 0
  busy=$(busy_now "$1")
  (( busy < max )) || die "$busy leads and workers are already busy, and the project allows $max at once (Busy at once: $max). Start this one when one finishes, or raise it with heel-settings"
}

# choose_model lead|worker <model> <effort>: sets $model and $effort to those, else to what the project's
# `Lead model:` and `Lead effort:` say, or `Worker model:` and `Worker effort:`, and $model_note to how to say it. Empty
# means the agent's own default, as with `auto` and no model given. Checked before anything is created, because an agent
# may start all the same with an effort it doesn't have, on its default and without a word.
# shellcheck disable=SC2034  # model_note is for the scripts that source this
choose_model() {
  local role=Lead why="" word told
  [[ $1 == lead ]] || role=Worker
  model=${2:-$(setting "$role model")}
  effort=${3:-$(setting "$role effort")}
  for word in "$model" "$effort"; do
    is_word "$word" || die "a $role model and effort are one word each, such as opus and xhigh, not: $word. Nothing was started"
  done
  if [[ $model == auto ]]; then model="" why=" ($role model is auto, and no --model was given)"; fi
  # Said for one topic: the agent's own, where the project has another.
  if [[ $model == default ]]; then model=""; fi
  if [[ $effort == default ]]; then effort=""; fi
  model_note="${model:-default}$why${effort:+, effort $effort}"
  told=$(agent_check_model "$model" "$effort") || die "$told. Nothing was started"
  [[ -z $told ]] || echo "$(basename "$0" .sh): $told" >&2
}

# start_agent <name> <pane> lead|worker [<conversation>]: starts the agent there, on $model at $effort and in the
# project's permission mode, auto by default, which it puts in $mode. With the id of a conversation it continues that one.
start_agent() {
  local color
  mode=$(setting Permissions)
  mode=${mode:-auto}
  color=$(setting "Message color")
  # A lead's new worktree is $path, and a worker shares its lead's.
  agent_topic_args "$3" "$mode" "$model" "$effort" "${path:-$here}" "$color" "$(turn_file "$1" "${path:-$here}")"
  [[ -z ${4:-} ]] || agent_args=("${agent_resume_args[@]}" "$4" "${agent_args[@]}")
  herdr agent start "$1" --kind "$agent_kind" --pane "$2" -- "${agent_args[@]}" >/dev/null \
    || die "$agent_name didn't come up ready in pane $2 (a trust prompt?); check it with: herdr agent read $1${unsent:+. $unsent}"
}
