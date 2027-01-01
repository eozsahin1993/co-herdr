#!/usr/bin/env bash
# tests/lib.sh: what it keeps from the tests
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# A lead of this repo runs these tests, and has a file of its own. Nor may anything of its herdr or git get in, which could be about
# another repo. One after the other: with the first still there, the tests would go on with the second.
nothing_of_the_callers_gets_in() {
  # shellcheck disable=SC2016  # for the bash that it's run in
  local left='source "$1/tests/lib.sh"; compgen -e | grep -E "^(TURN_|CLAUDE_PID$|HERDR_|GIT_)"'
  equals "$(HEEL_WORKER=1 HERDR_PANE_ID=w9 TURN_FILE=/nowhere/a.json CLAUDE_PID=1 bash -c "$left" test-x.sh "$root")" ""
  equals "$(GIT_DIR=/nowhere/.git GIT_WORK_TREE=/nowhere bash -c "$left" test-x.sh "$root")" ""
}

check nothing_of_the_callers_gets_in
finish
