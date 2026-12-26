#!/usr/bin/env bash
# Run one live pane of the dashboard in this terminal, or say what it's missing.
# show.sh runs it, for `coordinator report` and `coordinator usage`.
#
#   pane.sh report|usage [--no-repo] [--once|--chat]
set -uo pipefail

here=$(cd "$(dirname "$0")" && pwd)
screen=${1:-}
case $screen in
  report) tools="herdr git" ;;
  usage) tools="git" ;;
  *) echo "usage: pane.sh report|usage [--no-repo] [--once|--chat]" >&2; exit 2 ;;
esac

missing=""
# Asked to run, not only looked up: macOS has a python3 that is just an offer to install one.
python3 -I -c 'import sys; sys.exit(sys.version_info < (3, 8))' >/dev/null 2>&1 || missing="python3 (3.8 or later)"
for tool in $tools; do
  command -v "$tool" >/dev/null || missing="${missing:+$missing, }$tool"
done
if [[ -n $missing ]]; then
  echo "The $screen pane can't run without: $missing"
  echo "Install that, then run in a terminal: coordinator $screen"
  exit 1
fi
exec python3 -I "$here/dashboard.py" "$@"
