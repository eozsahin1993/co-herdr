#!/usr/bin/env bash
# skills/coh-cleanup/sweep.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

sweep="$root/skills/coh-cleanup/sweep.sh"
# topic [<status>]: a worktree on feat/x, open in workspace w1.
topic() { worktree feat/x; workspace w1 "$path" feat-x "${1:-idle}"; }
# merged_by_hand: feat/x has a commit, and main has it too.
merged_by_hand() { commit "$path"; git merge -q feat/x; git push -q origin main feat/x; }
# verdict <verdict> <branch> <reason>: what the list says of w1.
verdict() {
  passes "$sweep"
  local v ws label branch reason
  read -r v ws label branch reason <<<"$out"
  equals "$v $ws $label $branch: $reason" "$1 w1 feat-x $2: $3"
}

keep_a_working_topic() { topic working; merged_by_hand; verdict keep feat/x "its lead or a worker is working"; }

keep_a_blocked_topic() { topic blocked; merged_by_hand; verdict keep feat/x "its lead or a worker is blocked: it waits on an answer"; }

keep_a_branch_on_hold() {
  topic; merged_by_hand; git config branch.feat/x.coordHold true
  verdict keep feat/x "on hold"
}

keep_a_background_job() {
  topic; merged_by_hand; claude_screen w1 "⏺ Tests run in the background." "⏵⏵ auto mode on · 1 shell · ↓ to manage"
  verdict keep feat/x "its lead or a worker has a background job running"
}

keep_uncommitted_files() { topic; merged_by_hand; touch "$path/new"; verdict keep feat/x "uncommitted files"; }

keep_an_open_pull_request() { topic; commit "$path"; pull open feat/x 7; verdict keep feat/x "pull request #7 is open"; }

keep_a_branch_with_nothing_committed() { topic; verdict keep feat/x "nothing committed yet"; }

keep_a_detached_head() {
  topic; git -C "$path" checkout -q --detach
  verdict keep "(detached)" "detached HEAD: look at it yourself"
}

# The other reasons to keep it come before the detached HEAD's own.
a_detached_worktree_shows_every_reason_in_its_column() {
  topic working; git -C "$path" checkout -q --detach
  verdict keep "(detached)" "its lead or a worker is working"
  rm "$FAKE/workspaces"; workspace w1 "$path" feat-x idle
  claude_screen w1 "" "⏵⏵ auto mode on · 2 shells"
  verdict keep "(detached)" "its lead or a worker has a background job running"
  rm "$FAKE/screen-w1"; touch "$path/new"
  verdict keep "(detached)" "uncommitted files"
  passes "$sweep" --remove w1
  has "w1 feat-x: keep (uncommitted files), left alone"
  not_called "gh pr list"
}

done_when_all_in_the_default_branch() { topic; merged_by_hand; verdict "done" feat/x "all in main"; }

# A squash merge: the branch's commits aren't in main.
done_when_its_pull_request_is_merged() {
  topic; commit "$path"; pull merged feat/x 7 "$(git rev-parse feat/x)"
  verdict "done" feat/x "pull request #7 is merged"
}

ask_when_commits_came_after_the_merge() {
  topic; commit "$path"; pull merged feat/x 7 "$(git rev-parse feat/x)"; commit "$path"
  verdict ask feat/x "commits in no merged pull request"
}

ask_when_commits_are_in_no_pull_request() { topic; commit "$path"; verdict ask feat/x "commits in no merged pull request"; }

only_this_repos_other_worktrees_are_listed() {
  worktree own/tree; workspace w1 "$path" own-tree
  workspace w2 "$T/elsewhere" theirs idle "$T/code/other/.git"
  cd "$path" || exit 1
  passes "$sweep"
  equals "$out" ""
}

coordinators_and_the_general_session_are_not_listed() {
  not_topics idle
  passes "$sweep"
  equals "$out" ""
  passes "$sweep" --remove ws-general
  has "ws-general: not a topic's worktree of this repo, left alone"
}

a_topic_named_like_general_is_listed() {
  worktree docs/foo-general; workspace w1 "$path" docs-foo-general
  passes "$sweep"
  has "docs-foo-general"
}

remove_takes_a_done_worktree_and_its_branches() {
  topic; merged_by_hand
  passes "$sweep" --remove w1
  has "w1 feat-x: removed, local branch deleted, remote branch deleted"
  [[ ! -e $path ]] || fail "$path is still there"
  ! git show-ref --verify --quiet refs/heads/feat/x || fail "the local branch is still there"
  ! git -C "$T/origin.git" show-ref --verify --quiet refs/heads/feat/x || fail "the branch is still on GitHub"
}

