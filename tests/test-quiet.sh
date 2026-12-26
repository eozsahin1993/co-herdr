#!/usr/bin/env bash
# skills/watch/quiet.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

quiet="$root/skills/watch/quiet.sh"
# worker <status>: the one worker, on feat/x in workspace w1.
worker() { worktree feat/x; workspace w1 "$path" feat-x; agent w1 feat-x "$1"; }
# line <todo> <status> [<pull request>]: the one line it prints.
line() { passes "$quiet"; equals "$(xargs <<<"$out")" "$1 feat-x $2${3:+ $3}"; }

read_one_whose_turn_is_over() { worker idle; line read idle; }
read_a_done_one_with_its_pull_request() { worker "done"; pull open feat/x 42; line read "done" "#42"; }
read_a_blocked_one() { worker blocked; line read blocked; }
read_one_herdr_cant_tell() { worker unknown; line read unknown; }
wait_for_a_working_one() { worker working; line wait working; }

wait_for_a_background_job() {
  worker idle; claude_screen w1 "" "⏵⏵ auto mode on · 2 shells · ↓ to manage"
  line wait idle
}

text_about_shells_on_the_screen_is_no_background_job() {
  worker idle; claude_screen w1 '  screen w1 "2 shells still running"' "⏵⏵ auto mode on"
  line read idle
}

only_this_repos_workers_are_listed() {
  workspace w1 "$repo" own
  workspace w2 "$T/elsewhere" theirs idle "$T/code/other/.git"
  agent w1 own blocked; agent w2 theirs blocked
  passes "$quiet"; equals "$out" ""
}

coordinators_and_the_general_session_are_not_listed() {
  not_workers blocked
  passes "$quiet"; equals "$out" ""
}

a_worker_named_like_general_is_listed() {
  workspace w1 "$T/worktrees/docs-foo-general" docs-foo-general; agent w1 docs-foo-general blocked
  passes "$quiet"; has docs-foo-general
}

a_leads_helpers_are_not_listed() {
  worker blocked; agent w1 feat-x-tests "done"
  line read blocked
}

without_its_lead_the_helpers_are_listed() {
  worktree feat/x; workspace w1 "$path" feat-x; agent w1 feat-x-tests idle; agent w1 feat-x-docs working
  passes "$quiet"; has feat-x-tests; has feat-x-docs
}

held_and_to_review_topics_say_so() {
  worker idle; git config branch.feat/x.coordHold true; git config branch.feat/x.coordReview you
  line read "idle on hold: the user talks with its lead the user reviews it"
}

a_held_topic_without_a_lead_is_still_listed() {
  worktree feat/x; git config branch.feat/x.coordHold true
  git config branch.feat/long-gone.coordReview you
  passes "$quiet"; equals "$(xargs <<<"$out")" "read feat/x gone on hold: the user talks with its lead"
}

no_workers_is_no_error() { passes "$quiet"; equals "$out" ""; }

a_wrong_flag_prints_the_usage() { exits 2 "$quiet" --nonsense; has "usage: quiet.sh"; }

check read_one_whose_turn_is_over
check read_a_done_one_with_its_pull_request
check read_a_blocked_one
check read_one_herdr_cant_tell
check wait_for_a_working_one
check wait_for_a_background_job
check text_about_shells_on_the_screen_is_no_background_job
check only_this_repos_workers_are_listed
check coordinators_and_the_general_session_are_not_listed
check a_worker_named_like_general_is_listed
check a_leads_helpers_are_not_listed
check without_its_lead_the_helpers_are_listed
check held_and_to_review_topics_say_so
check a_held_topic_without_a_lead_is_still_listed
check no_workers_is_no_error
check a_wrong_flag_prints_the_usage
finish
