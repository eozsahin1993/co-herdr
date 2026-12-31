#!/usr/bin/env bash
# What `heel report`, `heel usage` and `heel settings` run: that screen of the dashboard,
# live, right in this terminal. The dashboard's own panes run the same.
#
#   show.sh report|usage [--no-repo] [--once]
#   show.sh report|usage|settings --chat
#   show.sh settings [--here|--start]
#
# It's about the project of the folder it runs in or, in a folder without a repository, that of
# the coordinator whose workspace this is.
# --no-repo is for a coordinator without a code repository. Without it, this looks by itself.
# --chat is for a Claude session, and what /heel report runs: it opens the pane again if it
# was closed, and prints what it shows as a short list, as panes can't be seen on the phone.
# Outside a coordinator's workspace it opens nothing, and prints the list all the same.
#
# The program does it: src/show/. This only runs it.
set -euo pipefail

# shellcheck source=dashboard/binary.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/binary.sh"
case ${1:-} in
  report|usage|settings) run_program "$@" ;;
  *) echo "usage: show.sh report|usage [--no-repo] [--once]  |  show.sh report|usage|settings --chat  |  show.sh settings [--here|--start]" >&2; exit 2 ;;
esac
