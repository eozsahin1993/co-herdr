#!/usr/bin/env bash
# Open a worker: a session of its own in a new tab of the lead's worktree,
# for a part of the topic that can run beside the lead's own work. Then brief it
# with `herdr agent prompt`, from worker-brief.md.
#
#   start-worker.sh <tab name> [--model <model>] [--effort <effort>]
#
# Run it as a topic's lead, from its own pane. The tab gets that name, such as
# exporter, tests or research, and the worker is <lead>-<tab name>. It counts toward
# the project's `Workers:` limit, and gets its permission mode and `Worker model:`,
# unless --model or --effort say otherwise for this one.
# It sends no notifications and can't ask the user anything: it asks its lead.
# It can't start workers.
#
# This was start-helper.sh, which still works, and start-worker.sh started a lead:
# coordinators from before the change still call it with <type>/<slug>, which no tab
# name can be, so that goes on to start-lead.sh. From inside a topic it's refused.
set -euo pipefail

usage() { echo "usage: start-worker.sh <tab name> [--model <model>] [--effort <effort>]" >&2; exit 2; }

[[ $# -ge 1 ]] || usage
skill=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=skills/coh-kickoff/start-agent.sh
source "$skill/start-agent.sh"
workspace=${HERDR_WORKSPACE_ID:-}
topics=$(topics)
in_topic() { jq -e --arg ws "$workspace" 'index($ws) != null' <<<"$topics" >/dev/null; }

if [[ $1 == */* ]] && ! in_topic; then exec "$skill/start-lead.sh" "$@"; fi
tab_name=$1; shift
given_model="" given_effort=""
while [[ $# -gt 0 ]]; do
  case $1 in
    --model) given_model=${2:?}; shift 2 ;;
    --effort) given_effort=${2:?}; shift 2 ;;
    *) usage ;;
  esac
done

[[ $tab_name =~ ^[a-z][a-z0-9-]{0,14}$ ]] || die "a tab name is one short word, such as tests or review: at most 15 of a-z, 0-9 and -"
[[ $tab_name != coord && $tab_name != *-coord ]] || die "a name ending in -coord is a coordinator's: pick another tab name"
in_topic || die "only the lead of a topic starts workers, in its own worktree"

# A lead is named after its worktree's folder. herdr names stop at 32
# characters, so a long one is cut to fit.
lead=$(basename "$here")
name="${lead:0:$((31 - ${#tab_name}))}-$tab_name"
herdr agent get "$name" >/dev/null 2>&1 && die "a live herdr agent is already named $name"
check_limit "$topics"
choose_model worker "$given_model" "$given_effort"

created=$(herdr tab create --workspace "$workspace" --cwd "$here" --label "$tab_name" --env HERDR_COORD_WORKER=1 --no-focus)
pane=$(jq -er '.result.root_pane.pane_id' <<<"$created") || die "unexpected herdr reply: $created"
tab=$(jq -r '.result.tab.tab_id' <<<"$created")

start_agent "$name" "$pane" worker
echo "worker $name: tab $tab ($tab_name), pane $pane, permissions $mode, model $model_note"
echo "when its work is in: herdr tab close $tab"
