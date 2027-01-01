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
here=$(CDPATH='' cd "$(dirname "$0")" && pwd)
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
    && is_clone && is_on_main && ! has_changes \
    && [[ $(git -C "$here" rev-list --count origin/main..HEAD 2>/dev/null) == 0 ]]
}
# goes_on_with <tag> <what to say>: the install.sh of that version, which may not know the notes in its dashboard/bin.
goes_on_with() {
  rm -f "$program_dir/bin/unused" "$program_dir/bin/failed"
  echo "version  $1$2"
  exec "$here/install.sh"
}
# is_clone: a git clone of its own, not a plain copy that sits in some other repo.
is_clone() { local top; top=$(git -C "$here" rev-parse --show-toplevel 2>/dev/null) && [[ $top -ef $here ]]; }
is_on_main() { [[ $(git -C "$here" symbolic-ref --quiet HEAD) == refs/heads/main ]]; }
has_changes() { [[ -n $(git --no-optional-locks -C "$here" status --porcelain --untracked-files=no) ]]; }
# latest_release: the tag of the latest one. Not from the tags: one whose checks failed has no release.
latest_release() {
  local url
  url=$(curl -fsSIL --retry 2 --connect-timeout 10 --max-time 30 -o /dev/null -w '%{url_effective}' \
    "https://github.com/eozsahin1993/herdr-heel/releases/latest" 2>/dev/null) || return 1
  [[ $url =~ /tag/(v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*))$ ]] && echo "${BASH_REMATCH[1]}"
}
# to_release <tag>: checks it out, as GitHub released it, whatever this clone has under the name.
to_release() {
  git -C "$here" fetch --quiet --force origin "refs/tags/$1:refs/tags/$1" \
    && git -C "$here" -c advice.detachedHead=false checkout --quiet --detach "refs/tags/$1"
}
# is_kept: whether what is checked out is on a branch or has a tag, so that nothing of it is lost once something else is.
is_kept() { [[ -n $(git -C "$here" for-each-ref --count=1 --contains HEAD 2>/dev/null) ]]; }
without_program() {
  local tag latest="heel update" only="missing  0.4.0: only that one can bring over an install from before it"
  # shellcheck source=bin/installed.sh
  source "$here/bin/installed.sh"
  if from_before; then
    # Its old command may be gone with the version that the clone is at now, so it doesn't wait for a program.
    if ! is_clone; then
      echo "$only, and $here is no clone that could go there. Get Heel with git clone, and run install.sh in that one" >&2
      return
    elif ! is_kept; then
      echo "$only, and $here has commits that are on no branch. Give them one first: git -C $here branch <name>. Then run install.sh again" >&2
      return
    fi
    ! is_on_main || latest+=" --main"
    if ! has_changes && to_release v0.4.0; then
      goes_on_with v0.4.0 " for now, as only that one can bring over an install from before it. For the latest: end the coordinators and general sessions that are open with /exit once their leads are done, bring them back with heel resume, then run: $latest"
    fi
    echo "$only, so run: git -C $here checkout v0.4.0 && $here/install.sh && $latest" >&2
  elif [[ $1 == [34] && $2 == 0 ]] && is_fresh && tag=$(latest_release) && to_release "$tag"; then
    goes_on_with "$tag" ", the latest release (to go to main instead: heel update --main)"
  fi
}

if [[ ! -x $program ]]; then
  # bash can know a folder for it even if nobody has set it.
  [[ $(declare -p HOME 2>/dev/null) == "declare -x"* && -n $HOME ]] \
    || { echo "Heel: HOME isn't set, so nobody can tell where Heel's files are" >&2; exit 1; }
  # Each install leaves this folder in its clone, and the first one from a clone moves that to the latest release. So where nobody has
  # installed yet, a note in there says so: from the start, or one that was stopped in between would leave the folder without it. With the
  # command there, someone has: then only the folder was cleared.
  if [[ ! -d $program_dir/bin && ! -L $HOME/.local/bin/heel ]]; then
    { mkdir -p "$program_dir/bin.new" && : >"$program_dir/bin.new/unused" && mv "$program_dir/bin.new" "$program_dir/bin"; } 2>/dev/null || true
  fi
  status=0; HEEL_RAN="$here/install.sh${*:+ $*}" "$here/dashboard/fetch.sh" || status=$?
  if [[ $status -ne 0 ]]; then
    [[ " $* " == *" --dry-run "* ]] || without_program "$status" $#
    echo "note     nothing was installed, and nothing outside of $here was changed: all of that needs the program" >&2
    exit 1
  fi
fi
exec "$program" install "$here" "$@"
