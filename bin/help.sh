# shellcheck shell=bash disable=SC2154  # $self is bin/heel's
# Sourced by bin/heel: what `heel help` and `heel help <command>` say, and what a mistake gets.
# The program has the texts: dashboard/src/help/view/texts.rs.

# show_help [<command>]: shows it, and ends there.
show_help() {
  for_claude "${1:-}"
  # shellcheck source=dashboard/binary.sh
  source "$(dirname "$self")/../dashboard/binary.sh"
  run_program help "$@"
}

# wrong <command, or nothing> <what is wrong> [<exit status>]: one line, and where to read more.
wrong() { echo "heel: $2. See: heel help${1:+ $1}" >&2; exit "${3:-2}"; }
