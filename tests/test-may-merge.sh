#!/usr/bin/env bash
# skills/coh-watch/may-merge.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

may_merge="$root/skills/coh-watch/may-merge.sh"
topic="$(dirname "$may_merge")/topic.sh"
settings="$root/skills/coh-settings/settings.sh"
# run_of <workflow> <status> <conclusion> <id>: a CI run.
run_of() {
  jq -nc --arg w "$1" --arg s "$2" --arg c "$3" --argjson id "$4" \
    '{workflowName: $w, event: "pull_request", status: $s, conclusion: $c, databaseId: $id}' >>"$T/runs"
  jq -s . "$T/runs" >"$FAKE/runs"
}
# ready: a topic with nothing in the way. Its commit is in $head.
ready() {
  "$settings" set Merge me >/dev/null
  worktree feat/x; commit "$path"; head=$(git rev-parse feat/x)
  pull open feat/x 7 "$head"; run_of checks completed success 1; checked
}
# checked: agents have reviewed that commit, and it passed the final check, as review.sh keeps both.
checked() { git config branch.feat/x.coordReviewed "$head"; git config branch.feat/x.coordChecked "$head"; }
# refused <reason>
refused() { exits 1 "$may_merge" feat/x "$head"; has "no   $1"; lacks "yes "; }

yes_when_nothing_is_in_the_way() {
  ready
  passes "$may_merge" feat/x "${head:0:8}"
  equals "$(sed 1d <<<"$out")" "yes  pull request #7, with --match-head-commit $head"
}

no_without_a_passed_final_check_of_that_commit() {
  ready; git config --unset branch.feat/x.coordChecked; refused "no final check has passed ${head:0:7}: "; has "review.sh check feat/x"
  git config branch.feat/x.coordSentBack "$head"; refused "no final check has passed"
  git config branch.feat/x.coordChecked "$(git rev-parse main)"; refused "no final check has passed ${head:0:7}, only $(git rev-parse --short=7 main)"
}

no_without_a_review_unless_the_user_wants_none() {
  ready; git config --unset branch.feat/x.coordReviewed; refused "no review of feat/x is known: "
  "$settings" set Review none >/dev/null; passes "$may_merge" feat/x "$head"
  "$settings" set Review skim >/dev/null
  # Of an earlier commit is fine: the final check looks at what came after it. But it has to be in the branch.
  git config branch.feat/x.coordReviewed "$head"; local reviewed=$head
  commit "$path"; head=$(git rev-parse feat/x); git config branch.feat/x.coordChecked "$head"; rm "$FAKE/pulls"; pull open feat/x 7 "$head"
  passes "$may_merge" feat/x "$head"
  git -C "$path" reset -q --hard main; commit "$path" "written anew"; head=$(git rev-parse feat/x); git config branch.feat/x.coordChecked "$head"
  rm "$FAKE/pulls"; pull open feat/x 7 "$head"
  refused "no review of feat/x is known, only one of ${reviewed:0:7}"
}

# bin/guard.sh lets only a commit through that has this mark.
a_yes_leaves_a_mark_and_a_no_takes_it_off() {
  ready; local mark="$HOME/.config/heel/state/may-merge/$head"
  passes "$may_merge" feat/x "$head"; [[ -e $mark ]] || fail "no mark"
  git config branch.feat/x.coordHold true; refused "on hold"; [[ ! -e $mark ]] || fail "the mark is still there"
}

one_from_a_fork_is_the_users_to_merge() {
  ready; jq -c '.isCrossRepository = true' "$FAKE/pulls" >"$T/pulls"; mv "$T/pulls" "$FAKE/pulls"
  refused "pull request #7 is from a fork"; has "the user reviews and merges it, on GitHub"
}

it_begins_with_the_settings_in_force() { ready; passes "$may_merge" feat/x "$head"; equals "$(head -1 <<<"$out")" "$("$settings" line)"; }

no_while_the_user_reviews_it_with_their_words() {
  ready; "$topic" feat/x review "I want to read it first" >/dev/null; refused 'the user reviews it, as they said: "I want to read it first"'
  "$topic" feat/x merge "go" >/dev/null; passes "$may_merge" feat/x "$head"; has "yes  pull request #7"
}