remove_leaves_keep_and_ask_alone() {
  topic working
  worktree feat/y; workspace w2 "$path" feat-y; commit "$path"
  passes "$sweep" --remove w1 w2 w9
  has "w1 feat-x: keep (its lead or a worker is working), left alone"
  has "w2 feat-y: ask (commits in no merged pull request), left alone"
  has "w9: not a topic's worktree of this repo, left alone"
  not_called "worktree remove"
}

remove_goes_on_after_one_it_leaves_alone() {
  topic; merged_by_hand
  passes "$sweep" --remove w9 w1
  has "w1 feat-x: removed"
}

# A topic that shows a test, a diff or an old turn's line about shells isn't busy.
text_about_shells_on_the_screen_is_no_background_job() {
  topic; merged_by_hand
  claude_screen w1 $'  ⎿  +  screen w1 "1 shell still running"\n· 2 shells · ↓ to manage\n✻ Worked for 26s · done 12:24 PM · 1 shell still running' \
    "⏵⏵ auto mode on (shift+tab to cycle) · PR #7"
  verdict "done" feat/x "all in main"
}

keep_one_with_the_job_below_an_empty_line() {
  topic; merged_by_hand
  claude_screen w1 "⏺ Reviewing." $'\n  ⏵⏵ auto mode on · 4 background tasks · /tasks to see subagents'
  verdict keep feat/x "its lead or a worker has a background job running"
  passes "$sweep" --remove-done; not_called "worktree remove"
}

keep_one_whose_pane_cant_be_read() {
  topic; merged_by_hand; mkdir "$FAKE/screen-w1"  # cat fails on it
  verdict keep feat/x "its lead or a worker has a background job running"
}

never_done_when_github_cant_say() {
  topic; commit "$path"; pull merged feat/x 7 "$(git rev-parse feat/x)"; pull open feat/x 8
  # gh answers the first question, about the repo, and then no more.
  mkdir "$T/bin"
  # shellcheck disable=SC2016  # for the script it writes, not this one
  printf '#!/bin/sh\n[ "$1" = repo ] || exit 4\nexec "%s/tests/fakes/gh" "$@"\n' "$root" >"$T/bin/gh"
  chmod +x "$T/bin/gh"; PATH="$T/bin:$PATH"
  passes "$sweep"; has "can't tell what's open in it"
  passes "$sweep" --remove w1; has "can't tell what's open in it, left alone"
  run "$sweep" --remove-done
  not_called "worktree remove"
}

keep_one_that_others_build_on() {
  topic; merged_by_hand; pull open feat/y 8 "" feat/x
  verdict keep feat/x "pull request #8 is based on it"
  passes "$sweep" --remove w1
  passes "$sweep" --drop w1 123456789abc
  has "w1 feat-x: keep (pull request #8 is based on it), left alone"
  passes "$sweep" --remove-done
  not_called "worktree remove"
}

ask_when_github_has_commits_that_are_not_here() {
  topic; merged_by_hand
  git clone -q "$T/origin.git" "$T/other"; git -C "$T/other" checkout -q feat/x
  git -C "$T/other" commit -q --allow-empty -m "from elsewhere"; git -C "$T/other" push -q origin feat/x
  verdict ask feat/x "commits on GitHub that are neither here nor in main"
  passes "$sweep" --remove w1; passes "$sweep" --remove-done
  not_called "worktree remove"
  exits 1 "$sweep" --check w1; has "from elsewhere"
}

# git itself doesn't take the branch of a squash merge for merged.
a_squash_merged_branch_goes_too() {
  topic; commit "$path"; pull merged feat/x 7 "$(git rev-parse feat/x)"
  passes "$sweep" --remove w1; has "w1 feat-x: removed, local branch deleted"
}

remove_takes_a_topic_by_its_label_or_branch() {
  topic; merged_by_hand
  worktree feat/y; workspace w2 "$path" feat-y; commit "$path"; git merge -q -m merge feat/y; git push -q origin main
  passes "$sweep" --remove feat-x feat/y
  has "w1 feat-x: removed"; has "w2 feat-y: removed"
}

