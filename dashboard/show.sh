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
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=dashboard/workspace.sh
source "$here/workspace.sh"
if [[ ${1:-} == settings ]]; then
  # settings.sh finds out by itself which project the folder is of.
  [[ ${2:-} == --chat ]] || exec "$here/pane.sh" "$@"
  if find_coordinator "${HERDR_WORKSPACE_ID:-}" 2>/dev/null; then
    "$here/open.sh" --only settings 2>&1 || true
    cd "$dir"
  else
    echo "layout: no pane opened, as this isn't a coordinator's session"
  fi
  echo
  # shellcheck source=bin/installed.sh
  source "$(cd -P "$here" && pwd)/../bin/installed.sh"
  exec "$settings_sh" show --chat
fi
is_tile "${1:-}" || { echo "usage: show.sh ${tiles// /|} [--no-repo] [--once]  |  show.sh ${tiles// /|} --chat" >&2; exit 2; }
screen=$1 flags=" ${*:2} "
case $flags in
  "  "|" --no-repo "|" --once "|" --no-repo --once "|" --once --no-repo "|" --chat ") ;;
  *)
    wrong="these don't go together:$flags"
    for flag in "${@:2}"; do
      case $flag in --no-repo|--once|--chat) ;; *) wrong="$screen doesn't know $flag"; break ;; esac
    done
    echo "heel: ${wrong% }. See: heel help $screen" >&2; exit 2 ;;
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
  look() { if git rev-parse --git-common-dir >/dev/null 2>&1; then in_repo=true; else in_repo=false; fi; }
  look
  if $ours && ! $in_repo; then cd "$dir"; look; fi
  if $ours && $no_repo && [[ $(pwd -P)/ == "$dir"/* ]]; then
    # The report is about the agents beside it, also if its git is something else, like a notes vault's backup.
    set -- "$@" --no-repo
  elif ! $in_repo; then
    if [[ $screen == report ]]; then
      echo "No report here: this folder has no repository, and this isn't a coordinator's workspace" >&2; exit 1
    fi
    set -- "$@" --no-repo
  fi
fi
exec "$here/pane.sh" "$@"
