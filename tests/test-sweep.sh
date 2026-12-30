#!/usr/bin/env bash
# skills/heel-cleanup/sweep.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/turns.sh
source "$root/tests/turns.sh"

sweep="$root/skills/heel-cleanup/sweep.sh"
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

the_address_of_the_remote_can_begin_at_the_worktree() {
  topic; merged_by_hand; git remote set-url origin ../../origin.git
  passes "$sweep" --remove w1; has "w1 feat-x: removed, local branch deleted, remote branch deleted"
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
  verdict keep feat/x "nobody can tell whether its lead or a worker has a background job running, as the pane w1 shows nothing or can't be read. Look at it, and close it if nothing runs there"
}

# herdr said that it could read it, and gave nothing. An agent always shows something, unlike a shell.
keep_one_whose_agent_shows_nothing() {
  topic; merged_by_hand; echo '{"workspace_id": "w1", "pane_id": "p1", "agent": "claude"}' >"$FAKE/panes"
  local nothing
  for nothing in "" $'\n  \n'; do
    printf '%s' "$nothing" >"$FAKE/screen-p1"; verdict keep feat/x "nobody can tell whether its lead or a worker has a background job running, as the pane p1 shows nothing or can't be read. Look at it, and close it if nothing runs there"
    passes "$sweep" --remove-done; equals "$out" ""; not_called "worktree remove"
  done
  # A job that another one shows is a job.
  echo '{"workspace_id": "w1", "pane_id": "p3", "agent": "claude"}' >>"$FAKE/panes"; claude_screen p3 "x" "⏵⏵ auto mode on · 1 shell"
  verdict keep feat/x "its lead or a worker has a background job running"; claude_screen p3 "x" "⏵⏵ auto mode on"
  claude_screen p1 "x" "⏵⏵ auto mode on"; verdict "done" feat/x "all in main"
  echo '{"workspace_id": "w1", "pane_id": "p2"}' >>"$FAKE/panes"; : >"$FAKE/screen-p2"; verdict "done" feat/x "all in main"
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

# Whatever else is open. Not once the coordinator wrote to it, nor to a lead that asks for itself. The state doesn't change with it, as the
# user's yes to a drop can go to that lead.
and_that_the_user_wrote_to_its_lead() {
  local state before turns="$repo/.git/worktrees/feat-x/turns"
  topic; commit "$path"; code; before=$state; lacks "the user wrote"; mkdir -p "$turns"
  echo '{"version": 1, "ordered": 1772409000, "user_wrote": 1772409900, "handover": {"state": "ready", "at": 1772409600, "turn": 1}, "turn": {"n": 2, "ended": 1772409950, "how": "done"}}' >"$turns/feat-x.json"
  code; has "commits that are not in main, 1:"; has "the user wrote to it at "; has ", after it handed over"; equals "$state" "$before"
  exits 1 "$sweep" --check w1 --but w1; lacks "the user wrote"; has "state: $state"
  jq -c '.ordered = 1772410000' "$turns/feat-x.json" >"$T/answered"; cp "$T/answered" "$turns/feat-x.json"; code; lacks "the user wrote"
}

# A lead that cleans up its own topic may not know what they told its worker.
and_to_a_worker_also_if_the_lead_asks() {
  local turns="$repo/.git/worktrees/feat-x/turns"
  topic; merged_by_hand; mkdir -p "$turns"; echo '{"version": 1, "ordered": 1772409600, "user_wrote": 1772409900}' >"$turns/feat-x.json"
  passes "$sweep" --check w1 --but w1; equals "$out" "feat-x: done (all in main)"
  echo '{"version": 1, "role": "worker", "user_wrote": 1772409700}' >"$turns/feat-x-tests.json"
  exits 1 "$sweep" --check w1 --but w1; has "feat-x: not finished (all in main, but the user wrote to feat-x-tests, a worker of feat-x, at "; lacks "the user wrote to it"; has "state: "
  # Between that look and the end of its turn, too. What they wrote to the lead itself was to clean up.
  HEEL_LEAD_TURN="w1 gone" passes "$sweep" --remove w1; has "w1 feat-x: read (the user wrote to feat-x-tests, "; has "left alone, as that came after the last look at it"; not_called "worktree remove"
  equals "$(git config branch.feat/x.coordTold)" ""  # the coordinator doesn't know yet
  rm "$turns/feat-x-tests.json"; HEEL_LEAD_TURN="w1 gone" passes "$sweep" --remove w1; has "w1 feat-x: removed"
}

# Whoever names a topic goes by an earlier look.
one_that_the_user_wrote_to_since_the_last_look_stays() {
  local turns="$repo/.git/worktrees/feat-x/turns"
  topic; merged_by_hand; mkdir -p "$turns"; echo '{"version": 1, "ordered": 1772409600}' >"$turns/feat-x.json"; passes "$sweep"; has "done "
  wrote() { jq -nc --argjson at "$1" '{version: 1, ordered: 1772409600, user_wrote: $at}' >"$turns/feat-x.json"; }
  stays_once() { passes "$sweep" --remove w1; has "w1 feat-x: read (the user wrote to it at "; has "), left alone, as that came after the last look at it. Once it's settled, it can go"; not_called "worktree remove"; }
  wrote 1772409700; stays_once
  # The list and a check are such looks, but not what comes after them.
  after() { wrote $(($(date +%s) + 5)); stays_once; passes "$sweep" "$@"; has "the user wrote to it at "; stays_once; }
  after; after --check w1
  # Nor one that couldn't say it.
  mkdir "$T/bin"; printf '#!/bin/bash\n[[ " $* " != *" --ignored "* ]] || exit 128\nexec "%s" "$@"\n' "$(command -v git)" >"$T/bin/git"; chmod +x "$T/bin/git"
  wrote $(($(date +%s) - 5)); git config --unset branch.feat/x.coordTold; PATH="$T/bin:$PATH" exits 1 "$sweep" --check w1; lacks "the user wrote to it"; stays_once
  wrote $(($(date +%s) - 5)); passes "$sweep"; has "read "; passes "$sweep" --remove w1; has "w1 feat-x: removed"
}

# The state doesn't tell, so the result does.
a_drop_says_what_the_user_wrote_there_meanwhile() {
  local state turns="$repo/.git/worktrees/feat-x/turns"
  topic; commit "$path"; mkdir -p "$turns"; echo '{"version": 1, "ordered": 1772409600}' >"$turns/feat-x.json"
  code; lacks "the user wrote"; echo '{"version": 1, "ordered": 1772409600, "user_wrote": 1772409900}' >"$turns/feat-x.json"
  passes "$sweep" --drop w1 "$state"; has "w1 feat-x: removed"; has $'\nw1 feat-x: this went with it, and nobody had dealt with it: the user wrote to it at '
}
# Not if that lead dropped its own topic: the user's yes was that.
but_not_of_a_lead_that_dropped_its_own() {
  local state turns="$repo/.git/worktrees/feat-x/turns"
  topic; agent w1 feat-x idle; commit "$path"; mkdir -p "$turns"; echo '{"version": 1, "ordered": 1772409600, "user_wrote": 1772409900}' >"$turns/feat-x.json"
  code; HEEL_LEAD_TURN="w1 none" passes "$sweep" --drop w1 "$state"; has "w1 feat-x: removed"; lacks "the user wrote"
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

# Only its lead has to say whether that pull request is its own, and starts a job right after the first look.
drop_leaves_one_that_is_in_use_by_now() {
  local turns chats
  with_a_conversation; linked example/app 8; claude_screen w1 "x" "⏵⏵ auto mode on · 1 shell"; cp -R "$FAKE" "$T/busy"; claude_screen w1 "x" "⏵⏵ auto mode on"
  mkdir "$T/bin"
  cat >"$T/bin/herdr" <<HERDR
#!/bin/bash
if [[ \$1 == pane && \$2 == read ]]; then echo >>"$T/looks"; [[ \$(wc -l <"$T/looks") -lt 2 ]] || cp "$T/busy/"screen* "$FAKE/"; fi
exec "$root/tests/fakes/herdr" "\$@"
HERDR
  chmod +x "$T/bin/herdr"
  PATH="$T/bin:$PATH" passes "$sweep" --drop w1 123456789abc; has "left alone"; not_called "worktree remove"
  [[ $(wc -l <"$T/looks") -ge 2 ]] || fail "it looked only once"
}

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

# A topic isn't dropped while a worker's file in it can't be read. That is said whatever else is open there, or the user is stuck.
a_file_that_keeps_a_topic_is_named_whatever_else_is_open() {
  local state open file="$repo/.git/worktrees/feat-x/turns/feat-x-tests.json" why="nobody knows whether the user wrote to a worker, nor which pull requests it has open, as its file can't be read. Once both are settled, delete that:"
  topic; commit "$path"; mkdir -p "${file%/*}"
  for open in "commits in no merged pull request" "pull request #7 is open" "on hold" "uncommitted files"; do
    case $open in pull*) pull open feat/x 7 ;; "on hold") git config branch.feat/x.coordHold true ;; uncommitted*) touch "$path/new" ;; esac
    rm -f "$file"; code; : >"$file"
    exits 1 "$sweep" --check w1; has "feat-x: not finished ($open)"; has "it can't be dropped yet: $why $file"; lacks "state:"
    passes "$sweep" --drop w1 "$state"; has "w1 feat-x: it can't be dropped ($why $file), left alone"; not_called "worktree remove"
  done
  # As it says.
  rm "$file"; code; passes "$sweep" --drop w1 "$state"; has "w1 feat-x: removed"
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

