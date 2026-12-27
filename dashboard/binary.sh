# shellcheck shell=bash
# shellcheck disable=SC2034  # what it sets is for the script that sources it
# Sourced: where the panes' program is, in $program. It's written in Rust, in src/ here and in
# agents/, and ready-made for each machine: fetch.sh gets it, and build.sh builds it.
#
# Its name has a checksum of its sources. So a clone only ever runs the program that belongs to
# it, whatever commit it's at, and after a `git pull` that changed the sources it gets the new one.

program_dir=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# git, as it's needed anyway, and fast: this runs every few seconds for herdr's bar.
program_key=$(cd "$program_dir" && LC_ALL=C && cat Cargo.toml Cargo.lock src/*.rs ../agents/*.rs | git hash-object --stdin) || program_key=""
program_key=${program_key:0:12}
program="$program_dir/bin/coh-panes-$program_key"
