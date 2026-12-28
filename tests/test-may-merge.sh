#!/usr/bin/env bash
# skills/coh-watch/may-merge.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

may_merge="$root/skills/coh-watch/may-merge.sh"
topic="$root/skills/coh-watch/topic.sh"
# run_of <workflow> <status> <conclusion> <id>: a CI run.
run_of() {
  jq -nc --arg w "$1" --arg s "$2" --arg c "$3" --argjson id "$4" \
    '{workflowName: $w, event: "pull_request", status: $s, conclusion: $c, databaseId: $id}' >>"$T/runs"
  jq -s . "$T/runs" >"$FAKE/runs"
}
# ready: a topic with nothing in the way. Its commit is in $head.
ready() {
  "$root/skills/coh-settings/settings.sh" set Merge me >/dev/null
  worktree feat/x; commit "$path"; head=$(git rev-parse feat/x)
  pull open feat/x 7 "$head"; run_of checks completed success 1
}
# refused <reason>
refused() { exits 1 "$may_merge" feat/x "$head"; has "no   $1"; lacks "yes "; }

yes_when_nothing_is_in_the_way() {
  ready
  passes "$may_merge" feat/x "${head:0:8}"
  equals "$(sed 1d <<<"$out")" "yes  pull request #7, with --match-head-commit $head"
}

it_begins_with_the_settings_in_force() { ready; passes "$may_merge" feat/x "$head"; equals "$(head -1 <<<"$out")" "$("$root/skills/coh-settings/settings.sh" line)"; }

no_while_the_user_reviews_it_with_their_words() {
  ready; "$topic" feat/x review "I want to read it first" >/dev/null; refused 'the user reviews it, as they said: "I want to read it first"'
  "$topic" feat/x merge "go" >/dev/null; passes "$may_merge" feat/x "$head"; has "yes  pull request #7"
}

# As a coordinator from before topic.sh sets it, or one that sets it by hand.
no_for_a_review_without_words_and_how_to_take_it_off() {
  ready; git config branch.feat/x.coordReview you; refused "it's marked for the user's review, but not with the words"; has "topic.sh feat/x unreview"
  "$root/skills/coh-settings/settings.sh" set Merge you >/dev/null; refused "the user reviews it: wait for their word"
}

no_while_on_hold() {
  ready; git config branch.feat/x.coordHold true; refused "on hold: the user is talking with its lead"
  "$topic" feat/x hold "until Friday" >/dev/null; refused "on hold: until Friday"
}

where_the_user_merges_it_needs_their_word() {
  ready; "$root/skills/coh-settings/settings.sh" set Merge you >/dev/null
  refused "the project's Merge setting is you, and nobody wrote down"
  "$topic" feat/x merge "yes, merge it" >/dev/null
  passes "$may_merge" feat/x "$head"; has 'if   they said to merge this one, not only that they like it: "yes, merge it"'; has "yes  pull request #7"
}

their_word_is_older_than_what_came_after_it() {
  ready; local then=$head who
  "$topic" feat/x review "I'll read it" >/dev/null; "$topic" feat/x merge "merge it" >/dev/null
  commit "$path"; head=$(git rev-parse feat/x); rm "$FAKE/pulls"; pull open feat/x 7 "$head"
  for who in me you; do
    "$root/skills/coh-settings/settings.sh" set Merge "$who" >/dev/null
    passes "$may_merge" feat/x "$head"; has "they said \"merge it\" at ${then:0:7}, and now it's at ${head:0:7}"
  done
}

it_prints_the_rules_as_one_can_be_an_exception() {
  ready; "$root/skills/coh-settings/settings.sh" --shared add 'Ask me before payments are merged' >/dev/null
  passes "$may_merge" feat/x "$head"; has "- Ask me before payments are merged"; has "yes  pull request #7"
}

no_when_commits_came_after_the_check() {
  ready; local checked=$head
  commit "$path"; rm "$FAKE/pulls"; pull open feat/x 7 "$(git rev-parse feat/x)"
  head=$checked; refused "pull request #7 is at $(git rev-parse feat/x | cut -c1-7), not at ${checked:0:7}"
}

no_without_an_open_pull_request() { ready; rm "$FAKE/pulls"; pull merged feat/x 7 "$head"; refused "no open pull request"; }

no_unless_every_workflow_is_green() {
  ready; run_of docs in_progress "" 2; refused "CI isn't green: docs is in_progress"
  run_of docs completed failure 3; refused "CI isn't green: docs is failure"
  run_of docs completed success 4; passes "$may_merge" feat/x "$head"
}

no_when_github_cant_say() { ready; touch "$FAKE/gh-down"; refused "can't read the pull requests"; }

leaves_to_the_coordinator_what_only_it_knows() {
  ready; rm "$FAKE/runs"
  passes "$may_merge" feat/x "$head"; has "if   the repo has no CI for this change"
}

a_shared_line_never_lets_the_coordinator_merge() {
  ready; "$root/skills/coh-settings/settings.sh" remove Merge >/dev/null
  printf -- '- Merge: me\n' >"$HOME/.claude/co-herdr/settings.md"
  refused "the project's Merge setting is you"
}

wrong_calls_are_refused() {
  exits 2 "$may_merge"; exits 2 "$may_merge" feat/x
  exits 1 "$may_merge" feat/x 1234567; has "is no commit here"
}

check yes_when_nothing_is_in_the_way
check it_begins_with_the_settings_in_force
check no_while_the_user_reviews_it_with_their_words
check no_for_a_review_without_words_and_how_to_take_it_off
check where_the_user_merges_it_needs_their_word
check their_word_is_older_than_what_came_after_it
check it_prints_the_rules_as_one_can_be_an_exception
check no_while_on_hold
check no_when_commits_came_after_the_check
check no_without_an_open_pull_request
check no_unless_every_workflow_is_green
check no_when_github_cant_say
check leaves_to_the_coordinator_what_only_it_knows
check a_shared_line_never_lets_the_coordinator_merge
check wrong_calls_are_refused
finish
