#!/usr/bin/env bash
# skills/heel-watch/listen.sh with the real git, hook, lock and processes. The rest of it is in dashboard/src/listen/tests/.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/turns.sh
source "$(dirname "$0")/turns.sh"

listen="$watch/listen.sh"
export LISTEN_EVERY=0.1 LISTEN_HOLD=0.3 WAIT_FIRST=0 WAIT_EVERY=0.1

# topic: the lead of feat/x, in a workspace of its own, and from then on its coordinator in the main checkout, whose session is this one.
topic() { lead "$@"; workspace w1 "$path" feat-x; cd "$repo" || exit 1; export ITS_FILE=$TURN_FILE; unset TURN_FILE; }
its() { cd "$path" || exit 1; TURN_FILE=$ITS_FILE "$@"; cd "$repo" || exit 1; }  # that happens in its worktree, as with its hook
# session: a process that is one, as long as it isn't killed.
session() { sleep 60 & session=$!; disown "$session"; }
# until_so <command>...: at most for some seconds.
until_so() { local tries; for (( tries = 0; tries < 100; tries++ )); do ! "$@" 2>/dev/null || return 0; sleep 0.05; done; fail "it never came to: $*"; }
runs() { [[ $(cat "$repo/.git/heel-listen.lock" 2>/dev/null) == "$1 "* ]]; }
knows() { jq -e --arg name "$1" 'any(.leads[], .branches[]; .name == $name)' "$repo/.git/heel-listen.json" >/dev/null; }

what_comes_first_ends_it_and_the_next_one_has_the_rest() {
  topic working; its asks
  "$listen" >"$T/first" 2>&1 & local first=$!
  until_so knows feat-x; its now_is blocked; wait "$first" || fail "it failed: $(cat "$T/first")"; equals "$(cat "$T/first")" "feat-x blocked"
  # Nobody listens now. It's sent back for a handover once, and gives none.
  its now_is idle; its stop "It is green."; its stop "It is green."
  passes "$listen"; equals "$(head -1 <<<"$out")" "feat-x settled, without a handover, though it was asked for one"; has "> it said: It is green."; has "in force now:"
  "$listen" >"$T/none" 2>&1 & local next=$!; disown "$next"; sleep 1; kill "$next"; equals "$(cat "$T/none")" ""
}

one_that_runs_is_not_joined_by_another() {
  topic working
  session; CLAUDE_PID=$session "$listen" >"$T/first" 2>&1 & local first=$!
  until_so runs "$session"
  CLAUDE_PID=$session passes "$listen" main; has "one listens for this session already, now also for main"
  # The one that runs has that branch now.
  echo '[{"workflowName": "checks", "status": "completed", "conclusion": "success", "databaseId": 7, "event": "push"}]' >"$T/runs"
  mv "$T/runs" "$FAKE/runs"; wait "$first" || fail "it failed: $(cat "$T/first")"
  equals "$(cat "$T/first")" "main $(git rev-parse --short=7 HEAD) success 7"
  knows main && fail "it still waits for main"; kill "$session"
}

# Killed, it leaves nothing behind that keeps the next one from it.
its_lock_goes_with_it() {
  topic working; session; CLAUDE_PID=$session "$listen" >/dev/null 2>&1 & until_so runs "$session"
  local one=$!; disown "$one"; kill -KILL "$one"; its now_is blocked
  passes "$listen"; equals "$out" "feat-x blocked"; kill "$session"
}

# It would wake nobody, and what it tells would be lost.
it_ends_with_its_session() {
  topic working; session; CLAUDE_PID=$session "$listen" >"$T/first" 2>&1 & local first=$!
  until_so runs "$session"; kill "$session"; wait "$first"; equals "$(cat "$T/first")" ""
  its now_is blocked; passes "$listen"; equals "$out" "feat-x blocked"
}

what_a_session_may_not_have_read_the_next_one_is_told() {
  topic blocked; session; CLAUDE_PID=$session passes "$listen"; equals "$out" "feat-x blocked"; kill "$session"
  passes "$listen"; has "to a session that has ended since"; equals "$(tail -1 <<<"$out")" "feat-x blocked"
}

wrong_calls_say_so() {
  topic; exits 2 "$listen" --now; has "usage: listen.sh"; exits 1 "$listen" try/x; has "CI says nothing on a branch called try/"
  TURN_FILE="$T/mine" exits 1 "$listen"; has "it's for a coordinator"
}

check what_comes_first_ends_it_and_the_next_one_has_the_rest
check one_that_runs_is_not_joined_by_another
check its_lock_goes_with_it
check it_ends_with_its_session
check what_a_session_may_not_have_read_the_next_one_is_told
check wrong_calls_say_so
finish
