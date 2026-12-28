#!/usr/bin/env bash
# Open the dashboard beside a coordinator: Claude keeps the left side at full
# height, and on the right come the report and the usage. The focus stays where it
# is.
#
#   open.sh                                     this herdr workspace, a coordinator's
#   open.sh --only report|usage                 the same, but only that pane
#   open.sh --only settings                     the settings, below Claude, until the user is done with them
#   open.sh --after-restart                     the same, just after herdr has started: its shells are new, so what may be
#                                               typed at a prompt that isn't a usual one is no reason to leave a pane alone
#   open.sh <pane id> <folder> [--no-repo]      beside that pane, for a new coordinator
#
# Safe to run again, as `coh layout` does. It goes by the panes' names:
# - a missing pane is opened in its place, never a second one of a name;
# - the report or the usage is started again only in the pane of that name, and
#   only while that sits at a usual shell prompt with nothing typed, as after a restart of herdr;
# - every other pane is left alone, and so is everything if the user's own changes
#   leave no clear place for a missing pane. It says so then.
set -euo pipefail

say() { echo "layout: $*"; }
die() { say "$*" >&2; exit 1; }
usage() { echo "usage: open.sh [--only report|usage|settings | --after-restart | <pane id> <folder> [--no-repo]]" >&2; exit 2; }
# shellcheck source=dashboard/workspace.sh
source "$(cd "$(dirname "$0")" && pwd)/workspace.sh"
# shellcheck source=dashboard/binary.sh
source "$(cd "$(dirname "$0")" && pwd)/binary.sh"
# shellcheck source=bin/installed.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../bin/installed.sh"

