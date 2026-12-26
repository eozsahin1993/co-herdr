#!/usr/bin/env bash
# Open the dashboard beside a coordinator's pane: Claude keeps the left side at
# full height, and on the right come a terminal, the report and the usage. The
# focus stays where it is.
#
#   open.sh <pane id> <folder> [--no-repo]
#
# It stops at the first herdr call that fails, and each pane is complete before
# the next one, so what is open by then works.
set -euo pipefail

[[ $# -eq 2 || ( $# -eq 3 && $3 == --no-repo ) ]] || { echo "usage: open.sh <pane id> <folder> [--no-repo]" >&2; exit 2; }
claude=$1 dir=$2 flag=${3:+ $3}
# As typed into the new pane's shell, whichever shell that is.
# shellcheck disable=SC2088
run="~/.claude/herdr-coord/dashboard/pane.sh"

# split <pane> <direction> <ratio> <name>: prints the new pane's id.
split() {
  local new
  new=$(herdr pane split "$1" --direction "$2" --ratio "$3" --cwd "$dir" --no-focus | jq -er '.result.pane.pane_id') \
    || { echo "open.sh: herdr couldn't open the $4 pane" >&2; return 1; }
  herdr pane rename "$new" "$4" >/dev/null
  echo "$new"
}

terminal=$(split "$claude" right 0.65 terminal)
report=$(split "$terminal" down 0.5 report)
herdr pane run "$report" "$run report$flag" >/dev/null
usage=$(split "$report" down 0.5 usage)
herdr pane run "$usage" "$run usage$flag" >/dev/null
