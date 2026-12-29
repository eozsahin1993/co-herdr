#!/usr/bin/env bash
# skills/heel-watch/topic.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

topic="$root/skills/heel-watch/topic.sh"
merge_is() { "$root/skills/heel-settings/settings.sh" set Merge "$1" >/dev/null; }
# kept <name> <value, or nothing>: what git's config has for feat/x.
kept() { equals "$(git config --get "branch.feat/x.$1")" "$2"; }

a_review_keeps_the_users_words() {
  merge_is me; worktree feat/x
  passes "$topic" feat/x review "I'll read that one myself"
  kept coordReview you; kept coordReviewWords "I'll read that one myself"
  passes "$topic" feat/x; equals "$out" "the user reviews it: I'll read that one myself"
}

# What this script is for: a coordinator that merges handed a topic to a user who never asked for it.
where_the_coordinator_merges_a_review_needs_the_users_words() {
  merge_is me; worktree feat/x
  local words
  for words in "" " " "..." "<their words>"; do
    exits 1 "$topic" feat/x review "$words"; has "Merge is me in this project"; kept coordReview ""
  done
  exits 1 "$topic" feat/x review; has "topic.sh feat/x review '<their words>'"
}

where_the_user_merges_it_needs_none() {
  worktree feat/x
  passes "$topic" feat/x review; kept coordReview you; kept coordReviewWords ""
  passes "$topic" feat/x; has "nobody wrote down"
}

their_word_to_merge_ends_the_review() {
  merge_is me; worktree feat/x; "$topic" feat/x review "let me look first" >/dev/null
  exits 1 "$topic" feat/x merge; has "give the words"; kept coordReview you
  passes "$topic" feat/x merge "fine, merge it"
  kept coordReview ""; kept coordReviewWords ""; kept coordMergeWords "fine, merge it"; kept coordMergeAt "$(git rev-parse feat/x)"
  passes "$topic" feat/x; equals "$out" "the user says it can be merged: fine, merge it"
}

# A commit that its lead hasn't pushed yet can't be what they meant.
their_word_is_about_what_was_pushed() {
  worktree feat/x; commit "$path"; git push -q origin feat/x; local pushed; pushed=$(git rev-parse feat/x); commit "$path"
  "$topic" feat/x merge "merge it" >/dev/null; kept coordMergeAt "$pushed"
}

a_thumbs_up_is_an_answer_and_so_is_any_alphabet() {
  local locale words
  worktree feat/x
  for locale in C en_US.UTF-8; do
    for words in 👍 'да, сливай' 好 ok; do
      LC_ALL=$locale passes "$topic" feat/x merge "$words"; kept coordMergeWords "$words"
      LC_ALL=$locale passes "$topic" feat/x; equals "$out" "the user says it can be merged: $words"
    done
    LC_ALL=$locale exits 1 "$topic" feat/x merge '...'
  done
}

a_new_review_takes_back_the_word_to_merge() {
  worktree feat/x; "$topic" feat/x merge "merge it" >/dev/null
  passes "$topic" feat/x review "wait, let me read it again"; kept coordMergeWords ""; kept coordMergeAt ""; kept coordReview you
}

only_a_review_nobody_asked_for_can_be_taken_off() {
  merge_is me; worktree feat/x; git config branch.feat/x.coordReview you
  passes "$topic" feat/x unreview; kept coordReview ""
  "$topic" feat/x review "I want to read it" >/dev/null
  exits 1 "$topic" feat/x unreview; has "I want to read it"; kept coordReview you
}

a_hold_goes_on_and_off() {
  worktree feat/x
  passes "$topic" feat/x hold; kept coordHold true; passes "$topic" feat/x; equals "$out" "on hold: the user talks with its lead"
  passes "$topic" feat/x hold "until the demo on Friday"; passes "$topic" feat/x; equals "$out" "on hold: until the demo on Friday"
  # A lead that holds it for a talk, and doesn't know of the other one.
  passes "$topic" feat/x hold; kept coordHoldWhy "until the demo on Friday"; has "is on hold: until the demo on Friday"
  passes "$topic" feat/x release; has "It was: until the demo on Friday"; kept coordHold ""; kept coordHoldWhy ""; passes "$topic" feat/x release
  passes "$topic" feat/x; has "nothing: the project's Merge setting decides"
}

# git config takes any name without a word, and then nothing is held.
a_branch_that_isnt_there_is_refused() {
  exits 1 "$topic" feat/typo hold; has "no branch feat/typo"
  equals "$(git config --get-regexp 'coord')" ""
}

# shellcheck disable=SC2016  # as written
words_stay_on_one_line() { worktree feat/x; "$topic" feat/x merge $'yes\nmerge "it" $HOME' >/dev/null; kept coordMergeWords 'yes merge "it" $HOME'; }

long_words_are_cut_between_characters() {
  worktree feat/x; local words
  words=$(printf 'é%.0s' $(seq 400)); "$topic" feat/x merge "$words" >/dev/null
  git config --get branch.feat/x.coordMergeWords | iconv -f UTF-8 -t UTF-8 >/dev/null || fail "cut within a character"
}

it_goes_with_the_branch() {
  git branch feat/x; "$topic" feat/x hold "for now" >/dev/null; "$topic" feat/x review "mine" >/dev/null
  git branch -q -D feat/x; equals "$(git config --get-regexp 'coord')" ""
}

it_works_from_the_topics_own_worktree() { worktree feat/x; cd "$path" || exit 1; passes "$topic" feat/x hold; kept coordHold true; }

wrong_calls_print_the_usage() {
  worktree feat/x
  exits 2 "$topic"; exits 2 "$topic" --help; exits 2 "$topic" feat/x approve; exits 2 "$topic" feat/x release now; has "topic.sh <branch> hold"
}

check a_review_keeps_the_users_words
check where_the_coordinator_merges_a_review_needs_the_users_words
check where_the_user_merges_it_needs_none
check their_word_to_merge_ends_the_review
check their_word_is_about_what_was_pushed
check a_thumbs_up_is_an_answer_and_so_is_any_alphabet
check a_new_review_takes_back_the_word_to_merge
check only_a_review_nobody_asked_for_can_be_taken_off
check a_hold_goes_on_and_off
check a_branch_that_isnt_there_is_refused
check words_stay_on_one_line
check long_words_are_cut_between_characters
check it_goes_with_the_branch
check it_works_from_the_topics_own_worktree
check wrong_calls_print_the_usage
finish
