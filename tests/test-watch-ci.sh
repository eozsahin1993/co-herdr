#!/usr/bin/env bash
# skills/coh-watch/watch-ci.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

watch="$root/skills/coh-watch/watch-ci.sh"
export WAIT_FIRST=0 WAIT_EVERY=0

prints_a_finished_run() {
  echo '[{"status": "completed", "conclusion": "success", "databaseId": 7}]' >"$FAKE/runs"
  passes "$watch" main
  equals "$out" "main $(git rev-parse HEAD | cut -c1-7) success 7"
}

# Without CI it must not hang: a lead's wait would make it look busy for good.
gives_up_when_there_is_no_run() {
  WAIT_LOOKS=2 exits 1 "$watch" main
  equals "$out" "no CI run for main"
  equals "$(grep -c '^gh run list' "$FAKE/calls")" 2
}

wrong_calls_print_the_usage() { exits 2 "$watch"; has "usage: watch-ci.sh"; }

check prints_a_finished_run
check gives_up_when_there_is_no_run
check wrong_calls_print_the_usage
finish