# Two of one name: neither is a safe guess.
a_name_that_two_have_removes_nothing() {
  topic; merged_by_hand
  worktree feat/y; workspace w2 "$path" feat-x
  passes "$sweep" --remove feat-x; has "feat-x: not a topic's worktree"
  not_called "worktree remove"
}

check_says_what_dropping_it_would_lose() {
  topic; merged_by_hand
  passes "$sweep" --check w1; equals "$out" "feat-x: done (all in main)"
  commit "$path"; touch "$path/new"
  exits 1 "$sweep" --check feat-x
  has "not finished (uncommitted files)"; has "?? new"; has "commits that are not in main, 1:"
  not_called "worktree remove"
}

drop_takes_only_what_the_user_saw() {
  topic; commit "$path"
  exits 1 "$sweep" --check w1
  local state; state=$(sed -n 's/^state: //p' <<<"$out")
  commit "$path"
  passes "$sweep" --drop w1 "$state"; has "it has changed since"; not_called "worktree remove"
  exits 1 "$sweep" --check w1; state=$(sed -n 's/^state: //p' <<<"$out")
  agent w1 feat-x-tests working
  passes "$sweep" --drop w1 "$state"; has "an agent in it is working"; not_called "worktree remove"
  rm "$FAKE/agents"
  passes "$sweep" --drop w1 "$state"; has "w1 feat-x: removed, local branch deleted"
}

# code: the state that --check gives for w1 now.
code() { exits 1 "$sweep" --check w1; state=$(sed -n 's/^state: //p' <<<"$out"); [[ -n $state ]] || fail "no state" "$out"; }

# Each of these came after the user saw what would be lost.
drop_stops_at_anything_that_came_since() {
  local state
  topic; commit "$path"; echo ".env" >"$path/.gitignore"; echo one >"$path/draft"; echo one >"$path/.env"
  code; echo two >"$path/draft"
  passes "$sweep" --drop w1 "$state"; has "it has changed since"
  code; echo two >"$path/.env"
  passes "$sweep" --drop w1 "$state"; has "it has changed since"
  code; git config branch.feat/x.coordHold true
  passes "$sweep" --drop w1 "$state"; has "it has changed since"
  code; pull open feat/x 7
  passes "$sweep" --drop w1 "$state"; has "it has changed since"
  not_called "worktree remove"
  code; passes "$sweep" --drop w1 "$state"; has "w1 feat-x: removed"
}

# pushed_meanwhile: from now on, someone pushes to feat/x while its worktree is being removed.
pushed_meanwhile() {
  git clone -q "$T/origin.git" "$T/other"; git -C "$T/other" checkout -q -B feat/x
  git -C "$T/other" commit -q --allow-empty -m "from elsewhere"
  mkdir "$T/bin"
  cat >"$T/bin/herdr" <<HERDR
#!/bin/sh
case "\$1 \$2" in "worktree remove") git -C "$T/other" push -q origin feat/x ;; esac
exec "$root/tests/fakes/herdr" "\$@"
HERDR
  chmod +x "$T/bin/herdr"; PATH="$T/bin:$PATH"
}
still_on_github() {
  has "remote branch kept: it got new commits meanwhile"; lacks "remote branch deleted"
  equals "$(git -C "$T/origin.git" log -1 --format=%s feat/x)" "from elsewhere"
}

a_commit_pushed_meanwhile_stays_on_github() {
  topic; merged_by_hand; pushed_meanwhile
  passes "$sweep" --remove w1; has "w1 feat-x: removed"; still_on_github
}

and_with_remove_done() {
  topic; merged_by_hand; pushed_meanwhile
  passes "$sweep" --remove-done; still_on_github
}

# There was no such branch on GitHub when it was checked.
and_when_the_branch_is_new_there() {
  topic; commit "$path"; git merge -q feat/x; git push -q origin main; pushed_meanwhile
  passes "$sweep" --remove w1; still_on_github
}

a_drop_names_the_ignored_files() {
  topic; commit "$path"; printf '.env\nbuilt/\n' >"$path/.gitignore"
  mkdir "$path/built"; touch "$path/built/a" "$path/built/b" "$path/.env"
  exits 1 "$sweep" --check w1
  has "files and folders that git ignores, 2:"; has "  .env"; has "  built/"; lacks "built/a"
}

