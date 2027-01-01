#!/usr/bin/env bash
# Each script of Heel's that is all in the program now: at its old path is a link to this, as open sessions, skills and roles name
# that one. It runs the program's command of the same name, so topic.sh is `heel topic`, and gets the program first if it isn't there.
# dashboard/src/main.rs has the list of them, and the folder of each there says what it's for.
set -euo pipefail
name=${0##*/} here=.
[[ $0 != */* ]] || here=${0%/*}
leads=$(readlink "$0")
# shellcheck source=dashboard/binary.sh
source "$here/${leads%/*}/../dashboard/binary.sh"
run_program "${name%.sh}" "$@"