# As a coordinator from before topic.sh sets it, or one that sets it by hand.
no_for_a_review_without_words_and_how_to_take_it_off() {
  ready; git config branch.feat/x.coordReview you; refused "it's marked for the user's review, but not with the words"; has "topic.sh feat/x unreview"
  "$settings" set Merge you >/dev/null; refused "the user reviews it: wait for their word"
}

no_while_on_hold() {
  ready; git config branch.feat/x.coordHold true; refused "on hold: the user is talking with its lead"
  "$topic" feat/x hold "until Friday" >/dev/null; refused "on hold: until Friday"
}

where_the_user_merges_it_needs_their_word() {
  ready; "$settings" set Merge you >/dev/null
  refused "the project's Merge setting is you, and nobody wrote down"
  "$topic" feat/x merge "yes, merge it" >/dev/null
  passes "$may_merge" feat/x "$head"; has 'if   they said to merge this one, not only that they like it: "yes, merge it"'; has "yes  pull request #7"
}

their_word_is_older_than_what_came_after_it() {
  ready; local then=$head who
  "$topic" feat/x review "I'll read it" >/dev/null; "$topic" feat/x merge "merge it" >/dev/null
  commit "$path"; head=$(git rev-parse feat/x); rm "$FAKE/pulls"; pull open feat/x 7 "$head"; checked
  for who in me you; do
    "$settings" set Merge "$who" >/dev/null
    passes "$may_merge" feat/x "$head"; has "they said \"merge it\" at ${then:0:7}, and now it's at ${head:0:7}"
  done
}

# elsewhere: the topic's branch is only on GitHub, as dependabot's or a colleague's. With $1, a fetch knows it too.
elsewhere() {
  git push -q origin feat/x; git worktree remove "$path"; git branch -q -D feat/x
  [[ -n ${1:-} ]] || git update-ref -d refs/remotes/origin/feat/x
}
a_branch_that_is_only_on_github_can_be_merged() {
  ready; elsewhere fetched; "$settings" set Merge you >/dev/null
  for _ in fetched not; do
    checked
    refused "the project's Merge setting is you"
    passes "$topic" feat/x merge "merge it"
    passes "$may_merge" feat/x "$head"; has 'not only that they like it: "merge it"'; has "if   it's no topic of yours"; has "yes  pull request #7"
    git config --remove-section branch.feat/x; git update-ref -d refs/remotes/origin/feat/x
  done
}

# git moves what the user said along with the new name, and the pull request keeps the old one.
a_topic_renamed_here_is_pointed_out() {
  ready; "$topic" feat/x review "I want to read it" >/dev/null; git push -q origin feat/x; git branch -m feat/x feat/y
  refused "no final check has passed"; lacks "no review of"
  git config branch.feat/x.coordChecked "$head"   # as review.sh check feat/x does, of what is on GitHub
  passes "$may_merge" feat/x "$head"; has "if   it's no topic of yours that has another name here"; has "feat/y"
  passes "$topic" feat/y; has "I want to read it"
}
a_topic_with_its_own_name_has_no_such_if() { ready; passes "$may_merge" feat/x "$head"; lacks "another name"; }

