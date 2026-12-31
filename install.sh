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

# --- Where the program can't be had ---
# As in the minutes until CI has published main's, or on a machine without a ready-made one. The two moves of the clone that the program
# makes first (dashboard/src/install/mod.rs) need none, and lead to a version that has its own, or can do without.

# from_before: whether an install from before 0.4.0 is in use, by its link to the role: that was in a folder in ~/.claude. A main
# from shortly before 0.4.0 had it in $data already, but only the old command. Another program can be called coh too.
from_before() {
  local role to bin="$HOME/.local/bin"
  to=$(readlink "$bin/coh" || true)
  if [[ ! -L $bin/heel && $to == */bin/coh ]] && [[ ! -e $to || -e ${to%/bin/coh}/roles/coordinator.md ]]; then return 0; fi
  [[ ! -L $data/coordinator.md ]] || return 1
  for role in "$HOME"/.claude/*/coordinator.md; do
    if [[ -L $role && $(readlink "$role") == */roles/coordinator.md ]]; then return 0; fi
  done
  return 1
}
# is_fresh: whether nothing is installed on this machine, and nobody has installed from this clone, which is on main with nothing of the
# user's in it.
is_fresh() {
  [[ ! -e $HOME/.local/bin/heel && ! -L $HOME/.local/bin/heel && ! -e $data && ! -L $data && -e $program_dir/bin/unused ]] \
    && is_clone "$here" && [[ $(branch_of "$here") == main ]] && ! has_changes "$here" \
    && [[ $(git -C "$here" rev-list --count origin/main..HEAD 2>/dev/null) == 0 ]]
}
# goes_on_with <tag> <what to say>: the install.sh of that version, which may not know the notes in its dashboard/bin.
goes_on_with() {
  rm -f "$program_dir/bin/unused" "$program_dir/bin/failed"
  echo "version  $1$2"
  exec "$here/install.sh"
}
without_program() {
  local tag latest="heel update"
  # shellcheck source=/dev/null  # bin/version.sh, whose own look for a program would seem to be about this one
  source "$here/bin/version.sh"
  # shellcheck source=bin/installed.sh
  source "$here/bin/installed.sh"
  if from_before; then
    # Its old command may be gone with the version that the clone is at now, so it doesn't wait for a program.
    [[ $(branch_of "$here") != main ]] || latest+=" --main"
    if is_clone "$here" && ! has_changes "$here" && to_release "$here" v0.4.0; then
      goes_on_with v0.4.0 " for now, as only that one can bring over an install from before it. For the latest: end the coordinators and general sessions that are open with /exit once their leads are done, bring them back with heel resume, then run: $latest"
    fi
    echo "missing  0.4.0: only that one can bring over an install from before it, so run: git -C $here checkout v0.4.0 && $here/install.sh && $latest" >&2
  elif [[ $1 == [34] && $2 == 0 ]] && is_fresh && tag=$(latest_release) && [[ -n $tag ]] && to_release "$here" "$tag"; then
    goes_on_with "$tag" ", the latest release (to go to main instead: heel update --main)"
  fi
}

if [[ ! -x $program ]]; then
  # Each install leaves this folder in its clone, and the first one from a clone moves that to the latest release. So where nobody has
  # installed yet, a note in there says so.
  [[ -d $program_dir/bin ]] || { mkdir "$program_dir/bin" && : >"$program_dir/bin/unused"; } 2>/dev/null || true
  status=0; HEEL_RAN="$here/install.sh${*:+ $*}" "$here/dashboard/fetch.sh" || status=$?
  if [[ $status -ne 0 ]]; then
    [[ " $* " == *" --dry-run "* ]] || without_program "$status" $#
    echo "note     nothing was installed, and nothing outside of $here was changed: all of that needs the program" >&2
    exit 1
  fi
fi
exec "$program" install "$here" "$@"
