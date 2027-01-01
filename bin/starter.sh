#!/usr/bin/env bash
# Each script of Heel's that is all in the program now: at its old path is a link to this, as open sessions, skills and roles name
# that one. It runs the program's command of the same name, so topic.sh is `heel topic`, or else the one that is named here for it, and
# gets the program first if it isn't there.
# dashboard/src/main.rs has the list of them, and the folder of each there says what it's for.
set -euo pipefail
at=${BASH_SOURCE[0]}  # $0 has no folder if `bash topic.sh` found it in the PATH
name=${at##*/} here=.
command=${name%.sh}
case $name in
  start.sh) command=start-coordinator ;;
  open.sh) command=layout ;;
  settings.sh|sweep-loop.sh) command=$name ;;
esac
[[ $at != */* ]] || here=${at%/*}
leads=$(readlink "$at") || { echo "$at has to be a link to bin/starter.sh of Heel's clone, and it's a file of its own" >&2; exit 1; }
# shellcheck source=dashboard/binary.sh
source "$here/${leads%/*}/../dashboard/binary.sh"
run_program "$command" "$@"
