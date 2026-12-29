#!/usr/bin/env bash
# Topics that wait until another one is merged: topic.sh waits, and skills/coh-watch/waiting.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

watch="$root/skills/coh-watch"
topic="$watch/topic.sh" waiting="$watch/waiting.sh"
sweep="$root/skills/coh-cleanup/sweep.sh"
# waits: feat/b waits for feat/a. Both have a worktree and a commit, and an idle lead.
waits() {
  local name
  for name in a b; do
    worktree "feat/$name"; git -C "$path" commit -q --allow-empty -m "$name"; git push -q origin "feat/$name"
    workspace "w$name" "$path" "feat-$name"; agent "w$name" "feat-$name" idle
  done
  passes "$topic" feat/b waits feat/a; has "feat/b waits until feat/a is merged"
}
# pr <branch> <number> open|merged|closed [<when>] [<commit it was merged as>] [<into>]: with a time after or before the wait began.
pr() {
  local at="2099-01-01T00:00:00Z"
  [[ ${4:-after} == after ]] || at="2001-01-01T00:00:00Z"
  jq -nc --arg branch "$1" --argjson number "$2" --arg state "$3" --arg at "$at" --arg commit "${5:-}" --arg base "${6:-main}" --arg head "$(git rev-parse --verify --quiet "$1" || true)" '
    {branch: $branch, number: $number, state: $state, base: $base, baseRefName: $base, headRefOid: (if $at[:4] == "2001" then "older" else $head end), isCrossRepository: false,
      mergedAt: (if $state == "merged" then $at else null end), closedAt: (if $state == "open" then null else $at end),
      mergeCommit: (if $commit == "" then null else {oid: $commit} end)}' >>"$FAKE/pulls"
}
no_pulls() { rm -f "$FAKE/pulls"; }
# squashed: feat/a is merged as GitHub does it with a squash: main has another commit. It's in $merged.
squashed() {
  git -C "$repo" commit -q --allow-empty -m "feat: a (#1)"; git push -q origin main
  merged=$(git rev-parse main); no_pulls; pr feat/a 1 merged after "$merged"
}
# state <state>: what the report gets to know of feat/b's wait.
state() { passes "$waiting" --facts; equals "$(cut -f1,3 <<<"$out")" "feat/b"$'\t'"$1"; }
# todo <word>: what the coordinator is told to do with it, or "" for nothing.
todo() { passes "$waiting"; equals "$(awk '{ print $1 }' <<<"$out")" "$1"; }
marks() { git config --get-regexp '\.coord(waits|name)' || true; }

it_waits_as_long_as_the_other_is_open() {
  waits; state open; todo ""
  pr feat/a 1 open; state open; todo ""
  passes "$waiting" --all; equals "$(xargs <<<"$out")" "still feat/b it waits until feat/a is merged"
  passes "$topic" feat/b; equals "$out" "it waits until feat/a is merged"
}

it_ends_by_the_merge_and_the_coordinator_is_told_until_it_goes_on() {
  waits; squashed
  state merged; todo go; has "it waited for feat/a, which is merged now"
  # Told once and forgotten, or with a new session: it's said again, also where the coordinator looks after a restart.
  todo go
  passes "$watch/quiet.sh"; has "waits for feat/a: see below"; has "go    feat/b"
  passes "$watch/wait-agent.sh" feat-a; [[ $out != *"go    feat/b"* ]] || fail "in its own worktree: $out"
  # Its lead takes in main: it has gone on, whoever told it, and nothing is left of the wait.
  git -C "$T/worktrees/feat-b" merge -q --no-edit main
  state over; todo ""; equals "$(marks)" ""
}

the_wait_for_an_agent_tells_the_coordinator() {
  waits; squashed; worktree web-coord; cd "$path" || exit 1
  jq -c --arg cwd "$T/worktrees/feat-a" '.cwd = $cwd' "$FAKE/agents" >"$T/agents"; mv "$T/agents" "$FAKE/agents"
  passes "$watch/wait-agent.sh" feat-a; has "feat-a settled"; has "go    feat/b"
}

