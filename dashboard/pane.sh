#!/usr/bin/env bash
# Run one live pane of the dashboard in this terminal, or say what it's missing.
# show.sh runs it, for `heel report`, `heel usage` and `heel settings`.
#
#   pane.sh report|usage [--no-repo] [--once|--chat]
#   pane.sh settings [--here|--start]
set -uo pipefail

# shellcheck source=dashboard/binary.sh
source "$(dirname "$0")/binary.sh"
screen=${1:-}
case $screen in
  report) tools="herdr git" ;;
  usage|settings) tools="git" ;;
  *) echo "usage: pane.sh report|usage [--no-repo] [--once|--chat] | settings [--here|--start]" >&2; exit 2 ;;
esac

missing=""
for tool in $tools; do
  command -v "$tool" >/dev/null || missing="${missing:+$missing, }$tool"
done
if [[ -n $missing ]]; then
  echo "The $screen pane can't run without: $missing"
  echo "Install that, then run in a terminal: heel $screen"
  exit 1
fi
# After a `git pull` that changed the program, it's fetched right here.
if [[ ! -x $program ]]; then "$program_dir/fetch.sh" >&2 || exit 1; fi
exec "$program" "$@"