# goes_on: feat/x is merged, and its lead has gone on in feat/y, in the same worktree, with pull request #8.
goes_on() {
  topic; agent w1 feat-x idle; merged_by_hand
  git -C "$path" switch -q -c feat/y; commit "$path"; git -C "$path" push -q origin feat/y; pull open feat/y 8
}
stays() { passes "$sweep" --remove-done; equals "$out" ""; passes "$sweep" --remove w1; has "left alone"; not_called "worktree remove"; }
a_lead_that_goes_on_in_another_branch_keeps_its_worktree() {
  goes_on; verdict keep feat/y "pull request #8 is open"; stays
  # Also when the merged one is checked out again.
  git -C "$path" switch -q feat/x; verdict keep feat/x "its lead has pull request #8 open too, from feat/y"; stays
  # Without one, only whoever reads it can tell whether that is still wanted.
  local more="all in main, but its lead has feat/y too, with commits in no merged pull request"
  : >"$FAKE/pulls"; verdict "read" feat/x "$more"; passes "$sweep" --remove-done; equals "$out" ""; not_called "worktree remove"
  passes "$sweep" --check w1; equals "$out" "feat-x: done ($more)"
  # The user decides that, if the lead cleans up its own topic.
  exits 1 "$sweep" --check w1 --but w1; has "feat-x: not finished ($more)"; has "state: "
  # Only GitHub has it, as when it was pushed from another folder.
  git branch -q -D feat/y; verdict "read" feat/x "$more"
  touch "$FAKE/gh-down"; run "$sweep" --remove-done; not_called "worktree remove"; rm "$FAKE/gh-down"
  # GitHub's "Update branch" put main into it before it was merged as one commit.
  local tip; tip=$(git rev-parse origin/feat/y); git switch -q --detach "$tip"; commit "$repo"; git push -q origin HEAD:refs/heads/updated
  pull merged feat/y 8 "$(git rev-parse HEAD)"; git switch -q main; verdict "done" feat/x "all in main"
  # It pushes its screenshots to a branch that never goes into main.
  git -C "$path" switch -q --orphan screenshots; commit "$path"; git -C "$path" switch -q feat/x; verdict "done" feat/x "all in main"
  # Named, it goes too, and what isn't merged stays.
  : >"$FAKE/pulls"; verdict "read" feat/x "$more"
  passes "$sweep" --remove w1; has "w1 feat-x: removed"; equals "$(git rev-parse origin/feat/y)" "$tip"
}