the_sweep_after_a_merge_tells_the_coordinator() {
  waits; squashed; git -C "$T/worktrees/feat-a" push -q origin feat/a
  passes "$sweep"; has "done  wa"; has "go    feat/b"
  passes "$sweep" --remove feat-a; has "removed, local branch deleted"; has "go    feat/b"
  # Its branch is gone by now, and with it its marks.
  ! git show-ref --verify --quiet refs/heads/feat/a || fail "its branch is still there"
  todo go
  # The hourly one has no reader, but keeps what it knows.
  passes "$sweep" --remove-done; lacks "feat/b"
}

one_closed_without_a_merge_is_for_the_user_to_decide() {
  waits; pr feat/a 1 closed
  state closed; todo ask; has "feat/a, whose pull request was closed without a merge"; has "topic.sh feat/b go"
  # Opened again, or with another pull request, it's as before.
  pr feat/a 2 open; state open; todo ""
}

one_that_is_dropped_is_for_the_user_to_decide() {
  waits; git worktree remove --force "$T/worktrees/feat-a"; git branch -qD feat/a
  state open   # it's still on GitHub
  git push -q origin :feat/a
  state gone; todo ask; has "feat/a, whose branch is gone without a merge"
}

one_that_is_renamed_is_still_the_same() {
  waits; git -C "$T/worktrees/feat-a" branch -m feat/a feat/better; git push -q origin :feat/a feat/better
  passes "$waiting" --facts; equals "$out" "feat/b"$'\t'"feat/better"$'\t'"open"
  # Another one gets the old name: that isn't the one.
  git branch feat/a main
  passes "$waiting" --facts; equals "$out" "feat/b"$'\t'"feat/better"$'\t'"open"
  pr feat/better 1 merged after "$(git rev-parse feat/better)"
  state merged
  # And if its branch goes before anybody looked at that.
  passes "$sweep" --remove feat-a; no_pulls; todo go; has "it waited for feat/better"
}

the_one_that_waits_can_be_renamed_too() {
  waits; git -C "$T/worktrees/feat-b" branch -m feat/b feat/c; squashed
  todo go; has "feat/c"
}

an_older_pull_request_from_that_branch_does_not_count() {
  waits; pr feat/a 1 merged before; state open
  pr feat/a 2 closed before; state open
  pr feat/a 3 open; state open
}

a_fork_with_a_branch_of_that_name_does_not_count() {
  waits; pr feat/a 1 merged; jq -c '.isCrossRepository = true' "$FAKE/pulls" >"$T/pulls"; mv "$T/pulls" "$FAKE/pulls"; state open
}

while_github_cannot_be_read_it_goes_on_waiting() {
  waits; touch "$FAKE/gh-down"; git remote set-url origin https://github.com/x/y.git
  state unknown; todo ""
  passes "$waiting" --all; has "still feat/b"
}

# In a stack: its pull request is merged into the topic below it, so main doesn't have it yet.
one_merged_into_another_topic_is_not_merged_yet() {
  waits; pr feat/a 1 merged after "$(git rev-parse feat/a)" feat/below; state open; todo ""
  pr feat/below 2 open; state open
  exits 1 "$watch/may-merge.sh" feat/b "$(git rev-parse feat/b)"; has "it waits until feat/a is merged"
  jq -c 'select(.number == 1)' "$FAKE/pulls" >"$T/a"; cp "$T/a" "$FAKE/pulls"; pr feat/below 2 closed; state closed
  # Without git's own note of which is the default branch, GitHub is asked.
  cp "$T/a" "$FAKE/pulls"; git remote set-head origin --delete; state open
  git commit -q --allow-empty -m "feat: both (#2)"; git push -q origin main; pr feat/below 2 merged after "$(git rev-parse main)"; state merged; todo go
  git -C "$T/worktrees/feat-b" merge -q --no-edit main; todo ""; equals "$(marks)" ""
}

# Each way to merge without a pull request.
without_github_git_tells_of_the_merge() {
  waits; touch "$FAKE/not-github"; state open
  git merge -q --no-edit feat/a; state merged
  # As soon as anybody but the report has looked, the branch isn't needed for it any more.
  todo go; git worktree remove --force "$T/worktrees/feat-a"; git branch -qD feat/a; git push -q origin :feat/a; todo go
  git -C "$T/worktrees/feat-b" merge -q --no-edit main; todo ""; equals "$(marks)" ""
}

