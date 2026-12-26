#!/usr/bin/env bash
# skills/watch/quiet.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

quiet="$root/skills/watch/quiet.sh"
at_minute() { echo $((1000000 + $1 * 60)) >"$FAKE/now"; }
# worker <status> <state_change_seq>: the one worker, as herdr lists it now.
worker() { rm -f "$FAKE/agents"; agent w1 feat-x "$1" "$2"; }
one_workspace() { worktree feat/x; workspace w1 "$path" feat-x; }
# age <minutes>: feat-x is listed with that many minutes.
age() { [[ $out =~ feat-x\ +[a-z]+\ +$1\ min ]] || fail "expected feat-x at $1 min" "output: $out"; }

the_clock_starts_at_the_first_look() {
  one_workspace; worker idle 5
  at_minute 0; passes "$quiet"; equals "$out" ""
  at_minute 59; passes "$quiet"; equals "$out" ""
  at_minute 60; passes "$quiet"; age 60
  at_minute 75; passes "$quiet"; age 75
}

a_new_state_change_restarts_the_clock() {
  one_workspace; worker idle 5
  at_minute 0; passes "$quiet"
  worker idle 7
  at_minute 90; passes "$quiet"; equals "$out" ""
  at_minute 149; passes "$quiet"; equals "$out" ""
  at_minute 150; passes "$quiet"; age 60
}

each_worker_has_its_own_clock() {
  one_workspace; worker idle 5
  at_minute 0; passes "$quiet"
  worktree feat/y; workspace w2 "$path" feat-y; agent w2 feat-y idle 5
  at_minute 60; passes "$quiet"; age 60; lacks feat-y
}

minutes_sets_how_long_is_quiet() {
  one_workspace; worker "done" 5
  at_minute 0; passes "$quiet"
  at_minute 10; passes "$quiet" --minutes 11; equals "$out" ""
  passes "$quiet" --minutes 10; age 10
}

blocked_is_listed_at_once_with_its_pull_request() {
  one_workspace; worker blocked 5; pull open feat/x 42
  passes "$quiet"; age 0; has "#42"
}

a_working_worker_is_listed_only_with_all() {
  one_workspace; worker working 5
  at_minute 0; passes "$quiet"
  at_minute 500; passes "$quiet"; equals "$out" ""
  passes "$quiet" --all; age 500
}

a_background_job_is_not_quiet() {
  one_workspace; worker idle 5; screen w1 "2 shells still running"
  at_minute 0; passes "$quiet"
  at_minute 500; passes "$quiet"; equals "$out" ""
}

only_this_repos_workers_are_listed() {
  workspace w1 "$repo" own
  workspace w2 "$T/elsewhere" theirs idle "$T/code/other/.git"
  agent w1 own blocked; agent w2 theirs blocked
  passes "$quiet" --all; equals "$out" ""
}

coordinators_and_the_general_session_are_not_listed() {
  not_workers blocked
  passes "$quiet" --all; equals "$out" ""
}

a_worker_named_like_general_is_listed() {
  workspace w1 "$T/worktrees/docs-foo-general" docs-foo-general; agent w1 docs-foo-general blocked
  passes "$quiet"; has docs-foo-general
}

no_workers_is_no_error() { passes "$quiet"; equals "$out" ""; }

a_wrong_flag_prints_the_usage() { exits 2 "$quiet" --nonsense; has "usage: quiet.sh"; }

check the_clock_starts_at_the_first_look
check a_new_state_change_restarts_the_clock
check each_worker_has_its_own_clock
check minutes_sets_how_long_is_quiet
check blocked_is_listed_at_once_with_its_pull_request
check a_working_worker_is_listed_only_with_all
check a_background_job_is_not_quiet
check only_this_repos_workers_are_listed
check coordinators_and_the_general_session_are_not_listed
check a_worker_named_like_general_is_listed
check no_workers_is_no_error
check a_wrong_flag_prints_the_usage
finish