# In a topic whose lead has a pull request open from another branch, each question to git, GitHub and herdr gets no answer once.
whatever_fails_nothing_open_goes() {
  local name its with at real; real=$(command -v git)
  goes_on; git -C "$path" switch -q feat/x; mkdir "$T/bin"
  for name in git gh herdr; do
    its="$root/tests/fakes/$name" with=1; [[ $name != git ]] || its=$real with=128
    cat >"$T/bin/$name" <<FAILS
#!/bin/bash
at=\$((\$(<"$T/at") + 1)); echo "\$at" >"$T/at"
if [[ \$at == "\$FAILS_AT" ]]; then echo "$name \$*" >"$T/failed"; exit $with; fi
exec "$its" "\$@"
FAILS
    chmod +x "$T/bin/$name"
  done
  for at in {1..90}; do
    echo 0 >"$T/at"; rm -f "$T/failed"
    FAILS_AT=$at PATH="$T/bin:$PATH" run "$sweep" --remove-done
    [[ -e $T/failed ]] || break
    [[ -e $path ]] || fail "it's gone, as this failed: $(<"$T/failed")"
  done
  (( at > 20 && at < 90 )) || fail "it asked $at times"
  not_called "worktree remove"
}

# It worked on that one in a clone, so git has no trace of it in the worktree. But its reviewer read it from there.
a_branch_that_it_only_had_reviewed_is_its_own_too() {
  topic; agent w1 feat-x idle; merged_by_hand; git branch -q feat/y; git branch -q feat/z
  git worktree add -q "$T/worktrees/other" feat/y; commit "$T/worktrees/other"; git worktree remove "$T/worktrees/other"; pull open feat/y 8
  verdict "done" feat/x "all in main"
  (cd "$path" && "$root/skills/heel-review/review.sh" diff feat/y >/dev/null 2>&1); verdict keep feat/x "its lead has pull request #8 open too, from feat/y"; stays
  # The same while it has a worktree of its own for that. Not if that is another topic, with a workspace.
  git config --unset branch.feat/y.coordLead; git worktree add -q "$T/worktrees/feat-y" feat/y; verdict "done" feat/x "all in main"
  (cd "$path" && "$root/skills/heel-review/review.sh" diff feat/y >/dev/null 2>&1); verdict keep feat/x "its lead has pull request #8 open too, from feat/y"; stays
  # Also when the review ran in that one: the lead's file says whose it is.
  git config --unset branch.feat/y.coordLead
  (cd "$T/worktrees/feat-y" && TURN_FILE="$repo/.git/worktrees/feat-x/turns/feat-x.json" "$root/skills/heel-review/review.sh" diff feat/y >/dev/null 2>&1)
  verdict keep feat/x "its lead has pull request #8 open too, from feat/y"
  # Or in a clone, which has settings of its own.
  git config --unset branch.feat/y.coordLead; git clone -q -b feat/y "$repo" "$T/clone"
  (cd "$T/clone" && TURN_FILE="$repo/.git/worktrees/feat-x/turns/feat-x.json" "$root/skills/heel-review/review.sh" diff feat/y >/dev/null 2>&1)
  verdict keep feat/x "its lead has pull request #8 open too, from feat/y"
  # The coordinator is no topic.
  workspace w2 "$T/worktrees/feat-y" app-coord; verdict keep feat/x "its lead has pull request #8 open too, from feat/y"
  jq -c 'if .workspace_id == "w2" then .label = "feat-y" else . end' "$FAKE/workspaces" >"$T/spaces"; cp "$T/spaces" "$FAKE/workspaces"
  passes "$sweep"; has "in main"; lacks "from feat/y"
  passes "$sweep" --remove-done; has "w1 feat-x: removed"
}

