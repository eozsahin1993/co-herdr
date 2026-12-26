#!/usr/bin/env bash
# skills/cleanup/sweep.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

sweep="$root/skills/cleanup/sweep.sh"
# worker [<status>]: a worktree on feat/x, open in workspace w1.
worker() { worktree feat/x; workspace w1 "$path" feat-x "${1:-idle}"; }
# merged_by_hand: feat/x has a commit, and main has it too.
merged_by_hand() { commit "$path"; git merge -q feat/x; git push -q origin main feat/x; }
# verdict <verdict> <branch> <reason>: what the list says of w1.
verdict() {
  passes "$sweep"
  local v ws label branch reason
  read -r v ws label branch reason <<<"$out"
  equals "$v $ws $label $branch: $reason" "$1 w1 feat-x $2: $3"
}

keep_a_working_worker() { worker working; merged_by_hand; verdict keep feat/x "its worker is working"; }

keep_a_background_job() {
  worker; merged_by_hand; screen w1 "bypass off · 1 shell · ctrl+t"
  verdict keep feat/x "its worker has a background job running"
}

keep_uncommitted_files() { worker; merged_by_hand; touch "$path/new"; verdict keep feat/x "uncommitted files"; }

keep_an_open_pull_request() { worker; commit "$path"; pull open feat/x 7; verdict keep feat/x "pull request #7 is open"; }

keep_a_branch_with_nothing_committed() { worker; verdict keep feat/x "nothing committed yet"; }

keep_a_detached_head() {
  worker; git -C "$path" checkout -q --detach
  verdict keep "(detached)" "detached HEAD: look at it yourself"
}

# The other reasons to keep it come before the detached HEAD's own.
a_detached_worktree_shows_every_reason_in_its_column() {
  worker working; git -C "$path" checkout -q --detach
  verdict keep "(detached)" "its worker is working"
  rm "$FAKE/workspaces"; workspace w1 "$path" feat-x idle
  screen w1 "1 shell still running"
  verdict keep "(detached)" "its worker has a background job running"
  rm "$FAKE/screen-w1"; touch "$path/new"
  verdict keep "(detached)" "uncommitted files"
  passes "$sweep" --remove w1
  has "w1 feat-x: keep (uncommitted files), left alone"
  not_called "gh pr list"
}

done_when_all_in_the_default_branch() { worker; merged_by_hand; verdict "done" feat/x "all in main"; }

# A squash merge: the branch's commits aren't in main.
done_when_its_pull_request_is_merged() {
  worker; commit "$path"; pull merged feat/x 7 "$(git rev-parse feat/x)"
  verdict "done" feat/x "pull request #7 is merged"
}

ask_when_commits_came_after_the_merge() {
  worker; commit "$path"; pull merged feat/x 7 "$(git rev-parse feat/x)"; commit "$path"
  verdict ask feat/x "commits in no merged pull request"
}

ask_when_commits_are_in_no_pull_request() { worker; commit "$path"; verdict ask feat/x "commits in no merged pull request"; }

only_this_repos_other_worktrees_are_listed() {
  worktree own/tree; workspace w1 "$path" own-tree
  workspace w2 "$T/elsewhere" theirs idle "$T/code/other/.git"
  cd "$path" || exit 1
  passes "$sweep"
  equals "$out" ""
}

coordinators_and_the_general_session_are_not_listed() {
  not_workers idle
  passes "$sweep"
  equals "$out" ""
  passes "$sweep" --remove ws-general
  has "ws-general: not a worker worktree of this repo, left alone"
}

a_worker_named_like_general_is_listed() {
  worktree docs/foo-general; workspace w1 "$path" docs-foo-general
  passes "$sweep"
  has "docs-foo-general"
}

remove_takes_a_done_worktree_and_its_branches() {
  worker; merged_by_hand
  passes "$sweep" --remove w1
  has "w1 feat-x: removed, local branch deleted, remote branch deleted"
  [[ ! -e $path ]] || fail "$path is still there"
  ! git show-ref --verify --quiet refs/heads/feat/x || fail "the local branch is still there"
  called "gh api -X DELETE repos/example/app/git/refs/heads/feat/x"
}

remove_leaves_keep_and_ask_alone() {
  worker working
  worktree feat/y; workspace w2 "$path" feat-y; commit "$path"
  passes "$sweep" --remove w1 w2 w9
  has "w1 feat-x: keep (its worker is working), left alone"
  has "w2 feat-y: ask (commits in no merged pull request), left alone"
  has "w9: not a worker worktree of this repo, left alone"
  not_called "worktree remove"
  not_called "gh api"
}

remove_goes_on_after_one_it_leaves_alone() {
  worker; merged_by_hand
  passes "$sweep" --remove w9 w1
  has "w1 feat-x: removed"
}

remove_needs_a_workspace() { exits 2 "$sweep" --remove; has "usage: sweep.sh"; }

check keep_a_working_worker
check keep_a_background_job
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
check a_worker_named_like_general_is_listed
check remove_takes_a_done_worktree_and_its_branches
check remove_leaves_keep_and_ask_alone
check remove_goes_on_after_one_it_leaves_alone
check remove_needs_a_workspace
finish
