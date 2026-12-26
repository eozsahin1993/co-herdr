#!/usr/bin/env bash
# What `coordinator report` and `coordinator usage` run: that screen of the dashboard,
# live, right in this terminal. The dashboard's own panes run the same.
#
#   show.sh report|usage [--no-repo] [--once]
#   show.sh report|usage --chat
#
# --no-repo is for a coordinator without a code repository. Without it, this looks by itself.
# --chat is for a Claude session, and what /coord report runs: it opens the pane again if it
# was closed, and prints what it shows as a short list, as panes can't be seen on the phone.
# Outside a coordinator's workspace it opens nothing, and prints the list all the same.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=dashboard/workspace.sh
source "$here/workspace.sh"
usage() { echo "usage: coordinator ${tiles// /|} [--no-repo] [--once]  |  coordinator ${tiles// /|} --chat" >&2; exit 2; }
is_tile "${1:-}" || usage
screen=$1 flags=" ${*:2} "
case $flags in
  "  "|" --no-repo "|" --once "|" --no-repo --once "|" --once --no-repo "|" --chat ") ;;
  *) usage ;;
esac

if [[ $flags != *" --no-repo "* ]]; then
  ours=false
  if find_coordinator "${HERDR_WORKSPACE_ID:-}" 2>/dev/null; then ours=true; fi
  if [[ $flags == *" --chat "* ]]; then
    if $ours; then
      # The list is worth having when the pane can't be opened, too.
      "$here/open.sh" --only "$screen" 2>&1 || true
      cd "$dir"
    else
      echo "layout: no pane opened, as this isn't a coordinator's session"
    fi
    echo
  fi
  if ! git rev-parse --git-common-dir >/dev/null 2>&1; then
    # Without a repository, the report is about the agents beside the coordinator.
    if [[ $screen == report ]] && ! $ours; then
      echo "No report here: this folder has no repository, and this isn't a coordinator's workspace" >&2; exit 1
    fi
    set -- "$@" --no-repo
  elif $ours && $no_repo && [[ $(pwd -P)/ == "$dir"/* ]]; then
    set -- "$@" --no-repo  # its git is something else, like a notes vault's backup
  fi
fi
exec "$here/pane.sh" "$@"