# with_a_conversation: feat/x is merged, and its lead has the conversation abc-1. feat/y has an open pull request, #8, and no workspace.
with_a_conversation() {
  turns="$repo/.git/worktrees/feat-x/turns" chats="$HOME/.claude/projects/-app"
  topic; agent w1 feat-x idle; merged_by_hand; git worktree add -q -b feat/y "$T/second"; commit "$T/second"; git -C "$T/second" push -q origin feat/y; pull open feat/y 8
  mkdir -p "$turns" "$chats"; echo '{"version": 1, "session": "abc-1", "turn": {"n": 1, "ended": 5, "how": "done"}}' >"$turns/feat-x.json"; echo '{}' >"$turns/feat-x.settings.json"
}
# linked <repo> <number>: what its conversation notes.
linked() { jq -nc --arg repo "$1" --argjson number "$2" '{type: "user"}, {type: "pr-link", sessionId: "abc-1", prNumber: $number, prRepository: $repo}' >"$chats/abc-1.jsonl"; }

# Without a review, as with Review none. Claude Code notes in a conversation which pull requests it has worked with, or only named: so
# whose it is, only somebody who looks can tell.
a_pull_request_in_its_conversation_is_left_to_the_coordinator() {
  local turns chats more="all in main, but pull request #8 from feat/y is open, which its lead or a worker has worked with, or only named"
  with_a_conversation
  linked example/app 8; verdict "read" feat/x "$more"; passes "$sweep" --remove-done; equals "$out" ""; not_called "worktree remove"
  # A worker's as well, and by the name that the repo had then. Not one of another repo with that number.
  mv "$turns/feat-x.json" "$turns/feat-x-tests.json"; linked example/earlier 8; verdict "read" feat/x "$more"
  # Also if nobody knows what became of its last turn.
  echo '{"version": 1, "ordered": 4000000000}' >"$turns/feat-x.json"; : >"$turns/feat-x-tests.json.unknown.a"
  verdict "read" feat/x "$more"; rm "$turns/feat-x.json" "$turns"/*.unknown.*
  linked example/other 8; verdict "done" feat/x "all in main"
  # One that isn't there is none.
  linked example/gone 8; verdict "done" feat/x "all in main"; linked example/app 99; verdict "done" feat/x "all in main"
  # Nor one that is another topic's, or closed.
  linked example/app 8; workspace w2 "$T/second" feat-y; passes "$sweep"; has "in main"; lacks "from feat/y"
  : >"$FAKE/pulls"; pull closed feat/y 8; sed -i.old '$d' "$FAKE/workspaces"; verdict "done" feat/x "all in main"
  # Named, it goes, and that pull request stays.
  : >"$FAKE/pulls"; pull open feat/y 8; verdict "read" feat/x "$more"
  passes "$sweep" --remove w1; has "w1 feat-x: removed"; git -C "$T/origin.git" show-ref --verify --quiet refs/heads/feat/y || fail "feat/y is gone on GitHub"
}

# Nobody hears of the rest otherwise: whoever reads that line, and then names the topic, goes by it.
a_named_pull_request_hides_nothing_else() {
  local turns chats named="pull request #8 from feat/y is open, which its lead or a worker has worked with, or only named"
  with_a_conversation; linked example/app 8; cp "$turns/feat-x.json" "$T/through"
  # stays_with <what the line says too>: neither the hourly round removes it, nor whoever names it.
  stays_with() {
    passes "$sweep"; has "keep "; has "all in main, but $named. Also, $1"
    stays; exits 1 "$sweep" --check w1; has "feat-x: not finished (all in main, but $named. Also, $1"
  }
  # What the user wrote to a worker is in no file of its lead's, which is all that wait-agent.sh reads.
  jq -c '.ordered = 1772409600' "$T/through" >"$turns/feat-x.json"; echo '{"version": 1, "role": "worker", "user_wrote": 1772409900}' >"$turns/feat-x-tests.json"
  stays_with "the user wrote to feat-x-tests, a worker of feat-x, at "
  # To the lead as well: then it's both.
  jq -c '.ordered = 1772409600 | .user_wrote = 1772409700' "$T/through" >"$turns/feat-x.json"; stays_with "the user wrote to feat-x-tests, "; has ". Also, the user wrote to it at "
  # The user can still drop it.
  has "dropping it would lose:"; has "state: "
  # Once the coordinator has written to the lead, it's as before.
  jq -c '.ordered = 1772410000' "$T/through" >"$turns/feat-x.json"; verdict "read" feat/x "all in main, but $named"; rm "$turns/feat-x-tests.json"
  jq -c '.handover = {state: "stuck", at: 1772409600, turn: 1}' "$T/through" >"$turns/feat-x.json"; stays_with "its lead handed over as stuck at "
  jq -c '.turn.how = "died"' "$T/through" >"$turns/feat-x.json"; stays_with "its lead was in the middle of its work, or waits for a job"
  jq -c '.orders = [{n: 1, at: 1772409600, text: "do it"}]' "$T/through" >"$turns/feat-x.json"; stays_with "its lead hasn't read yet what it was told last"
  : >"$turns/feat-x.json"; echo '{"version": 1, "session": "abc-1", "ordered": 1772409600}' >"$turns/feat-x-tests.json"; stays_with "nobody knows whether the user wrote to feat-x, "; rm "$turns/feat-x-tests.json"
  # Nor does it hide another pull request, or that nobody can tell the rest.
  cp "$T/through" "$turns/feat-x.json"; git branch -q feat/z; git push -q origin feat/z; pull open feat/z 9
  linked example/app 8; cp "$chats/abc-1.jsonl" "$T/one"; linked example/app 9; cat "$T/one" >>"$chats/abc-1.jsonl"
  verdict "read" feat/x "all in main, but $named. Also, ${named//8 from feat\/y/9 from feat/z}"
  linked example/down 8; cat "$T/one" >>"$chats/abc-1.jsonl"
  verdict ask feat/x "all in main, but nobody can tell whether its lead has another pull request open: example/down, gh repo view: HTTP 502: Bad Gateway (https://api.github.com/graphql). Also, $named"
  passes "$sweep" --remove w1; has "left alone"; not_called "worktree remove"
}

# With no pull request it's for the coordinator to read, as before, but all of it.
nor_does_another_branch() {
  local turns chats
  with_a_conversation; linked example/other 8; git -C "$path" switch -q -c feat/z; commit "$path"; git -C "$path" switch -q feat/x
  jq -c '.ordered = 1772409600 | .user_wrote = 1772409700 | .handover = {state: "stuck", at: 1772409600, turn: 1}' "$turns/feat-x.json" >"$T/wrote"; cp "$T/wrote" "$turns/feat-x.json"
  passes "$sweep"; has "read "; has "all in main, but its lead has feat/z too, with commits in no merged pull request. Also, the user wrote to it at "; has ". Also, its lead handed over as stuck at "
  passes "$sweep" --remove-done; equals "$out" ""; not_called "worktree remove"
}

# A worktree is never taken for one with nothing open then, and yet can go: with what the user saw and agreed to.
what_nobody_can_tell_of_its_conversations_is_left_to_the_user() {
  local turns chats state nobody="all in main, but nobody can tell whether its lead has another pull request open"
  with_a_conversation
  is_asked() {
    verdict ask feat/x "$nobody: $1"; passes "$sweep" --remove-done; equals "$out" ""
    passes "$sweep" --remove w1; has "w1 feat-x: ask ($nobody: $1), left alone"; not_called "worktree remove"
  }
  # Claude Code deletes them after a while.
  is_asked "the conversation abc-1: Claude Code has no record of it"
  # Not if nobody has told it anything, as a worker's in a tab that was never used.
  jq -c 'del(.turn)' "$turns/feat-x.json" >"$turns/feat-x-spare.json"; linked example/other 8; sed -i.old s/abc-1/abc-2/ "$turns/feat-x-spare.json"; verdict "done" feat/x "all in main"
  rm "$turns"/feat-x-spare.json*
  printf '{"type":"pr-link","prNumber":8,"prRepo' >>"$chats/abc-1.jsonl"; is_asked "the conversation abc-1: a line of it is broken"
  linked example/down 8; is_asked "example/down, gh repo view: HTTP 502: Bad Gateway (https://api.github.com/graphql)"
  # The user decides by all that there is.
  cp "$turns/feat-x.json" "$T/through"; jq -c '.handover = {state: "stuck", at: 1772409600, turn: 1}' "$T/through" >"$turns/feat-x.json"
  passes "$sweep"; has "ask "; has "(https://api.github.com/graphql). Also, its lead handed over as stuck at "; cp "$T/through" "$turns/feat-x.json"
  # The same of a lead's own file, if that lead asks for itself. Of any other the verdict says so anyway.
  linked example/other 8; : >"$turns/feat-x.json"; passes "$sweep"; has "read "; has "but nobody knows whether the user wrote to feat-x"
  exits 1 "$sweep" --check w1 --but w1; has "feat-x: not finished ($nobody: what the hook of feat-x wrote down can't be read"
  has "dropping it would lose:"; state=$(sed -n 's/^state: //p' <<<"$out")
  passes "$sweep" --drop w1 "$state"; has "w1 feat-x: removed"
}

# It had to be emptied, as nothing else could be written there: what it has open nobody can tell. Nor what the user wrote to it, and once
# the file is gone nothing says so any more.
the_file_of_a_worker_that_cannot_be_read_keeps_it() {
  local how turns chats
  with_a_conversation; linked example/other 8
  # It can't be dropped before that, also not as the user has seen it earlier.
  commit "$path"; exits 1 "$sweep" --check feat-x; local state=${out##*state: }; [[ $state =~ ^[0-9a-f]{12}$ ]] || fail "no state: $out"
  git merge -q feat/x; git push -q origin main feat/x
  local why="nobody knows whether the user wrote to a worker, nor which pull requests it has open, as its file can't be read. Once both are settled, delete that: $turns/feat-x-tests.json"
  for how in : mark; do
    : >"$turns/feat-x-tests.json"; $how "$turns/feat-x-tests.json"; verdict keep feat/x "$why"
    passes "$sweep" --remove-done; equals "$out" ""; passes "$sweep" --remove feat-x; not_called "worktree remove"; exits 1 "$sweep" --check feat-x; has "not finished ($why)"
    has "it can't be dropped before that"; lacks "state:"
    passes "$sweep" --drop feat-x "$state"; has "feat-x: it can't be dropped ($why), left alone"; not_called "worktree remove"
  done
  # Also if that isn't why it's not finished.
  git config branch.feat/x.coordHold true; exits 1 "$sweep" --check feat-x; has "not finished (on hold)"; has "it can't be dropped yet: $why"; lacks "state:"
  passes "$sweep" --drop feat-x "$state"; has "feat-x: it can't be dropped ($why), left alone"; not_called "worktree remove"; git config --unset branch.feat/x.coordHold
  # As it says.
  rm "$turns"/feat-x-tests.json*; verdict "done" feat/x "all in main"
}

# What its hook has written down: the hourly round leaves it, and whoever has read it can name it.
one_whose_lead_is_not_through_is_left_to_the_coordinator() {
  lead; cd "$repo" || exit 1; workspace w1 "$path" feat-x; merged_by_hand
  left() { verdict "read" feat/x "all in main, but $1"; passes "$sweep" --remove-done; equals "$out" ""; not_called "worktree remove"; }
  asks; left "its lead was in the middle of its work, or waits for a job or a wake-up of its own"
  stop; stop; left "its lead has yet to hand over what the coordinator last asked it for"
  asks; "$handover" answered <<<"" >/dev/null; stop
  passes "$sweep"; has "but its lead handed over as answered at "; has ", and waits for the coordinator"; passes "$sweep" --remove-done; equals "$out" ""
  # The same for one that is gone.
  : >"$FAKE/agents"; passes "$sweep" --remove-done; equals "$out" ""; agent w1 feat-x idle
  # As ready it waits for the merge, and that is done.
  cp "$TURN_FILE" "$T/answered"; jq -c '.handover.state = "ready"' "$T/answered" >"$TURN_FILE"; verdict "done" feat/x "all in main"
  # Also once its branch has moved on, as all of that is merged.
  jq -c '.handover.commit = "0000000"' "$TURN_FILE" >"$T/moved"; cp "$T/moved" "$TURN_FILE"; verdict "done" feat/x "all in main"
  # What the user wrote to a worker counts as well, until the coordinator writes to its lead.
  jq -c '.role = "worker" | .user_wrote = .ordered + 9' "$TURN_FILE" >"${TURN_FILE%/*}/tests.json"; passes "$sweep"; has "read "; has "but the user wrote to tests, a worker of feat-x, at "
  passes "$sweep" --remove-done; equals "$out" ""; rm "${TURN_FILE%/*}/tests.json"
  # Nobody knows, if it can't be read.
  local broken; cp "$TURN_FILE" "$T/ready"
  for broken in "" '{"version": 1, "turn":' '{"version": 2}' '{"version": 1, "handover": 7}' '{"version": 1, "turn": 7}'; do
    printf '%s' "$broken" >"$TURN_FILE"; passes "$sweep"; has "read "; has "but nobody knows whether "; passes "$sweep" --remove-done; equals "$out" ""
  done
  passes "$sweep"; has "nobody knows whether its lead is through"
  cp "$T/ready" "$TURN_FILE"
  prompt "one more thing"; stop; passes "$sweep"; has "but the user wrote to it at "; passes "$sweep" --remove-done; equals "$out" ""
  # Not if the lead asks about its own topic, as the user has just told it to, nor once they said that it can be merged.
  passes "$sweep" --check w1 --but w1; equals "$out" "feat-x: done (all in main)"
  git config branch.feat/x.coordMergeWhen "$(($(date +%s) + 5))"; verdict "done" feat/x "all in main"; git config --unset branch.feat/x.coordMergeWhen
  sleep 1  # of the same second nobody knows what came first
  passes "$sweep" --check w1; has "feat-x: done (all in main, but the user wrote to it at "
  passes "$sweep" --remove w1; has "w1 feat-x: removed"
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
check the_address_of_the_remote_can_begin_at_the_worktree
check remove_leaves_keep_and_ask_alone
check remove_goes_on_after_one_it_leaves_alone
check keep_one_with_the_job_below_an_empty_line
check keep_one_whose_pane_cant_be_read
check keep_one_whose_agent_shows_nothing
check never_done_when_github_cant_say
check keep_one_that_others_build_on
check ask_when_github_has_commits_that_are_not_here
check a_squash_merged_branch_goes_too
check remove_takes_a_topic_by_its_label_or_branch
check a_name_that_two_have_removes_nothing
check check_says_what_dropping_it_would_lose
check and_that_the_user_wrote_to_its_lead
check and_to_a_worker_also_if_the_lead_asks
check one_that_the_user_wrote_to_since_the_last_look_stays
check a_drop_says_what_the_user_wrote_there_meanwhile
check but_not_of_a_lead_that_dropped_its_own
check drop_takes_only_what_the_user_saw
check drop_stops_at_anything_that_came_since
check drop_leaves_one_that_is_in_use_by_now
check a_commit_pushed_meanwhile_stays_on_github
check and_with_remove_done
check and_when_the_branch_is_new_there
check a_file_that_keeps_a_topic_is_named_whatever_else_is_open
check a_drop_names_the_ignored_files
check a_finished_topic_goes_and_names_only_the_ignored_files_of_its_own
check remove_done_takes_only_the_done_ones
check remove_done_takes_one_whose_agent_is_gone
check remove_done_leaves_any_agent_that_isnt_idle_or_done
check remove_leaves_a_working_worker
check remove_done_leaves_one_on_hold
check remove_done_goes_on_after_one_that_fails
check a_lead_that_goes_on_in_another_branch_keeps_its_worktree
check whatever_fails_nothing_open_goes
check a_branch_that_it_only_had_reviewed_is_its_own_too
check a_pull_request_in_its_conversation_is_left_to_the_coordinator
check a_named_pull_request_hides_nothing_else
check nor_does_another_branch
check what_nobody_can_tell_of_its_conversations_is_left_to_the_user
check the_file_of_a_worker_that_cannot_be_read_keeps_it
check one_whose_lead_is_not_through_is_left_to_the_coordinator
check remove_needs_a_workspace
finish
