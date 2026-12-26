#!/usr/bin/env bash
# Open the dashboard beside a coordinator: Claude keeps the left side at full
# height, and on the right come a terminal, the report and the usage. The focus
# stays where it is.
#
#   open.sh                                     this herdr workspace, a coordinator's
#   open.sh <pane id> <folder> [--no-repo]      beside that pane, for a new coordinator
#
# Safe to run again, as `coordinator layout` does. It goes by the panes' names:
# - a missing pane is opened in its place, never a second one of a name;
# - the report or the usage is started again only in the pane of that name, and
#   only while that sits at a shell prompt, as after a restart of herdr;
# - every other pane is left alone, and so is everything if the user's own changes
#   leave no clear place for a missing pane. It says so then.
set -euo pipefail

say() { echo "layout: $*"; }
die() { say "$*" >&2; exit 1; }

claude="" no_repo=false
if [[ $# -eq 0 ]]; then
  ws=${HERDR_WORKSPACE_ID:-}
  [[ -n $ws ]] || die "run this from inside a herdr pane"
  space=$(herdr workspace list | jq -ec --arg ws "$ws" '.result.workspaces[] | select(.workspace_id == $ws)') || die "herdr doesn't know workspace $ws"
  # The coordinator's agent is <name>-coord. If herdr lost that name, it's the only Claude there.
  found=$(herdr agent list | jq -c --arg ws "$ws" --argjson space "$space" '
    [.result.agents[] | select(.workspace_id == $ws)] as $all
    | [$all[] | select((.name // "") | endswith("-coord"))] as $named
    | [$all[] | select(.agent == "claude")] as $claudes
    | {coordinator: (($named != []) or (($space.label // "") | . == "coordinator" or endswith("-coord"))),
       pane: ((if ($named | length) == 1 then $named elif ($claudes | length) == 1 then $claudes else [] end)[0].pane_id // "")}')
  [[ $(jq .coordinator <<<"$found") == true ]] || die "this isn't a coordinator's workspace: run it in one"
  claude=$(jq -r .pane <<<"$found")
elif [[ $# -eq 2 || ( $# -eq 3 && $3 == --no-repo ) ]]; then
  claude=$1 dir=$2 space='{}'
  [[ $# -eq 2 ]] || no_repo=true
  ws=$(herdr pane list | jq -er --arg id "$claude" '.result.panes[] | select(.pane_id == $id) | .workspace_id') || die "herdr doesn't know pane $claude"
else
  echo "usage: open.sh [<pane id> <folder> [--no-repo]]" >&2; exit 2
fi

# One at a time: the coordinator and the user may both run it.
lock="$HOME/.claude/herdr-coord/state/layout-$ws.lock"
mkdir -p "$(dirname "$lock")"
if ! mkdir "$lock" 2>/dev/null; then
  if [[ -z $(find "$lock" -maxdepth 0 -mmin +1 2>/dev/null) ]]; then say "already at work on this workspace"; exit 0; fi
  touch "$lock"  # left behind by one that was killed
fi
trap 'rmdir "$lock" 2>/dev/null || true' EXIT

panes=$(herdr pane list --workspace "$ws" | jq -ec .result.panes) || die "herdr didn't list the panes"
twice=$(jq -r '[.[].label | select(. == "terminal" or . == "report" or . == "usage")] | group_by(.) | map(select(length > 1)[0]) | join(" and ")' <<<"$panes")
[[ -z $twice ]] || { say "more than one pane is named $twice, so nothing was changed: rename or close one"; exit 0; }
id_of() { jq -r --arg name "$1" '.[] | select(.label == $name) | .pane_id' <<<"$panes"; }
terminal=$(id_of terminal) report=$(id_of report) usage=$(id_of usage)

if [[ $# -eq 0 ]]; then
  if [[ $(jq '.worktree.is_linked_worktree == true' <<<"$space") == true ]]; then
    dir=$(jq -r .worktree.checkout_path <<<"$space")
  else  # in place: the folder the coordinator, or else a pane of ours, was opened in
    no_repo=true
    dir=$(jq -r --arg claude "$claude" --arg report "$report" --arg usage "$usage" \
      '[($claude, $report, $usage) as $id | .[] | select($id != "" and .pane_id == $id) | .cwd // empty][0] // empty' <<<"$panes")
  fi
fi
dir=$(cd "${dir:-/nowhere}" 2>/dev/null && pwd -P) || die "can't tell which folder this coordinator works in"
flag=""; if $no_repo; then flag=" --no-repo"; fi

info() { herdr pane process-info --pane "$1" | jq -c .result.process_info; }
# runs <pane> <name>: whether the pane already runs that screen of the dashboard.
runs() { info "$1" | jq -e --arg name "$2" 'any(.foreground_processes[]?; (.cmdline // "") | test("(dashboard\\.py|pane\\.sh) " + $name))' >/dev/null; }
# at_prompt <pane>: whether its own shell, and nothing else, is in front, in the coordinator's folder.
at_prompt() {
  local now
  now=$(info "$1") || return 1
  jq -e '.shell_pid as $shell | .foreground_process_group_id == $shell and (.foreground_processes | length == 1)
    and .foreground_processes[0].pid == $shell
    and (.foreground_processes[0].name | IN("sh", "bash", "zsh", "fish", "dash", "ksh", "tcsh", "csh", "nu", "elvish", "xonsh"))' <<<"$now" >/dev/null || return 1
  [[ $(cd "$(jq -r '.foreground_processes[0].cwd // empty' <<<"$now")" 2>/dev/null && pwd -P) == "$dir" ]]
}
# start <pane> <name>: types the command, and waits until it runs, so a next look finds it.
start() {
  local i
  # As typed into the pane's shell, whichever shell that is.
  # shellcheck disable=SC2088
  herdr pane run "$1" "~/.claude/herdr-coord/dashboard/pane.sh $2$flag" >/dev/null || die "herdr couldn't start the $2"
  for i in 1 2 3 4 5 6 7 8 9 10; do
    ! runs "$1" "$2" || return 0
    sleep 0.5
  done
}

did=""
for name in report usage; do
  pane=$(id_of "$name")
  [[ -n $pane ]] || continue
  if runs "$pane" "$name"; then continue; fi
  if at_prompt "$pane"; then
    start "$pane" "$name"
    did+="${did:+, }started the $name again"
  else
    say "the $name pane runs something else, or is in another folder: left alone"
  fi
done

if [[ -n $terminal && -n $report && -n $usage ]]; then
  say "all panes are there${did:+, $did}"
  exit 0
fi

# Is there a clear place? The panes still there are in the coordinator's tab, to
# the right of Claude, in their order from top to bottom. With none left, Claude
# has the tab to itself.
near=${claude:-${terminal:-${report:-$usage}}}
layout='{"panes": []}'
[[ -z $near ]] || layout=$(herdr pane layout --pane "$near" | jq -ec .result.layout) || die "herdr didn't give the layout"
clear=$(jq -r --arg claude "$claude" --arg ours "$terminal $report $usage" '
  .panes as $all | ($ours | split(" ") | map(select(. != ""))) as $ours
  | [$ours[] as $id | $all[] | select(.pane_id == $id) | .rect] as $rects
  | ([$all[] | select(.pane_id == $claude) | .rect][0]) as $left
  | if .zoomed then "a pane is zoomed"
    elif $ours == [] then (if $left != null and ($all | length) == 1 then "" else "other panes are where it goes" end)
    elif ($rects | length) != ($ours | length) then "the panes are in different tabs"
    elif $left != null and any($rects[]; .x < $left.x + $left.width) then "the panes were moved"
    elif ([$rects[].y] | . != unique) then "the panes were moved"
    else "" end' <<<"$layout")
if [[ -n $clear ]]; then
  say "a pane is missing, but $clear, so none was opened${did:+; $did}"
  exit 0
fi

# split <pane> <direction> <ratio> <name>: opens a pane there, and leaves its id in $new.
split() {
  new=$(herdr pane split "$1" --direction "$2" --ratio "$3" --cwd "$dir" --no-focus | jq -er '.result.pane.pane_id') \
    || die "herdr couldn't open the $4 pane"
  # Without its name, the next run would open another one.
  if ! herdr pane rename "$new" "$4" >/dev/null; then
    herdr pane close "$new" >/dev/null || true
    die "herdr couldn't name the $4 pane"
  fi
  opened+="${opened:+, }$4"
}
# above <pane> <ratio> <name>: herdr only splits downwards, so split and swap the two.
above() {
  split "$1" down "$2" "$3"
  herdr pane swap --source-pane "$new" --target-pane "$1" >/dev/null || die "the $3 pane is open, but below the one it goes above"
}

# The terminal gets 35% of the height, and the report 62% of the rest. Only the
# pane that makes room changes its size.
opened=""
if [[ -z $terminal ]]; then
  if [[ -n $report$usage ]]; then above "${report:-$usage}" 0.35 terminal; else split "$claude" right 0.65 terminal; fi
  terminal=$new
fi
if [[ -z $report ]]; then
  if [[ -n $usage ]]; then above "$usage" 0.62 report; else split "$terminal" down 0.35 report; fi
  report=$new
  start "$report" report
fi
if [[ -z $usage ]]; then
  split "$report" down 0.62 usage
  start "$new" usage
fi
say "opened $opened${did:+, $did}"