only=""
if [[ ${1:-} == --only ]]; then
  if [[ $# -ne 2 ]] || ! { is_tile "$2" || [[ $2 == settings ]]; }; then usage; fi
  only=$2; shift 2
fi
restarted=false
if [[ ${1:-} == --after-restart ]]; then restarted=true; shift; fi
no_repo=false
if [[ $# -eq 0 ]]; then
  ws=${HERDR_WORKSPACE_ID:-}
  find_coordinator "$ws" || die "$why"
elif [[ $# -eq 2 || ( $# -eq 3 && $3 == --no-repo ) ]]; then
  claude=$1
  [[ $# -eq 2 ]] || no_repo=true
  ws=$(herdr pane list | jq -er --arg id "$claude" '.result.panes[] | select(.pane_id == $id) | .workspace_id') || die "herdr doesn't know pane $claude"
  dir=$(cd "$2" 2>/dev/null && pwd -P) || die "can't tell which folder this coordinator works in"
else
  usage
fi

# One at a time: the coordinator and the user may both run it.
lock="$data/state/layout-$ws.lock"
mkdir -p "$(dirname "$lock")"
if ! mkdir "$lock" 2>/dev/null; then
  if [[ -z $(find "$lock" -maxdepth 0 -mmin +1 2>/dev/null) ]]; then say "already at work on this workspace"; exit 0; fi
  touch "$lock"  # left behind by one that was killed
fi
trap 'rmdir "$lock" 2>/dev/null || true' EXIT

panes=$(herdr pane list --workspace "$ws" | jq -ec .result.panes) || die "herdr didn't list the panes"
twice=$(jq -r --arg ours "$beside_it" '[.[].label | select(IN($ours | splits(" ")))] | group_by(.) | map(select(length > 1)[0]) | join(" and ")' <<<"$panes")
[[ -z $twice ]] || { say "more than one pane is named $twice, so nothing was changed: rename or close one"; exit 0; }
id_of() { jq -r --arg name "$1" '.[] | select(.label == $name) | .pane_id' <<<"$panes"; }
# An earlier version opened a terminal above the two. One that is still there stays, and they go below it.
terminal=$(id_of terminal) report=$(id_of report) usage=$(id_of usage)

flag=""; if $no_repo; then flag=" --no-repo"; fi

info() { herdr pane process-info --pane "$1" | jq -c .result.process_info; }
# runs <pane> <name>: whether the pane already runs that screen of the dashboard. It was
# dashboard.py until December 2026: one that still runs counts.
runs() { info "$1" | jq -e --arg name "$2" 'any(.foreground_processes[]?; (.cmdline // "") | test("(dashboard\\.py|pane\\.sh|show\\.sh|/coh|/coh-panes-[0-9a-f]+|/coordinator) " + $name))' >/dev/null; }
# at_prompt <pane>: whether its own shell, and nothing else, is in front, in the coordinator's folder.
at_prompt() {
  local now
  now=$(info "$1") || return 1
  jq -e '.shell_pid as $shell | .foreground_process_group_id == $shell and (.foreground_processes | length == 1)
    and .foreground_processes[0].pid == $shell
    and (.foreground_processes[0].name | IN("sh", "bash", "zsh", "fish", "dash", "ksh", "tcsh", "csh", "nu", "elvish", "xonsh"))' <<<"$now" >/dev/null || return 1
  [[ $(cd "$(jq -r '.foreground_processes[0].cwd // empty' <<<"$now")" 2>/dev/null && pwd -P) == "$dir" ]]
}
# nothing_typed <pane>: whether the prompt there is surely empty, as the command would end up behind
# what is typed, and run it too. A prompt can look like anything, and so can a line that goes on, so
# only a last line that is, from its start to its end, a usual prompt for this folder counts: the
# defaults of zsh, bash and Oh My Zsh. With any other, the user has to start the pane.
nothing_typed() {
  local line name=${dir##*/} path=$dir who='[A-Za-z0-9._-]+'
  if [[ $dir == "$HOME" ]]; then name='~' path='~'
  elif [[ $dir == "$HOME"/* ]]; then path="~${dir#"$HOME"}"; fi
  # herdr gives the rows in view: scrolled up, the last one can be an old prompt.
  herdr pane get "$1" | jq -e '.result.pane.scroll.offset_from_bottom == 0' >/dev/null || return 1
  line=$(herdr pane read "$1" --source visible | sed 's/[[:space:]]*$//' | grep . | tail -n 1) || return 1
  [[ $line =~ ^$who@$who\ "$name"\ %$ ]] ||                        # zsh:               me@mac web %
    [[ $line =~ ^$who:"$name"\ $who\$$ ]] ||                      # bash on a Mac:     mac:web me$
    [[ $line =~ ^$who@$who:"$path"\$$ ]] ||                       # Debian and Ubuntu: me@box:~/web$
    [[ $line =~ ^\[$who@$who\ "$name"\]\$$ ]] ||                  # Fedora:            [me@box web]$
    [[ $line =~ ^➜\ \ "$name"(\ git:\([^[:space:]\(\)]+\)(\ ✗)?)?$ ]]  # Oh My Zsh:  ➜  web git:(main) ✗
}
# The one way in: what the user types in any other pane, too. With its folder, as that may
# not be on the PATH. The pane's own shell reads the ~, whichever shell that is.
# shellcheck disable=SC2088
command="~/.local/bin/coh"
# shellcheck disable=SC2088
[[ -x $HOME/.local/bin/coh || ! -x $HOME/.local/bin/coordinator ]] || command="~/.local/bin/coordinator"  # pulled, but install.sh not run yet
# start <pane> <name>: types the command, and waits until it runs, so a next look finds it.
start() {
  herdr pane run "$1" "$command $2$flag" >/dev/null || die "herdr couldn't start the $2"
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    ! runs "$1" "$2" || return 0
    sleep 0.5
  done
}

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

# The settings: a pane that is there for a while. It goes below Claude, whose width stays as it is, so that the text of its
# chat doesn't break anew. When the user is done, the pane closes, as its shell became the table.
if [[ $only == settings ]]; then
  pane=$(id_of settings)
  if [[ -n $pane ]]; then
    if runs "$pane" settings; then say "the settings pane is there"
    elif at_prompt "$pane" && nothing_typed "$pane"; then
      herdr pane run "$pane" "exec $command settings --here" >/dev/null || die "herdr couldn't start the settings"
      say "started the settings again"
    else say "the settings pane runs something else: left alone. In any terminal: coh settings"; fi
    exit 0
  fi
  [[ -n $claude ]] || { say "no pane opened, as it isn't clear which one is Claude's. In any terminal: coh settings"; exit 0; }
  # Without the panes' program, the new pane would close before anyone could read why.
  [[ -x $program ]] || "$program_dir/fetch.sh" >&2 || die "no pane opened, as the panes' program isn't there"
  layout=$(herdr pane layout --pane "$claude" | jq -ec .result.layout) || die "herdr didn't give the layout"
  if [[ $(jq .zoomed <<<"$layout") == true ]]; then say "no pane opened, as a pane is zoomed. In any terminal: coh settings"; exit 0; fi
  # 34 rows show all of it and some rules, but Claude keeps at least a third.
  share=$(jq --arg claude "$claude" '[.panes[] | select(.pane_id == $claude) | .rect.height][0] // 0
    | if . < 1 then 0.5 else [[1 - 36 / ., 0.34] | max, 0.7] | min | . * 100 | round / 100 end' <<<"$layout")
  opened=""
  split "$claude" down "$share" settings
  herdr pane run "$new" "exec $command settings --here" >/dev/null || die "herdr couldn't start the settings"
  say "opened settings"
  exit 0
fi

# wanted <name>: whether this run is about that pane.
wanted() { [[ -z $only || $only == "$1" ]]; }

did=""
for name in report usage; do
  wanted "$name" || continue
  pane=$(id_of "$name")
  [[ -n $pane ]] || continue
  if runs "$pane" "$name"; then continue; fi
  if $restarted && at_prompt "$pane"; then
    herdr pane send-keys "$pane" ctrl+c >/dev/null 2>&1 || true  # an empty line, whatever is there
    start "$pane" "$name"
    did+="${did:+, }started the $name again"
  elif at_prompt "$pane" && ! nothing_typed "$pane"; then
    say "something may be typed in the $name pane: left alone. If not, run there: coh $name$flag"
  elif at_prompt "$pane"; then
    start "$pane" "$name"
    did+="${did:+, }started the $name again"
  else
    say "the $name pane runs something else, or is in another folder: left alone"
  fi
done

missing=""
for name in report usage; do
  if wanted "$name" && [[ -z $(id_of "$name") ]]; then missing=$name; fi
done
if [[ -z $missing ]]; then
  if [[ -n $only ]]; then say "the $only pane is there${did:+, $did}"; else say "all panes are there${did:+, $did}"; fi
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

# focus <pane id>...: gives each the focus, in that order. Only herdr's socket can do that.
focus() {
  [[ -n ${HERDR_SOCKET_PATH:-} ]] || return 0  # herdr sets it in each of its panes
  local pane
  fetch_later
  for pane in "$@"; do  # each waits for herdr's answer, so that it's done before the next one
    "$program" tell "$(jq -nc --arg pane "$pane" '{id: "focus", method: "pane.focus", params: {pane_id: $pane}}')" 2>/dev/null \
      || { say "the focus moved to the new pane, and couldn't be given back"; return 0; }
  done
}
# above <pane> <ratio> <name>: herdr only splits downwards, so split and swap the two. A swap
# takes the focus, from another workspace too, so it's given back: first to the pane that had it
# in this tab, then to the one the user is in.
above() {
  local had
  split "$1" down "$2" "$3"
  had=$( { herdr pane layout --pane "$1" | jq -r '.result.layout.focused_pane_id // empty'
    herdr pane list | jq -r '.result.panes[] | select(.focused) | .pane_id'; } | awk '!seen[$0]++' ) || had=""
  herdr pane swap --source-pane "$new" --target-pane "$1" >/dev/null || die "the $3 pane is open, but below the one it goes above"
  # shellcheck disable=SC2086  # one word per pane
  [[ -z $had ]] || focus $had
}

# The report gets 70% of the height, or of what a terminal leaves them. Only the pane that
# makes room changes its size.
opened=""
if wanted report && [[ -z $report ]]; then
  if [[ -n $usage ]]; then above "$usage" 0.7 report
  elif [[ -n $terminal ]]; then split "$terminal" down 0.27 report
  else split "$claude" right 0.55 report; fi
  report=$new
  start "$report" report
fi
if wanted usage && [[ -z $usage ]]; then
  if [[ -n $report ]]; then split "$report" down 0.7 usage
  elif [[ -n $terminal ]]; then split "$terminal" down 0.27 usage
  else split "$claude" right 0.55 usage; fi
  start "$new" usage
fi
say "opened $opened${did:+, $did}"
