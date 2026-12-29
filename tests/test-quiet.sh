#!/usr/bin/env bash
# skills/coh-watch/quiet.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

quiet="$root/skills/coh-watch/quiet.sh" topic="$root/skills/coh-watch/topic.sh"
# lead <status>: the one lead, on feat/x in workspace w1.
lead() { worktree feat/x; workspace w1 "$path" feat-x; agent w1 feat-x "$1"; }
# line <todo> <status> [<pull request>]: the one line it prints.
line() { passes "$quiet"; equals "$(xargs <<<"$out")" "$1 feat-x $2${3:+ $3}"; }

read_one_whose_turn_is_over() { lead idle; line read idle; }
read_a_done_one_with_its_pull_request() { lead "done"; pull open feat/x 42; line read "done" "#42"; }
read_a_blocked_one() { lead blocked; line read blocked; }
read_one_herdr_cant_tell() { lead unknown; line read unknown; }
wait_for_a_working_one() { lead working; line wait working; }

wait_for_a_background_job() {
  lead idle; claude_screen w1 "" "⏵⏵ auto mode on · 2 shells · ↓ to manage"
  line wait idle
}

# turn <JSON>: what its hook wrote down.
turn() { mkdir -p "$repo/.git/worktrees/feat-x/turns"; jq -nc --argjson pid $$ "{version: 1, role: \"lead\", pid: \$pid} + $1" >"$repo/.git/worktrees/feat-x/turns/feat-x.json"; }
what_the_hook_wrote_counts_and_not_the_screen() {
  lead idle; claude_screen w1 "" "⏵⏵ auto mode on · 1 shell · ↓ to manage"
  turn '{turn: {n: 2, how: "done", ended: 1, waits: []}}'; line read idle
  claude_screen w1 "" "⏵⏵ auto mode on"
  turn '{turn: {n: 2, how: "done", ended: 1, waits: [{type: "shell"}]}}'; line wait idle
  turn '{turn: {n: 2, how: "failed", ended: 1, waits: [{type: "shell"}]}}'; line read idle
  turn '{turn: {n: 2, how: "done", ended: 1, waits: [{type: "shell"}]}, handover: {state: "ready", turn: 2}}'; line read idle "handed over: ready"
  # Killed before that turn was over.
  turn '{turn: {n: 2, ended: null}, handover: {state: "ready", turn: 2}}'; line read idle
  # Its next turn, or a commit, is after what it handed over.
  turn '{turn: {n: 3, how: "done", ended: 1, waits: [{type: "shell"}]}, handover: {state: "ready", turn: 2}}'; line wait idle
  turn '{turn: {n: 2, how: "done", ended: 1, waits: []}, handover: {state: "ready", turn: 2, commit: "1234567"}}'; line read idle
}

one_that_the_user_wrote_to_is_listed_though_its_lead_is_gone() {
  lead idle; turn '{user_wrote: 90, ordered: 50, turn: {n: 2, how: "done", ended: 1, waits: [{type: "cron"}]}}'
  passes "$quiet"; has "read  feat-x"; has "the user wrote to it at"
  git -C "$path" checkout -q -b feat/part-two; passes "$quiet"; lacks gone; equals "$(wc -l <<<"$out" | xargs)" 1; git -C "$path" checkout -q feat/x
  : >"$FAKE/agents"; : >"$FAKE/workspaces"; passes "$quiet"; has "read  feat/x"; has "gone"; has "the user wrote to it at"
  # Their word that one of its branches can be merged isn't about the others.
  git -C "$path" checkout -q feat/part-two; "$topic" feat/x merge "merge it" >/dev/null; git config --unset branch.feat/x.coordMergeWords; passes "$quiet"; has "read  feat/part-two"; lacks "feat/x "
  turn '{user_wrote: 90, ordered: 95}'; passes "$quiet"; equals "$out" ""
}

text_about_shells_on_the_screen_is_no_background_job() {
  lead idle; claude_screen w1 '  screen w1 "2 shells still running"' "⏵⏵ auto mode on"
  line read idle
}

only_this_repos_leads_are_listed() {
  workspace w1 "$repo" own
  workspace w2 "$T/elsewhere" theirs idle "$T/code/other/.git"
  agent w1 own blocked; agent w2 theirs blocked
  passes "$quiet"; equals "$out" ""
}

coordinators_and_the_general_session_are_not_listed() {
  not_topics blocked
  passes "$quiet"; equals "$out" ""
}

a_lead_named_like_general_is_listed() {
  workspace w1 "$T/worktrees/docs-foo-general" docs-foo-general; agent w1 docs-foo-general blocked
  passes "$quiet"; has docs-foo-general
}

a_leads_workers_are_not_listed() {
  lead blocked; agent w1 feat-x-tests "done"
  line read blocked
}

without_its_lead_the_workers_are_listed() {
  worktree feat/x; workspace w1 "$path" feat-x; agent w1 feat-x-tests idle; agent w1 feat-x-docs working
  passes "$quiet"; has feat-x-tests; has feat-x-docs
}

held_and_to_review_topics_say_so() {
  lead idle; git config branch.feat/x.coordHold true; git config branch.feat/x.coordReview you
  line read "idle on hold: the user talks with its lead the user reviews it, but nobody wrote down where they asked for that"
  "$topic" feat/x hold "until Friday" >/dev/null; "$topic" feat/x review "I want to read it" >/dev/null
  passes "$quiet"; has 'on hold: until Friday the user reviews it, as they said: "I want to read it"'
}

the_users_word_to_merge_outlives_the_chat() {
  lead idle; "$topic" feat/x merge "merge it once CI is green" >/dev/null
  passes "$quiet"; has 'the user says it can be merged: "merge it once CI is green"'
}

a_held_topic_without_a_lead_is_still_listed() {
  worktree feat/x; git config branch.feat/x.coordHold true
  git config branch.feat/long-gone.coordReview you
  passes "$quiet"; equals "$(xargs <<<"$out")" "read feat/x gone on hold: the user talks with its lead"
}

no_leads_is_no_error() { passes "$quiet"; equals "$out" ""; }

a_wrong_flag_prints_the_usage() { exits 2 "$quiet" --nonsense; has "usage: quiet.sh"; }

check read_one_whose_turn_is_over
check read_a_done_one_with_its_pull_request
check read_a_blocked_one
check read_one_herdr_cant_tell
check wait_for_a_working_one
check wait_for_a_background_job
check what_the_hook_wrote_counts_and_not_the_screen
check one_that_the_user_wrote_to_is_listed_though_its_lead_is_gone
check text_about_shells_on_the_screen_is_no_background_job
check only_this_repos_leads_are_listed
check coordinators_and_the_general_session_are_not_listed
check a_lead_named_like_general_is_listed
check a_leads_workers_are_not_listed
check without_its_lead_the_workers_are_listed
check held_and_to_review_topics_say_so
check the_users_word_to_merge_outlives_the_chat
check a_held_topic_without_a_lead_is_still_listed
check no_leads_is_no_error
check a_wrong_flag_prints_the_usage
finish