it_prints_the_rules_as_one_can_be_an_exception() {
  ready; "$settings" --shared add 'Ask me before payments are merged' >/dev/null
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

# A new branch begins at a commit that another one has too, and its next push ends the run on that.
the_run_of_another_branch_on_the_same_commit_does_not_count() {
  ready; run_of docs completed cancelled 9
  jq -c 'last.headBranch = "feat/y"' "$FAKE/runs" >"$T/other"; mv "$T/other" "$FAKE/runs"; passes "$may_merge" feat/x "$head"
  jq -c 'last.headBranch = "feat/x"' "$FAKE/runs" >"$T/other"; mv "$T/other" "$FAKE/runs"; refused "CI isn't green: docs is cancelled"
}

# The checks ran at the push. For the pull request they're skipped, and only perf runs.
those_of_the_push_count_beside_the_pull_requests() {
  ready; run_of checks completed skipped 5; run_of perf completed success 6; passes "$may_merge" feat/x "$head"
  run_of checks completed failure 7; jq -c 'last.event = "push"' "$FAKE/runs" >"$T/other"; mv "$T/other" "$FAKE/runs"
  refused "CI isn't green: checks is failure"
}

# With [skip ci] in a commit of the push, or when GitHub loses it, only the pull request's runs are there, all skipped.
no_when_nothing_ran_at_the_push() {
  ready; rm "$T/runs"; run_of checks completed skipped 5; run_of perf completed success 6
  # others <event> <branch>...: with runs of checks for another commit.
  others() {
    local all; all=$(jq -c --arg head "$head" 'map(.headSha //= $head)' "$T/all")
    while [[ $# -gt 0 ]]; do
      all=$(jq -c --arg event "$1" --arg branch "$2" '. + [{workflowName: "checks", event: $event, status: "completed", conclusion: "success", databaseId: 4, headSha: "other", headBranch: $branch}]' <<<"$all"); shift 2
    done
    echo "$all" >"$FAKE/runs"
  }
  cp "$FAKE/runs" "$T/all"
  # One that is for main, tags or releases has nothing to do here, also if it runs for pull requests, and skips them.
  others push main pull_request main push v1.0 push release/1 pull_request feat/y; passes "$may_merge" feat/x "$head"
  others pull_request feat/y push feat/y
  # Skipped for the push as well, as one whose jobs are only for main: that's how it is meant.
  jq -c --arg head "$head" '. + [{workflowName: "checks", event: "push", status: "completed", conclusion: "skipped", databaseId: 8, headSha: $head, headBranch: "feat/x"}]' "$FAKE/runs" >"$T/both"
  cp "$FAKE/runs" "$T/without"; cp "$T/both" "$FAKE/runs"; passes "$may_merge" feat/x "$head"; cp "$T/without" "$FAKE/runs"
  refused "CI checked nothing in checks: all of it was skipped, and it didn't run at the push of ${head:0:7}"
}

# After a rename, the runs are those of the old name.
the_runs_of_an_earlier_name_are_found_and_named() {
  ready; rm "$T/runs"; run_of checks completed success 5
  jq -c 'last.headBranch = "feat/old"' "$FAKE/runs" >"$T/all"; cp "$T/all" "$FAKE/runs"
  passes "$may_merge" feat/x "$head"; has "if   feat/old is an earlier name of feat/x: CI ran on ${head:0:7} only there"; lacks "the repo has no CI"
  jq -c 'last.conclusion = "failure"' "$T/all" >"$FAKE/runs"; refused "CI isn't green: checks is failure, on feat/old"
}

no_when_github_cant_say() { ready; touch "$FAKE/gh-down"; refused "can't read the pull requests"; }

leaves_to_the_coordinator_what_only_it_knows() {
  ready; rm "$FAKE/runs"
  passes "$may_merge" feat/x "$head"; has "if   the repo has no CI for this change"
}

a_shared_line_never_lets_the_coordinator_merge() {
  ready; "$settings" remove Merge >/dev/null
  printf -- '- Merge: me\n' >"$HOME/.config/heel/settings.md"
  refused "the project's Merge setting is you"
}

wrong_calls_are_refused() {
  exits 2 "$may_merge"; exits 2 "$may_merge" feat/x
  exits 1 "$may_merge" feat/x 1234567; has "is no commit here"
}

check yes_when_nothing_is_in_the_way
check no_without_a_passed_final_check_of_that_commit
check no_without_a_review_unless_the_user_wants_none
check a_yes_leaves_a_mark_and_a_no_takes_it_off
check one_from_a_fork_is_the_users_to_merge
check it_begins_with_the_settings_in_force
check no_while_the_user_reviews_it_with_their_words
check no_for_a_review_without_words_and_how_to_take_it_off
check where_the_user_merges_it_needs_their_word
check their_word_is_older_than_what_came_after_it
check a_branch_that_is_only_on_github_can_be_merged
check a_topic_renamed_here_is_pointed_out
check a_topic_with_its_own_name_has_no_such_if
check it_prints_the_rules_as_one_can_be_an_exception
check no_while_on_hold
check no_when_commits_came_after_the_check
check no_without_an_open_pull_request
check no_unless_every_workflow_is_green
check the_run_of_another_branch_on_the_same_commit_does_not_count
check those_of_the_push_count_beside_the_pull_requests
check no_when_nothing_ran_at_the_push
check the_runs_of_an_earlier_name_are_found_and_named
check no_when_github_cant_say
check leaves_to_the_coordinator_what_only_it_knows
check a_shared_line_never_lets_the_coordinator_merge
check wrong_calls_are_refused
finish
