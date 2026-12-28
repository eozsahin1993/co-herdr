#!/usr/bin/env bash
# What /coh cleanup runs. It works out where it was typed, from this session's herdr workspace:
#   in a topic          cleans up that one, if it's finished, once this session's turn is over:
#                       its worktree, tabs and branches. Else it says what is still open
#   in the coordinator  lists the topics, or checks the one named. Which of the finished ones to
#                       remove is for the coordinator to judge: see the coh-cleanup skill
#   anywhere else       says what to do instead
#
#   cleanup.sh [<topic>]
#   cleanup.sh --drop <state>    in a topic: also one that isn't finished, after the user has seen what
#                                would be lost and agreed. <state> is what the first run printed
#
# A lead that runs this is working, and sweep.sh leaves a topic alone while an agent works. So
# this only looks, and leaves the rest to a process of its own: that waits until this turn is
# over, and then sweep.sh checks all of it again, this agent included. If this session gets
# another turn first, also a short one during that check, nothing is removed. What it did is in ~/.config/co-herdr/state/<project>.sweep.log.
set -euo pipefail

skill=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)
sweep="$skill/../coh-cleanup/sweep.sh"
# shellcheck source=bin/installed.sh
source "$skill/../../bin/installed.sh"

# --later <workspace> <pane> <label> [<state>]: that process.
if [[ ${1:-} == --later ]]; then
  ws=$2 pane=$3 label=$4 state=${5:-}
  # stays <why>: nobody reads this session any more, so herdr shows it.
  stays() {
    echo "$(date '+%Y-%m-%d %H:%M') $label stays: $1"
    herdr notification show "$label wasn't cleaned up" --body "$1" >/dev/null 2>&1 || true
    exit 1
  }
  quiet=0 turn=""
  while (( quiet < 3 )); do
    (( SECONDS < 600 )) || stays "its lead went on working. Type /coh cleanup there again"
    sleep "${CLEANUP_TICK:-1}"
    # An agent that is gone was closed by hand: its turn is over too.
    now=$(herdr agent list | jq -r --arg pane "$pane" '[.result.agents[] | select(.pane_id == $pane)
      | "\(.agent_status) \(.completion_seq // "none")"][0] // "done gone"') || now=unknown
    case ${now%% *} in
      idle|done) quiet=$((quiet + 1)); turn=${turn:-${now#* }} ;;
      *) (( quiet == 0 )) || stays "its lead went on after /coh cleanup. Type it there again" ;;
    esac
  done
  export COH_LEAD_TURN="$pane $turn"  # sweep.sh compares it right before it removes anything
  if [[ -n $state ]]; then did=$("$sweep" --drop "$ws" "$state" 2>&1) || true; else did=$("$sweep" --remove "$ws" 2>&1) || true; fi
  [[ $did == *": removed"* ]] || stays "${did:-the cleanup failed}"
  echo "$(date '+%Y-%m-%d %H:%M') $did"
  exit
fi

here_instead="To clean up one topic, type /coh cleanup in its lead's chat. For every finished one, or /coh cleanup <topic>, type it in the coordinator's chat."
nothing() { echo "Nothing was removed: $*"; exit 1; }
topic="" state=""
case ${1:-} in
  "") ;;
  --drop) [[ $# -eq 2 && -n $2 ]] || { echo "usage: cleanup.sh [<topic>] | --drop <state>" >&2; exit 2; }; state=$2 ;;
  -*) echo "usage: cleanup.sh [<topic>] | --drop <state>" >&2; exit 2 ;;
  *) [[ $# -eq 1 ]] || nothing "name one topic at a time, as the report shows it."; topic=$1 ;;
esac

[[ ${HERDR_ENV:-} == 1 && -n ${HERDR_WORKSPACE_ID:-} ]] || nothing "this session isn't in herdr. $here_instead"
[[ -z ${HERDR_COORD_WORKER:-${HERDR_COORD_HELPER:-}} ]] \
  || nothing "this is a worker's tab, and the topic is its lead's. Type /coh cleanup in the first tab, lead. To close only this tab, use herdr's own keys."
space=$(herdr workspace list | jq -ec --arg ws "$HERDR_WORKSPACE_ID" '.result.workspaces[] | select(.workspace_id == $ws)') \
  || nothing "herdr doesn't know this workspace."
label=$(jq -r '.label // ""' <<<"$space")
path=$(jq -r 'if .worktree.is_linked_worktree == true then .worktree.checkout_path else "" end' <<<"$space")
if [[ -z $path ]]; then
  folder=$(jq -r '.worktree.checkout_path // "" | split("/") | last // ""' <<<"$space")
  [[ $label != *-coord || $label == "$folder" ]] || nothing "this project has no repository, so its topics have no worktrees."
  nothing "this session isn't in a topic's worktree. $here_instead"
fi
[[ $label != general ]] || nothing "this is the general session, which has no topic. $here_instead"
cd "$path"

if [[ $label == coordinator || $label == *-coord ]]; then
  [[ -z $state ]] || nothing "to drop a topic from here, use the coh-cleanup skill's sweep.sh --drop <topic> <state>."
  echo "This is the coordinator."
  if [[ -n $topic ]]; then exec "$sweep" --check "$topic"; fi
  topics=$("$sweep")
  echo "${topics:-No topic has a worktree.}"
  exit
fi

# A topic. From the main checkout, as this folder goes, and sweep.sh leaves the one it runs in alone.
branch=$(git branch --show-current)
[[ -z $topic || ${topic//\//-} == "${label//\//-}" || ( -n $branch && ${topic//\//-} == "${branch//\//-}" ) ]] \
  || nothing "this is the lead of $label, which cleans up only that. For $topic, type /coh cleanup $topic in the coordinator's chat."
common=$(git rev-parse --path-format=absolute --git-common-dir)
cd "$(dirname "$common")"
pane=${HERDR_PANE_ID:-}
[[ -n $pane ]] || nothing "herdr didn't say which pane this is."
if open=$("$sweep" --check "$HERDR_WORKSPACE_ID" --but "$pane"); then state=""
else
  [[ -n $open ]] || nothing "couldn't look at what is still open: see above."
  if [[ -z $state ]]; then echo "Nothing was removed."; echo "$open"; exit 1; fi
  [[ $open == *$'\n'"state: $state" ]] || { echo "Nothing was removed: it isn't as the user saw it any more."; echo "$open"; exit 1; }
fi
log="$data/state/$(basename "$PWD").sweep.log"
mkdir -p "$(dirname "$log")"
set -m  # in a process group of its own, so that it outlives this session
nohup "$skill/cleanup.sh" --later "$HERDR_WORKSPACE_ID" "$pane" "$label" ${state:+"$state"} </dev/null >>"$log" 2>&1 &
echo "${open%%$'\n'*}"
echo "It goes as soon as your turn is over: the worktree, its tabs with this session, and its branch. Say so in one line, and end your turn."
