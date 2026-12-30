#!/usr/bin/env bash
# Topics that wait until another one is merged: topic.sh waits, and skills/heel-watch/waiting.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

watch="$root/skills/heel-watch"
topic="$watch/topic.sh" waiting="$watch/waiting.sh"
sweep="$root/skills/heel-cleanup/sweep.sh"
# two: feat/a and feat/b, ten minutes old, each with a worktree, a commit and an idle lead.
two() {
  local name GIT_COMMITTER_DATE
  export GIT_COMMITTER_DATE; GIT_COMMITTER_DATE="@$(($(date +%s) - 600)) +0000"
  for name in a b; do
    worktree "feat/$name"; git -C "$path" commit -q --allow-empty -m "$name"; git push -q origin "feat/$name"
    workspace "w$name" "$path" "feat-$name"; agent "w$name" "feat-$name" idle
  done
}
# waits: feat/b waits for feat/a.
waits() { two; passes "$topic" feat/b waits feat/a; has "feat/b waits until feat/a is merged"; }
# ended <number> <merged or closed> <commit> <seconds ago>: a pull request of feat/a, at that commit.
ended() {
  jq -nc --argjson number "$1" --arg state "$2" --arg head "$3" --argjson ago "$4" --arg main "$(git rev-parse main)" '(now - $ago | todate) as $at
    | {branch: "feat/a", $number, $state, base: "main", baseRefName: "main", headRefOid: $head, isCrossRepository: false, closedAt: $at}
    + if $state == "merged" then {mergedAt: $at, mergeCommit: {oid: $main}} else {mergedAt: null, mergeCommit: null} end' >>"$FAKE/pulls"
}
# updated: the commit that feat/a's pull request has on GitHub, with one more than here, in $more.
updated() {
  git clone -q "$T/origin.git" "$T/github"; git -C "$T/github" checkout -q feat/a; git -C "$T/github" commit -q --allow-empty -m "Merge branch main into feat/a"
  more=$(git -C "$T/github" rev-parse HEAD); git -C "$T/github" push -q origin HEAD:refs/pull/1/head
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

nothing_waits_for_one_that_ended_before() {
  two; ended 1 closed "$(git rev-parse feat/a)" 300
  exits 1 "$topic" feat/b waits feat/a; has "closed without a merge"; equals "$(marks)" ""
  no_pulls; updated; ended 1 closed "$more" 300; exits 1 "$topic" feat/b waits feat/a; has "closed without a merge"
  no_pulls; ended 1 merged "$more" 300; exits 1 "$topic" feat/b waits feat/a; has "feat/a is merged already"; equals "$(marks)" ""
  # Where that commit can't be fetched, the times tell.
  no_pulls; ended 1 merged 1111111111111111111111111111111111111111 300; exits 1 "$topic" feat/b waits feat/a; has "feat/a is merged already"
  # Open again, or with more in the works, it isn't at its end.
  no_pulls; ended 1 closed "$more" 300; pr feat/a 2 open; passes "$topic" feat/b waits feat/a; state open
  passes "$topic" feat/b go; no_pulls; ended 1 closed "$more" 300; commit "$T/worktrees/feat-a"; passes "$topic" feat/b waits feat/a; state open
}

# The branch was made again from the same place, after an earlier one of that name had its pull request closed.
one_that_ended_before_the_branch_was_made_does_not_count() {
  two; updated; ended 1 closed "$more" 900; ended 2 merged "$more" 900; passes "$topic" feat/b waits feat/a; state open; todo ""
}

what_ended_while_github_could_not_be_read_is_found_later() {
  two; updated; commit "$repo"; ended 1 merged "$more" 300; touch "$FAKE/gh-down"; local url; url=$(git remote get-url origin)
  git remote set-url origin https://127.0.0.1:1/x/y.git; passes "$topic" feat/b waits feat/a; state unknown
  git remote set-url origin "$url"; rm "$FAKE/gh-down"; state merged; todo go
}

nothing_waits_for_the_default_branch() {
  two; exits 1 "$topic" feat/b waits main; has "main is the default branch"; equals "$(marks)" ""
}

# git has no note of the default branch, as after a git remote add. Another topic is checked out, and has feat/a in it.
what_is_checked_out_is_not_taken_for_the_default_branch() {
  waits; touch "$FAKE/not-github"; git checkout -q -b feat/z; git merge -q --no-edit feat/a; git remote set-head origin --delete
  state open; todo ""; passes "$waiting" --of main; equals "$out" default; passes "$waiting" --of feat/z; equals "$out" open
  git update-ref -d refs/remotes/origin/main; state open; todo ""
  # GitHub knows what it's called.
  rm "$FAKE/not-github"; echo trunk >"$FAKE/default-branch"; passes "$waiting" --of trunk; equals "$out" default
  # If that says nothing either, one merged into another topic isn't taken for merged, and nothing of it is written down.
  pr feat/a 1 merged after "$(git rev-parse feat/a)" feat/z; pr feat/z 2 open; state open
  : >"$FAKE/default-branch"; state unknown; todo ""; lacks_marks coordwaitsdone
  echo trunk >"$FAKE/default-branch"; state open; todo ""
}
lacks_marks() { [[ $(marks) != *"$1"* ]] || fail "it has $1: $(marks)"; }

two_at_once_do_not_wait_for_each_other() {
  local i
  two
  for i in {1..3}; do
    "$topic" feat/b waits feat/a >"$T/1" 2>&1 & "$topic" feat/a waits feat/b >"$T/2" 2>&1 & wait
    equals "$(git config --get-regexp '\.coordwaits$' | wc -l | tr -d ' ')" 1
    equals "$(cat "$T/1" "$T/2" | grep -c "only one can wait for another")" 1
    passes "$topic" feat/a go; passes "$topic" feat/b go
  done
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

# The other one's name is what finds it after it was renamed, for each that waits for it.
one_that_goes_on_leaves_the_others_waiting() {
  waits; worktree feat/c; commit "$path"; passes "$topic" feat/c waits feat/a; squashed; git -C "$T/worktrees/feat-b" merge -q --no-edit main
  todo go; has "feat/c"; equals "$(git config --get-regexp '\.coordwaits$')" "branch.feat/c.coordwaits feat/a"; equals "$(git config branch.feat/a.coordName)" feat/a
}

# GitHub takes a moment, and in that the coordinator can have changed it.
what_was_changed_while_it_looks_stays() {
  waits; worktree feat/c; commit "$path"; squashed; mkdir "$T/bin"
  printf '#!/usr/bin/env bash\n[[ -e "%s" ]] || { : >"%s"; "%s" feat/b go; "%s" feat/b waits feat/c; } >/dev/null\nexec "%s" "$@"\n' \
    "$T/changed" "$T/changed" "$topic" "$topic" "$root/tests/fakes/gh" >"$T/bin/gh"
  chmod +x "$T/bin/gh"; PATH="$T/bin:$PATH" passes "$waiting"; [[ -e $T/changed ]] || fail "GitHub wasn't asked"
  equals "$(git config branch.feat/b.coordWaits)" feat/c; lacks_marks coordwaitsdone; state open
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
  # Also under another name than it had then.
  git -C "$T/worktrees/feat-a" branch -m feat/better; worktree feat/d
  exits 1 "$topic" feat/better waits feat/d; has "waits for feat/better"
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
check nothing_waits_for_one_that_ended_before
check one_that_ended_before_the_branch_was_made_does_not_count
check what_ended_while_github_could_not_be_read_is_found_later
check nothing_waits_for_the_default_branch
check what_is_checked_out_is_not_taken_for_the_default_branch
check two_at_once_do_not_wait_for_each_other
check a_fork_with_a_branch_of_that_name_does_not_count
check while_github_cannot_be_read_it_goes_on_waiting
check one_merged_into_another_topic_is_not_merged_yet
check without_github_git_tells_of_the_merge
check a_new_branch_is_not_taken_for_a_merged_one
check its_lead_can_die_and_herdr_restart
check one_that_goes_on_leaves_the_others_waiting
check what_was_changed_while_it_looks_stays
check it_can_be_ended_or_changed_by_hand
check only_one_waits_for_another
check only_for_an_open_topic_of_this_project
check nothing_is_merged_before_what_it_waits_for
check without_any_wait_nothing_is_asked
check wrong_calls_print_the_usage
finish