# A build folder, and a file that the main checkout has too, aren't worth a word.
a_finished_topic_goes_and_names_only_the_ignored_files_of_its_own() {
  topic; printf '.env\nlocal.db\nbuilt/\n' >"$path/.gitignore"
  git -C "$path" add .gitignore; merged_by_hand
  mkdir "$path/built"; touch "$path/built/a"; echo same >"$path/.env"; echo same >"$repo/.env"; echo mine >"$path/local.db"
  passes "$sweep" --check w1
  equals "$out" "feat-x: done (all in main), with ignored files that only it has: local.db"
  passes "$sweep" --remove w1
  has "w1 feat-x: removed"; has "ignored files that only it had: local.db"; lacks .env; lacks built
}

remove_done_takes_only_the_done_ones() {
  topic; merged_by_hand; agent w1 feat-x "done"
  worktree feat/y; workspace w2 "$path" feat-y; agent w2 feat-y idle; commit "$path"
  passes "$sweep" --remove-done
  equals "$out" "w1 feat-x: removed, local branch deleted, remote branch deleted"
}

# herdr gives a workspace with no agent the status unknown.
remove_done_takes_one_whose_agent_is_gone() {
  topic unknown; merged_by_hand
  passes "$sweep" --remove-done; has "w1 feat-x: removed"
}

# Each agent counts, whatever the workspace's own status was in the list.
remove_done_leaves_any_agent_that_isnt_idle_or_done() {
  topic; merged_by_hand
  local status
  for status in working blocked unknown; do
    rm -f "$FAKE/agents"; agent w1 feat-x idle; agent w1 feat-x-docs "$status"
    passes "$sweep" --remove-done; equals "$out" ""
  done
  not_called "worktree remove"
}

# herdr's one status for the worktree may be old, or another tab's.
remove_leaves_a_working_worker() {
  topic; merged_by_hand; agent w1 feat-x idle; agent w1 feat-x-tests working
  passes "$sweep" --remove w1
  has "w1 feat-x: keep (an agent in it is working or blocked), left alone"
  not_called "worktree remove"
}

remove_done_leaves_one_on_hold() {
  topic; merged_by_hand; git config branch.feat/x.coordHold true
  passes "$sweep" --remove-done; equals "$out" ""
  not_called "worktree remove"
}

remove_done_goes_on_after_one_that_fails() {
  workspace w0 "$T/worktrees/deleted-by-hand" feat-w
  topic; merged_by_hand
  run "$sweep" --remove-done
  has "w1 feat-x: removed"
}

remove_needs_a_workspace() { exits 2 "$sweep" --remove; has "usage: sweep.sh"; }

check keep_a_working_topic
check keep_a_blocked_topic
check keep_a_branch_on_hold
check keep_a_background_job
check text_about_shells_on_the_screen_is_no_background_job
check keep_uncommitted_files
check keep_an_open_pull_request
check keep_a_branch_with_nothing_committed
check keep_a_detached_head
check a_detached_worktree_shows_every_reason_in_its_column
check done_when_all_in_the_default_branch
check done_when_its_pull_request_is_merged
check ask_when_commits_came_after_the_merge
check ask_when_commits_are_in_no_pull_request
check only_this_repos_other_worktrees_are_listed
check coordinators_and_the_general_session_are_not_listed
check a_topic_named_like_general_is_listed
check remove_takes_a_done_worktree_and_its_branches
check remove_leaves_keep_and_ask_alone
check remove_goes_on_after_one_it_leaves_alone
check keep_one_with_the_job_below_an_empty_line
check keep_one_whose_pane_cant_be_read
check never_done_when_github_cant_say
check keep_one_that_others_build_on
check ask_when_github_has_commits_that_are_not_here
check a_squash_merged_branch_goes_too
check remove_takes_a_topic_by_its_label_or_branch
check a_name_that_two_have_removes_nothing
check check_says_what_dropping_it_would_lose
check drop_takes_only_what_the_user_saw
check drop_stops_at_anything_that_came_since
check a_commit_pushed_meanwhile_stays_on_github
check and_with_remove_done
check and_when_the_branch_is_new_there
check a_drop_names_the_ignored_files
check a_finished_topic_goes_and_names_only_the_ignored_files_of_its_own
check remove_done_takes_only_the_done_ones
check remove_done_takes_one_whose_agent_is_gone
check remove_done_leaves_any_agent_that_isnt_idle_or_done
check remove_leaves_a_working_worker
check remove_done_leaves_one_on_hold
check remove_done_goes_on_after_one_that_fails
check remove_needs_a_workspace
finish
