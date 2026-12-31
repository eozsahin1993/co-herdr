# shellcheck shell=bash
# shellcheck disable=SC2034  # what it sets is for the script that sources it
# Sourced: where Heel's program is, in $program. It draws the panes, and does what has moved into it from the scripts. It's written
# in Rust, in src/ here and in agents/, and ready-made for each machine: fetch.sh gets it, and build.sh builds it. It reads and
# changes the settings too: for that, see settings-program.sh.
#
# Its name has a checksum of its sources, all but the tests (sources.sh). So a clone only ever runs the program that belongs to
# it, whatever commit it's at, and after a `git pull` that changed the sources it gets the new one. Only bin/guard.sh, which can't wait
# for that, goes on with the one from before until then.

program_dir=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=dashboard/sources.sh
source "$program_dir/sources.sh"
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

# is_recent <note>: whether it was made in the last two minutes. One from the future isn't, as when the clock was set back: nothing would
# be tried again until it has caught up.
is_recent() {
  local at
  at=$(LC_ALL=C stat -c %Y "$1" 2>/dev/null || LC_ALL=C stat -f %m "$1" 2>/dev/null) || return 1
  at=$(($(date +%s) - at)); ((at >= 0 && at < 120))
}

# fetch_later: for what can't wait for the program or say that it's missing, such as herdr's bar.
# It's fetched in the background for the next time, and tried again only after two minutes.
fetch_later() {
  local tried="$program_dir/bin/tried"
  if [[ -x $program ]] || is_recent "$tried"; then return 0; fi
  mkdir -p "$program_dir/bin" && : >"$tried" || return 0
  "$program_dir/fetch.sh" </dev/null >/dev/null 2>&1 &
}

# fetch_failed: whether it isn't there, and this version of it couldn't be had in the last two minutes, whoever tried. For what runs again
# and again and would fetch it right here each time, as Claude Code's hooks would until CI has published it. Not for what runs only once,
# such as when a session begins: there is no next time then.
fetch_failed() {
  local failed="$program_dir/bin/failed"
  [[ ! -x $program && $(cat "$failed" 2>/dev/null) == "$program_key" ]] && is_recent "$failed"
}
