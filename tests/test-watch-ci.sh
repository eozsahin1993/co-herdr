#!/usr/bin/env bash
# skills/heel-watch/watch-ci.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

watch="$root/skills/heel-watch/watch-ci.sh"
export WAIT_FIRST=0 WAIT_EVERY=0

prints_a_finished_run() {
  echo '[{"status": "completed", "conclusion": "success", "databaseId": 7}]' >"$FAKE/runs"
  passes "$watch" main
  equals "$out" "main $(git rev-parse HEAD | cut -c1-7) success 7"
}

# runs <workflow> <status> <conclusion> <id> [<event>]...: what GitHub has, five words per run.
runs() {
  local all='[]'
  while [[ $# -gt 0 ]]; do
    all=$(jq -c --arg w "$1" --arg s "$2" --arg c "$3" --argjson id "$4" --arg e "$5" \
      '. + [{workflowName: $w, status: $s, conclusion: $c, databaseId: $id, event: $e}]' <<<"$all")
    shift 5
  done
  echo "$all" >"$FAKE/runs"
}
# says <rest of the line>
says() { passes "$watch" main; equals "$out" "main $(git rev-parse HEAD | cut -c1-7) $1"; }

waits_for_every_run_of_the_commit() {
  runs panes completed success 8 push checks in_progress "" 7 push
  "$watch" main >"$T/said" & local waits=$!
  sleep 1
  kill -0 "$waits" 2>/dev/null || fail "it didn't wait for checks: $(cat "$T/said")"
  runs panes completed success 8 push checks completed success 7 push
  wait "$waits" || fail "exit status $?"
  equals "$(cat "$T/said")" "main $(git rev-parse HEAD | cut -c1-7) success 8"
}

one_that_went_wrong_is_named() {
  runs panes completed success 9 push checks completed failure 7 push docs completed cancelled 8 push
  says "failure 7 checks"
  # Its runner never came.
  runs panes completed cancelled 7 push checks completed success 8 push
  says "cancelled 7 panes"
  runs checks completed success 7 push checks completed timed_out 8 pull_request
  says "timed_out 8 checks"
}

skipped_ones_and_earlier_tries_do_not_count() {
  runs checks completed cancelled 6 push checks completed success 7 push docs completed skipped 8 push
  says "success 7"
}

# With a pull request, what ran at the push is skipped for that. And a run that the next push ended is the older commit's.
the_push_counts_beside_the_pull_request() {
  runs checks completed success 7 push checks completed skipped 8 pull_request perf in_progress "" 9 pull_request
  "$watch" main >"$T/said" & local waits=$!
  sleep 1; kill -0 "$waits" 2>/dev/null || fail "it didn't wait for perf: $(cat "$T/said")"
  runs checks completed success 7 push checks completed skipped 8 pull_request perf completed success 9 pull_request
  wait "$waits" || fail "exit status $?"; [[ $(cat "$T/said") == *" success 9" ]] || fail "$(cat "$T/said")"
  runs checks completed failure 7 push checks completed skipped 8 pull_request; says "failure 7 checks"
  # The older commit's, and that of another branch on this one.
  local head; head=$(git rev-parse HEAD)
  runs checks completed cancelled 6 push checks completed cancelled 9 push checks completed success 8 push
  jq -c --arg head "$head" '.[0].headSha = "older" | .[1:] |= map(.headSha = $head) | .[1].headBranch = "feat/other" | .[2].headBranch = "main"' "$FAKE/runs" >"$T/all"
  mv "$T/all" "$FAKE/runs"; says "success 8"
}

# Without CI it must not hang: a lead's wait would make it look busy for good.
gives_up_when_there_is_no_run() {
  WAIT_LOOKS=2 exits 1 "$watch" main
  equals "$out" "no CI run for main"
  equals "$(grep -c '^gh run list' "$FAKE/calls")" 2
}

wrong_calls_print_the_usage() { exits 2 "$watch"; has "usage: watch-ci.sh"; }

check prints_a_finished_run
check waits_for_every_run_of_the_commit
check one_that_went_wrong_is_named
check skipped_ones_and_earlier_tries_do_not_count
check the_push_counts_beside_the_pull_request
check gives_up_when_there_is_no_run
check wrong_calls_print_the_usage
finish
