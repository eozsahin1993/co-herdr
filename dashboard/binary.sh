# shellcheck shell=bash
# shellcheck disable=SC2034  # what it sets is for the script that sources it
# Sourced: where Heel's program is, in $program. It draws the panes, and does what has moved into it from the scripts. It's written
# in Rust, in src/ here and in agents/, and ready-made for each machine: fetch.sh gets it, and build.sh builds it. It reads and
# changes the settings too.
#
# Its name has a checksum of its sources, all but the tests. So a clone only ever runs the program that belongs to
# it, whatever commit it's at, and after a `git pull` that changed the sources it gets the new one. Only Claude Code's hooks, which can't
# wait for that, go on with the one from before until then: see bin/before.sh.

program_dir=$(CDPATH='' cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# rust_in <folder>: sets $rust to the Rust files in it and in all folders below, however deep, the nearest first. Not those in a
# folder called tests, as a change of those alone needs no new program. With bash alone, as it runs every few seconds for
# herdr's bar.
rust_in() {
  local below=$1 one
  rust=()
  while compgen -G "$below/*" >/dev/null; do
    # shellcheck disable=SC2231  # not in quotes: $below has a * for each folder
    for one in $below/*.rs; do
      [[ ! -e $one || $one == */tests/* ]] || rust+=("$one")
    done
    below+="/*"
  done
}
# git, as it's needed anyway, and fast: this runs every few seconds for herdr's bar.
program_key=$(
  cd "$program_dir" && LC_ALL=C && rust_in src || exit 1
  cat Cargo.toml Cargo.lock ../agents/*.rs "${rust[@]}" | git hash-object --stdin
) || program_key=""
program_key=${program_key:0:12}
program="$program_dir/bin/heel-$program_key"

# run_program <words>: the program, in place of the script that calls this. If it isn't there, as after a `git pull` that changed it,
# it's fetched right here. What the user ran is in $HEEL_RAN, or else it's that script.
run_program() {
  local ran=${HEEL_RAN:-$0}
  unset HEEL_RAN  # it's not about what the program starts
  if [[ ! -x $program ]]; then HEEL_RAN=$ran "$program_dir/fetch.sh" >&2 || exit 1; fi
  exec "$program" "$@"
}

# is_noted <note>: whether that was noted beside the programs in the last two minutes, and about this version. One from the future isn't
# recent, as when the clock was set back: nothing would be tried again until it has caught up.
is_noted() {
  local note="$program_dir/bin/$1" at
  [[ $(head -n 1 "$note" 2>/dev/null) == "$program_key" ]] || return 1
  at=$(LC_ALL=C stat -c %Y "$note" 2>/dev/null || LC_ALL=C stat -f %m "$note" 2>/dev/null) || return 1
  at=$(($(date +%s) - at)); ((at >= 0 && at < 120))
}

# fetch_later: for what can't wait for the program or say that it's missing, such as herdr's bar.
# It's fetched in the background for the next time, and tried again only after two minutes.
fetch_later() {
  if [[ -x $program ]] || is_noted tried; then return 0; fi
  { mkdir -p "$program_dir/bin" && echo "$program_key" >"$program_dir/bin/tried"; } 2>/dev/null || return 0
  rm -f "$program_dir/bin/failed"  # it may come now
  "$program_dir/fetch.sh" </dev/null >/dev/null 2>&1 &
}

# fetch_failed: whether it isn't there, and this version of it couldn't be had in the last two minutes, whoever tried.
fetch_failed() { [[ ! -x $program ]] && is_noted failed; }
