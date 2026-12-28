#!/usr/bin/env bash
# Claude Code's status line command for coordinators, leads and workers. Claude Code
# gives the plan limits to a status line only, so this saves them for the usage
# pane, in state/limits.json of co-herdr's folder: one file, as limits are per
# account. Then it runs the user's own status line, if they have one, with the
# same input, and prints what that prints. It costs no tokens.
#
#   status-line.sh                       Claude Code runs this, with JSON on stdin
#   status-line.sh --settings <folder>   prints what to pass to `claude --settings`
#                                        for a session started in that folder
set -uo pipefail
# shellcheck source=bin/installed.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../bin/installed.sh"

# own <folder>: the statusLine setting this one stands in front of, as JSON. The
# order is Claude Code's: the project's local settings, its shared ones, the user's.
own() {
  local file found
  for file in "$1/.claude/settings.local.json" "$1/.claude/settings.json" "$HOME/.claude/settings.json"; do
    [[ -r $file ]] || continue
    found=$(jq -c '.statusLine | select(type == "object")' "$file" 2>/dev/null)
    [[ -z $found ]] || { printf '%s\n' "$found"; return; }
  done
  echo '{}'
}

if [[ ${1:-} == --settings ]]; then
  # `--settings` replaces the whole statusLine setting, so keep the user's padding
  # and the like. The command is read at each run instead: they may change it.
  # The shell Claude Code runs it in expands the ~. By XDG_CONFIG_HOME the folder can be elsewhere, or have a space in it.
  command="$data/dashboard/status-line.sh"
  # shellcheck disable=SC2088
  if [[ $command == "$HOME"/* && ${command#"$HOME"} =~ ^[A-Za-z0-9_./-]+$ ]]; then command="~${command#"$HOME"}"; else command=$(jq -rn --arg path "$command" '$path | @sh'); fi
  own "${2:-$PWD}" | jq -ce --arg command "$command" '{statusLine: (. + {type: "command", command: $command})}'
  exit
fi

input=$(cat)

save() {
  local file="$data/state/limits.json" new temp
  # Every open session reports, and an idle one repeats the numbers of its last
  # reply. So numbers from an earlier window, or lower ones for the same window,
  # are old, unless nothing newer came for an hour (another account, or a limit
  # reset early).
  new=$(jq -c --arg saved "$(cat "$file" 2>/dev/null)" '
    def window($name): .rate_limits[$name]? | objects | select(.used_percentage | type == "number")
      | {($name): {used_percentage, resets_at}};
    ($saved | fromjson? // {}) as $old
    | ([window("five_hour"), window("seven_day")] | add // empty) as $new
    | (now | floor) as $now
    | select(($now - ($old.at // 0) >= 3600) or ([$new | keys[] | select(
        ($old.rate_limits[.] // empty) as $o | $new[.] as $n
        | (($n.resets_at // 0) - ($o.resets_at // 0)) as $later
        | $later < -60 or ($later <= 60 and $n.used_percentage < $o.used_percentage))] == []))
    | {at: $now, rate_limits: $new}' <<<"$input" 2>/dev/null)
  [[ -n $new ]] || return
  mkdir -p "$(dirname "$file")" || return
  temp=$(mktemp "$file.XXXXXX") || return
  printf '%s\n' "$new" >"$temp" && mv "$temp" "$file"
}
save 2>/dev/null

# The user's own, unless that is this script again.
[[ -z ${HERDR_COORD_STATUS_LINE:-} ]] || exit 0
folder=$(jq -r '.workspace.project_dir // .cwd // empty' <<<"$input" 2>/dev/null)
command=$(own "${folder:-$PWD}" | jq -r 'select(.type == "command") | .command // empty')
[[ -n $command ]] || exit 0
export HERDR_COORD_STATUS_LINE=1
# Not a pipe: one that doesn't read its input would break it, and pipefail would
# then say that it failed.
/bin/sh -c "$command" <<<"$input"
