#!/usr/bin/env bash
# Link Heel into place, so a new version checked out here (`heel update`) is in use at once:
#   bin/heel               -> ~/.local/bin/heel
#   roles/coordinator.md   -> ~/.config/heel/coordinator.md (the role)
#   dashboard/             -> ~/.config/heel/dashboard (the panes beside a coordinator)
#   skills/<name>/         -> ~/.claude/skills/<name>
# A file already there that isn't this link is kept as <name>.before-heel
# (with the time added if that name is taken too).
#
# The first install on a machine moves a fresh clone from main to the latest release. --main keeps
# it on main, for work on Heel itself. An install that is there already stays on what it follows,
# and so does a clone that was ever installed from, as it may be in use from another home folder.
#
#   ./install.sh [--dry-run] [--main]
#
# The program does it: dashboard/src/install/. This only gets that, into this clone, and runs it. Every earlier version's
# `heel update` calls this one of the new version, so it has to work with nothing but a clone.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=dashboard/binary.sh
source "$here/dashboard/binary.sh"
if [[ ! -x $program ]] && ! HEEL_RAN="$here/install.sh" "$here/dashboard/fetch.sh"; then
  echo "note     nothing was installed or changed, as all of that needs the program" >&2
  exit 1
fi
exec "$program" install "$here" "$@"
