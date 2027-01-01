# shellcheck shell=bash
# shellcheck disable=SC2154  # binary.sh sets the names of the program
# Sourced by Claude Code's hooks, after dashboard/binary.sh, for when Heel's program isn't there, as after a `git pull` that changed it.
# They have only some seconds and must lose nothing, so they can't do as bin/starter.sh does. The one from before goes on until the new one
# has come: fetch.sh removes it only then.

# from_before <command>: runs that with each program that is there, the newest first, until one can do it. Fails if none can. One that
# doesn't know how hasn't read anything yet.
from_before() {
  local all=("${BASH_SOURCE[0]%/*}"/../dashboard/bin/heel-*) at newest
  while [[ ${#all[@]} -gt 0 ]]; do
    newest=""
    for at in "${!all[@]}"; do [[ -n $newest && ! ${all[at]} -nt ${all[newest]} ]] || newest=$at; done
    if "$1" "${all[newest]}"; then return 0; fi
    unset "all[newest]"
  done
  return 1
}

# fetch_again: fetch_later, also if it couldn't be had just now. For what comes only once.
fetch_again() {
  if fetch_failed; then rm -f "$program_dir/bin/tried"; fi
  fetch_later
}

# comes: waits for the one that is being fetched. Fails if nobody does that, if it can't be had, or after ten seconds: Claude Code ends a
# hook after twenty.
comes() {
  local end=$((SECONDS + 10))
  until [[ -x $program ]]; do
    if ! is_noted tried || fetch_failed || ((SECONDS >= end)); then return 1; fi
    sleep 0.2
  done
}
