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

for word in "$@"; do
  case $word in --dry-run|--main) ;; *) echo "usage: ./install.sh [--dry-run] [--main]" >&2; exit 2 ;; esac
done
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=dashboard/binary.sh
source "$here/dashboard/binary.sh"

# to_release_first: a fresh clone goes to the latest release anyway, so it doesn't have to wait until CI has published main's program: the
# release has its own. Only for the first install on a machine, and with nothing of the user's in the clone.
to_release_first() {
  local old tag
  # shellcheck source=/dev/null  # bin/version.sh, whose own look for a program would seem to be about this one
  source "$here/bin/version.sh"
  # shellcheck source=bin/installed.sh
  source "$here/bin/installed.sh"
  for old in "$HOME/.local/bin/heel" "$HOME/.local/bin/coh" "$data" "$HOME"/.claude/*/coordinator.md; do
    [[ ! -e $old && ! -L $old ]] || return 1
  done
  [[ -e $here/dashboard/bin/unused ]] && is_clone "$here" && [[ $(branch_of "$here") == main ]] && ! has_changes "$here" \
    && [[ $(git -C "$here" rev-list --count origin/main..HEAD 2>/dev/null) == 0 ]] || return 1
  tag=$(latest_release) && [[ -n $tag ]] && to_release "$here" "$tag" || return 1
  rm -f "$here/dashboard/bin/unused" "$here/dashboard/bin/failed"  # that version may not know them
  echo "version  $tag, the latest release, which has a program of its own (to go to main instead: heel update --main)"
}

if [[ ! -x $program ]]; then
  # Each install leaves this folder in its clone, and the first one from a clone moves that to the latest release. So where nobody has
  # installed yet, a note in there says so.
  [[ -d $program_dir/bin ]] || { mkdir "$program_dir/bin" && : >"$program_dir/bin/unused"; } 2>/dev/null || true
  status=0; HEEL_RAN="$here/install.sh${*:+ $*}" "$here/dashboard/fetch.sh" || status=$?
  if [[ $status == [34] && $# -eq 0 ]] && to_release_first; then exec "$here/install.sh"; fi
  if [[ $status -ne 0 ]]; then
    echo "note     nothing was installed or changed, as all of that needs the program" >&2
    exit 1
  fi
fi
exec "$program" install "$here" "$@"