a_new_branch_is_not_taken_for_a_merged_one() {
  worktree feat/a; worktree feat/b; passes "$topic" feat/b waits feat/a; state open
  # Nor one that only has what is new in main.
  commit "$repo"; git push -q origin main; git -C "$T/worktrees/feat-a" merge -q main; state open
}

its_lead_can_die_and_herdr_restart() {
  waits; rm "$FAKE/agents" "$FAKE/workspaces"; state open
  passes "$watch/quiet.sh"; has "still feat/b"
  squashed; passes "$watch/quiet.sh"; has "go    feat/b"
}

it_can_be_ended_or_changed_by_hand() {
  waits; worktree feat/c; commit "$path"
  passes "$topic" feat/b waits feat/c; passes "$waiting" --all; has "until feat/c is merged"; lacks feat/a
  passes "$topic" feat/b go; has "It was: feat/c"; todo ""; passes "$waiting" --all; equals "$out" ""
  passes "$topic" feat/b go
}

only_one_waits_for_another() {
  waits; worktree feat/c
  exits 1 "$topic" feat/a waits feat/b; has "feat/b itself waits for feat/a"
  exits 1 "$topic" feat/c waits feat/b; has "feat/b itself waits for feat/a"
  exits 1 "$topic" feat/a waits feat/c; has "feat/b waits for feat/a"
  exits 2 "$topic" feat/a waits feat/a; exits 2 "$topic" feat/a waits
  passes "$topic" feat/c waits feat/a
}

only_for_an_open_topic_of_this_project() {
  waits
  exits 1 "$topic" feat/b waits feat/none; has "there is no branch feat/none"
  exits 1 "$topic" feat/none waits feat/a; has "there is no branch feat/none"
  squashed; worktree feat/c; exits 1 "$topic" feat/c waits feat/a; has "feat/a is merged already"
  equals "$(git config --get branch.feat/c.coordWaits)" ""
}

nothing_is_merged_before_what_it_waits_for() {
  waits; pr feat/b 2 open
  exits 1 "$watch/may-merge.sh" feat/b "$(git rev-parse feat/b)"; has "no   it waits until feat/a is merged"
  jq -c 'select(.number == 2)' "$FAKE/pulls" >"$T/b"; squashed; cat "$T/b" >>"$FAKE/pulls"
  run "$watch/may-merge.sh" feat/b "$(git rev-parse feat/b)"; lacks "it waits until"
}

without_any_wait_nothing_is_asked() {
  worktree feat/a; passes "$waiting" --all; equals "$out" ""; passes "$waiting" --facts; equals "$out" ""
  equals "$(cat "$FAKE/calls")" ""
}

wrong_calls_print_the_usage() { exits 2 "$waiting" --nonsense; has "waiting.sh --all"; worktree feat/b; exits 2 "$topic" feat/b go now; }

check it_waits_as_long_as_the_other_is_open
check it_ends_by_the_merge_and_the_coordinator_is_told_until_it_goes_on
check the_wait_for_an_agent_tells_the_coordinator
check the_sweep_after_a_merge_tells_the_coordinator
check one_closed_without_a_merge_is_for_the_user_to_decide
check one_that_is_dropped_is_for_the_user_to_decide
check one_that_is_renamed_is_still_the_same
check the_one_that_waits_can_be_renamed_too
check an_older_pull_request_from_that_branch_does_not_count
check a_fork_with_a_branch_of_that_name_does_not_count
check while_github_cannot_be_read_it_goes_on_waiting
check one_merged_into_another_topic_is_not_merged_yet
check without_github_git_tells_of_the_merge
check a_new_branch_is_not_taken_for_a_merged_one
check its_lead_can_die_and_herdr_restart
check it_can_be_ended_or_changed_by_hand
check only_one_waits_for_another
check only_for_an_open_topic_of_this_project
check nothing_is_merged_before_what_it_waits_for
check without_any_wait_nothing_is_asked
check wrong_calls_print_the_usage
finish
