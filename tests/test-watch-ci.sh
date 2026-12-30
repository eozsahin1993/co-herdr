#!/usr/bin/env bash
# skills/heel-watch/watch-ci.sh with the real git and as a process of its own. What it says of which runs is in
# dashboard/src/watch_ci/tests/.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

watch="$root/skills/heel-watch/watch-ci.sh"
export WAIT_FIRST=0 WAIT_EVERY=0

# run_is <status> <conclusion>
run_is() { echo "[{\"workflowName\": \"checks\", \"status\": \"$1\", \"conclusion\": \"$2\", \"databaseId\": 7, \"event\": \"push\"}]" >"$FAKE/runs"; }

waits_and_prints_a_finished_run() {
  run_is in_progress ""
  "$watch" main feat/not-pushed >"$T/said" & local waits=$!
  sleep 1
  kill -0 "$waits" 2>/dev/null || fail "it didn't wait: $(cat "$T/said")"
  run_is completed failure
  wait "$waits" || fail "exit status $?"
  equals "$(cat "$T/said")" "main $(git rev-parse HEAD | cut -c1-7) failure 7 checks"
  called "gh run list --limit 100 --json"; called "-R example/app --branch main --commit $(git rev-parse HEAD)"
}

# Without CI it must not hang: a lead's wait would make it look busy for good.
gives_up_when_there_is_no_run() {
  WAIT_LOOKS=2 exits 1 "$watch" main feat/x; equals "$out" "no CI run for main feat/x"
  equals "$(grep -c '^gh run list' "$FAKE/calls")" 2
  git remote set-url origin "$T/gone"; WAIT_LOOKS=1 exits 1 "$watch" main; has "watch-ci.sh: git ls-remote origin: "; has "no CI run for main"
}

# Whatever failed there, GitHub says success.
a_try_is_no_ci() { run_is completed success; exits 1 "$watch" main try/x; has "CI says nothing on a branch called try/"; lacks "success 7"; }

wrong_calls_print_the_usage() { exits 2 "$watch"; has "usage: watch-ci.sh"; }

check waits_and_prints_a_finished_run
check gives_up_when_there_is_no_run
check a_try_is_no_ci
check wrong_calls_print_the_usage
finish
