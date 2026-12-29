# shellcheck shell=bash
# shellcheck disable=SC2034  # what it sets is for the script that sources it
# Sourced: where the panes' program is, in $program. It's written in Rust, in src/ here and in
# agents/, and ready-made for each machine: fetch.sh gets it, and build.sh builds it. It reads and changes the settings too:
# for that, see settings-program.sh.
#
# Its name has a checksum of its sources, also those of each window's folder in src/. The tests have folders of their own, as a
# change of those alone needs no new program. So a clone only ever runs the program that belongs to
# it, whatever commit it's at, and after a `git pull` that changed the sources it gets the new one.

program_dir=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# git, as it's needed anyway, and fast: this runs every few seconds for herdr's bar.
program_key=$(
  cd "$program_dir" && LC_ALL=C && set -- Cargo.toml Cargo.lock ../agents/*.rs || exit 1
  for one in src/*.rs src/*/*.rs; do [[ $one == src/tests/* ]] || set -- "$@" "$one"; done
  cat "$@" | git hash-object --stdin
) || program_key=""
program_key=${program_key:0:12}
program="$program_dir/bin/heel-panes-$program_key"

# fetch_later: for what can't wait for the program or say that it's missing, such as herdr's bar.
# It's fetched in the background for the next time, and tried again only after two minutes.
fetch_later() {
  local tried="$program_dir/bin/tried"
  [[ ! -x $program && -z $(find "$tried" -mmin -2 2>/dev/null) ]] || return 0
  mkdir -p "$program_dir/bin" && touch "$tried" || return 0
  "$program_dir/fetch.sh" </dev/null >/dev/null 2>&1 &
}
