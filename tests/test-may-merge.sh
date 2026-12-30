#!/usr/bin/env bash
# skills/heel-watch/may-merge.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

may_merge="$root/skills/heel-watch/may-merge.sh"
topic="$(dirname "$may_merge")/topic.sh"
settings="$root/skills/heel-settings/settings.sh"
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
  # Only half of it was written down.
  git config branch.feat/x.coordChecked "$head"; refused "no final check has passed ${head:0:7}: "; git config --unset branch.feat/x.coordSentBack; passes "$may_merge" feat/x "$head"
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

# Set back on GitHub, and first not here: the review was of something else, which can have reverted this very commit.
one_that_was_set_back_is_reviewed_again() {
  ready; commit "$path" "taken back"; local later; later=$(git rev-parse feat/x); git config branch.feat/x.coordReviewed "$later"
  refused "the review of feat/x was of ${later:0:7}, a later commit that it was set back from: "; has "git reset --keep ${head:0:7}. Then have ${head:0:7} reviewed"
  git -C "$path" reset -q --keep "$head"; refused "the review of feat/x was of ${later:0:7}, a later commit that it was set back from: have ${head:0:7} reviewed"; lacks "git reset"
}

# Stacked: a review of the upper one says nothing about the lower one.
a_review_of_the_one_on_top_isnt_its_own() {
  ready; git config --unset branch.feat/x.coordReviewed
  git worktree add -q -b feat/y "$T/worktrees/feat-y" feat/x; commit "$T/worktrees/feat-y" "on top"
  git config branch.feat/y.coordReviewed "$(git rev-parse feat/y)"; refused "no review of feat/x is known: "
  # Nor if the lower one isn't here under its name, so that the upper one is asked.
  git -C "$path" checkout -q --detach; git branch -q -D feat/x; refused "no review of feat/x is known, only one of"
}

# It goes by what the lead's hook wrote down, whoever still runs a wait, and whether the lead is there or not.
no_while_the_user_talks_with_its_lead() {
  ready; local turns="$repo/.git/worktrees/feat-x/turns" now; now=$(date +%s); mkdir -p "$turns"
  wrote() { jq -nc --argjson user "$1" --argjson ordered "$2" '{version: 1, role: "lead", agent: "feat-x", pid: 0, user_wrote: $user, ordered: $ordered, handover: {state: "ready", at: 5}}' >"$turns/feat-x.json"; }
  wrote $((now - 50)) $((now - 90)); refused "the user wrote to it at "; has "after it handed over. Ask the lead what came of it"
  git -C "$path" checkout -q --detach; refused "the user wrote to it at "; git -C "$path" checkout -q feat/x
  wrote $((now - 50)) $((now - 40)); passes "$may_merge" feat/x "$head"; lacks "the user wrote"
  # They've said since that it can be merged. And then something else, to its lead.
  wrote $((now - 50)) $((now - 90)); "$topic" feat/x merge "blue it is, merge it" >/dev/null; passes "$may_merge" feat/x "$head"
  wrote $((now + 50)) $((now - 90)); refused "the user wrote to it at "
}

# The lead is named after its branch, whatever its worktree has now, and the user's word is about the branch to merge.
their_word_ends_it_whatever_the_lead_has_checked_out() {
  ready; local turns="$repo/.git/worktrees/feat-x/turns"; mkdir -p "$turns"; echo '{"version": 1, "role": "lead", "user_wrote": 90, "ordered": 50}' >"$turns/feat-x.json"
  git -C "$path" checkout -q -b feat/part-two; refused "the user wrote to it at "
  "$topic" feat/x merge "merge it" >/dev/null; passes "$may_merge" feat/x "$head"
  git config --unset branch.feat/x.coordMergeWhen; git -C "$path" checkout -q feat/x; git branch -m feat/x feat/new
  rm "$FAKE/pulls"; pull open feat/new 7 "$head"; exits 1 "$may_merge" feat/new "$head"; has "no   the user wrote to it at "
  git -C "$path" checkout -q --detach; exits 1 "$may_merge" feat/new "$head"; has "no   the user wrote to it at "  # as in a rebase
  "$topic" feat/new merge "merge it" >/dev/null; passes "$may_merge" feat/new "$head"
}

# It's back on its first one, and pushed both.
a_word_to_a_lead_is_about_all_the_branches_it_had() {
  ready; local turns="$repo/.git/worktrees/feat-x/turns" file; mkdir -p "$turns"; git config branch.feat/part-two.coordReviewed "$head"; git config branch.feat/part-two.coordChecked "$head"
  git -C "$path" checkout -q -b feat/part-two; git -C "$path" checkout -q feat/x; rm "$FAKE/pulls"; pull open feat/part-two 8 "$head"
  for file in '{"version": 1, "role": "lead", "user_wrote": 90, "ordered": 50}' '{"version": 1, "ro'; do
    printf %s "$file" >"$turns/feat-x.json"; exits 1 "$may_merge" feat/part-two "$head"; has "no   "; has "the user wrote to "; lacks "yes "
  done
}

# One that is only on GitHub is in the branches on top of it, whose leads have nothing to do with it.
a_word_to_the_lead_on_top_is_an_if() {
  ready; git worktree add -q -b feat/y "$T/worktrees/feat-y" feat/x; git -C "$path" checkout -q --detach; git branch -q -D feat/x
  mkdir -p "$repo/.git/worktrees/feat-y/turns"; echo '{"version": 1, "role": "lead", "user_wrote": 90, "ordered": 50}' >"$repo/.git/worktrees/feat-y/turns/feat-y.json"
  run "$may_merge" feat/x "$head"; has "if   that isn't about this topic: feat-y has feat/y, and the user wrote to it at "; lacks "no   the user wrote"
  # Its own lead still counts, though nothing here has that branch any more.
  mkdir -p "$repo/.git/worktrees/feat-x/turns"; echo '{' >"$repo/.git/worktrees/feat-x/turns/feat-x.json"; exits 1 "$may_merge" feat/x "$head"; has "no   nobody knows whether the user wrote to feat-x"
}

what_cant_be_read_is_no_yes() {
  ready; local turns="$repo/.git/worktrees/feat-x/turns" broken; mkdir -p "$turns"
  for broken in '{"version": 1, "role": "lead", "user_wro' '' '{"version": 1, "role": "lead", "user_wrote": "now", "ordered": 5}' '{"version": 2}' '[]'; do
    git config --unset branch.feat/x.coordMergeWhen; printf %s "$broken" >"$turns/feat-x.json"
    refused "nobody knows whether the user wrote to feat-x"; "$topic" feat/x merge "merge it" >/dev/null; passes "$may_merge" feat/x "$head"
  done
}

# As feat/in-general: only the general session itself is never the lead of something.
a_lead_with_general_in_its_name_is_one_too() {
  ready; git branch -m feat/x feat/in-general; rm "$FAKE/pulls"; pull open feat/in-general 7 "$head"; workspace w1 "$path" feat-in-general; ( cd "$path" && agent w1 feat-in-general idle ) || exit 1
  passes "$may_merge" feat/in-general "$head"; has "if   the user hasn't written to feat-in-general since you did"
}

a_lead_without_that_hook_is_an_if() {
  ready; workspace w1 "$path" feat-x; ( cd "$path" && agent w1 feat-x idle ) || exit 1
  passes "$may_merge" feat/x "$head"; has "if   the user hasn't written to feat-x since you did"; has "wait-agent.sh feat-x --now"
  # Wherever its shell is, even if nothing says which worktree is its own.
  ( mkdir "$T/other"; cd "$T/other" && git init -q && : >"$FAKE/agents" && agent w1 feat-x idle ) || exit 1; passes "$may_merge" feat/x "$head"; has "written to feat-x since you did"
  mv "$FAKE/workspaces" "$T/spaces"; passes "$may_merge" feat/x "$head"; has "written to feat-x since you did"; mv "$T/spaces" "$FAKE/workspaces"
  # Whatever its branch is called now. Not one that has nothing to do with this.
  worktree feat/y; workspace w2 "$path" feat-y; ( cd "$path" && agent w2 feat-y idle ) || exit 1
  git branch -m feat/x feat/new; rm "$FAKE/pulls"; pull open feat/new 7 "$head"; passes "$may_merge" feat/new "$head"; has "written to feat-x since you did"; lacks feat-y
  # Nor whatever it is called itself, or if it has no name.
  : >"$FAKE/agents"; agent w1 other idle; passes "$may_merge" feat/new "$head"; has "written to other since you did"
  jq -c '.name = null' "$FAKE/agents" >"$T/n"; cp "$T/n" "$FAKE/agents"; passes "$may_merge" feat/new "$head"; has "the agent in pane w1 since you did"
  # With the lead's own hook there, another agent in its worktree is none.
  mkdir -p "$repo/.git/worktrees/feat-x/turns"; jq -nc --argjson pid $$ '{version: 1, role: "lead", pid: $pid}' >"$repo/.git/worktrees/feat-x/turns/feat-x.json"
  passes "$may_merge" feat/new "$head"; lacks "if   the user hasn't written"
  # Its number is another process's after a reboot, and herdr brought it back without the hook.
  jq -nc --argjson pid $$ '{version: 1, role: "lead", pid: $pid, pid_began: "earlier"}' >"$repo/.git/worktrees/feat-x/turns/feat-x.json"
  passes "$may_merge" feat/new "$head"; has "if   the user hasn't written"
  # Without an answer of herdr, nobody knows.
  mkdir "$T/bin"; printf '#!/bin/sh\nexit 1\n' >"$T/bin/herdr"; chmod +x "$T/bin/herdr"; PATH="$T/bin:$PATH" passes "$may_merge" feat/new "$head"; has "if   the user hasn't written to the lead of this topic"
}

# bin/guard.sh lets only a commit through that has this mark.
a_yes_leaves_a_mark_and_a_no_takes_it_off() {
  ready; local mark="$HOME/.config/heel/state/may-merge/$head"
  passes "$may_merge" feat/x "$head"; [[ -e $mark ]] || fail "no mark"
  git config branch.feat/x.coordHold true; refused "on hold"; [[ ! -e $mark ]] || fail "the mark is still there"
  # Also one that comes before it has looked at all.
  git config --unset branch.feat/x.coordHold; passes "$may_merge" feat/x "$head"; [[ -e $mark ]] || fail "no mark"
  rm "$FAKE/pulls"; refused "no open pull request"; [[ ! -e $mark ]] || fail "the mark is still there without a pull request"
  # Also that of the commit which would be merged, if another one is asked about.
  pull open feat/x 7 "$head"; passes "$may_merge" feat/x "$head"; [[ -e $mark ]] || fail "no mark"
  exits 1 "$may_merge" feat/x main; has "no   pull request #7 is at ${head:0:7}"; [[ ! -e $mark ]] || fail "the mark is still there after a no about another commit"
}

# waits <file of a review>: whether git still has to take its verdict. The file of a check stays after that.
waits() { [[ $(jq -r .said "$1" 2>/dev/null || true) == [of]* ]]; }

# What it says counts once git has it. Something can keep git's settings locked when the reviewer ends.
no_while_a_verdict_isnt_kept_yet() {
  ready; local reviews="$HOME/.config/heel/state/reviews"; mkdir -p "$reviews"
  # verdict <branch> <verdict> [<since when> [<id>]]
  verdict() {
    jq -nc --arg repo "$repo/.git" --arg head "$head" --arg branch "$1" --arg said "$2" --arg at "${3:-0}" \
      '{kind: "check", repo: $repo, branch: $branch, commit: $head, pane: "", by: "", at: ($at | tonumber * 1000), said: $said}' >"$reviews/${4:-1-1}.json"
  }
  verdict feat/x fix; : >"$repo/.git/config.lock"; refused "a review of feat/x has ended, and git can't write its verdict down"
  # That of another topic is no matter here.
  verdict feat/y fix; passes "$may_merge" feat/x "$head"
  # Once git can, it counts at once.
  verdict feat/x fix; rm "$repo/.git/config.lock"; refused "no final check has passed ${head:0:7}: "; ! waits "$reviews/1-1.json" || fail "it still waits"
  verdict feat/x ok 5; passes "$may_merge" feat/x "$head"
  # Two of the same commit: the later one counts, whichever has the first id.
  verdict feat/x ok 6 1-2; verdict feat/x fix 7 1-1; refused "no final check has passed"
  verdict feat/x ok 8 1-2; verdict feat/x fix 7 1-1; passes "$may_merge" feat/x "$head"
  verdict feat/x fix 9 1-2; verdict feat/x ok 10 1-1; passes "$may_merge" feat/x "$head"
  verdict feat/x fix 12 1-2; verdict feat/x ok 11 1-1; refused "no final check has passed"
  verdict feat/x ok 13; passes "$may_merge" feat/x "$head"
  # Also under the name that the branch has here now.
  git branch -m feat/x feat/y; verdict feat/y fix 14; : >"$repo/.git/config.lock"; refused "a review of feat/x has ended, and git can't write its verdict down"
}

# With the scripts themselves: git couldn't take the ok, and then it could take the no of the next check.
an_ok_that_waited_doesnt_undo_a_later_no() {
  ready; local review="$root/skills/heel-review/review.sh" lock="$repo/.git/config.lock" id first
  git push -q origin feat/x; git config --unset branch.feat/x.coordChecked
  begins() { passes env CLAUDE_PID=$$ "$review" check feat/x; id=$(sed -n 's/^Review \([0-9-]*\):.*/\1/p' <<<"$out"); }
  begins; first=$id; : >"$lock"; exits 1 "$review" "done" "$first" ok; has "the verdict isn't kept yet"; rm "$lock"
  begins; passes "$review" "done" "$id" fix; ! waits "$HOME/.config/heel/state/reviews/$first.json" || fail "the first still waits"
  refused "no final check has passed ${head:0:7}: "; equals "$(git config --get branch.feat/x.coordSentBack)" "$head"
}

# Its process is killed, or git fails, at any of the settings that it reads or writes. The next one that looks ends it.
a_verdict_that_was_cut_off_still_counts() {
  ready; local review="$root/skills/heel-review/review.sh" real id said name how mark other; real=$(command -v git); mkdir -p "$T/bin"; git push -q origin feat/x
  # shellcheck disable=SC2016  # for the git that it writes
  printf '#!/usr/bin/env bash\nif [[ "$*" == *" $AT" || "$*" == *" $AT "* ]]; then if [[ "$*" == *" --get "* ]]; then echo >>"$READ"; [[ $HOW != unread && $HOW != "unread $(wc -l <"$READ" | tr -d " ")" ]] || exit 128; elif [[ $HOW == killed ]]; then kill -9 $PPID; exit 9; fi; fi\nexec "%s" "$@"\n' "$real" >"$T/bin/git"
  chmod +x "$T/bin/git"; export READ="$T/looks"
  AT=branch.feat/x.coordSentBack HOW=unread PATH="$T/bin:$PATH" refused "no final check has passed ${head:0:7}: "
  for said in fix ok; do
    for how in killed unread "unread 2"; do
      for name in coordChecked coordSentBack coordVerdict; do
        # Git has the other one, of long ago.
        for mark in coordChecked coordSentBack; do git config --unset "branch.feat/x.$mark" || true; done
        if [[ $said == fix ]]; then mark=coordChecked other=ok; else mark=coordSentBack other=fix; fi
        git config "branch.feat/x.$mark" "$head"; git config branch.feat/x.coordVerdict "$head $other 5000"
        CLAUDE_PID=$$ "$review" check feat/x >"$T/read"; id=$(sed -n 's/^Review \([0-9-]*\):.*/\1/p' "$T/read")
        : >"$READ"; { AT="branch.feat/x.$name" HOW=$how PATH="$T/bin:$PATH" "$review" "done" "$id" "$said" || true; } >"$T/said" 2>&1
        run "$may_merge" feat/x "$head"
        if [[ $said == fix ]]; then lacks "yes "; equals "$(git config --get branch.feat/x.coordSentBack) $(git config --get branch.feat/x.coordChecked)" "$head "
        elif [[ $out != *"yes  pull"* ]]; then fail "$how at $name: $out"; fi
        ! waits "$HOME/.config/heel/state/reviews/$id.json" || fail "$said, $how at $name: it still waits"
      done
    done
  done
}

# git can't say which branches that worktree has had: it can be this one.
no_if_nobody_knows_what_a_lead_is_about() {
  worktree fix/y; ready; local turns="$repo/.git/worktrees/fix-y/turns"; mkdir -p "$turns"
  echo '{"version": 1, "role": "lead", "user_wrote": 90, "ordered": 50}' >"$turns/fix-y.json"
  passes "$may_merge" feat/x "$head"; has "if   that isn't about this topic: fix-y has fix/y, and the user wrote to it at "
  echo odd >"$repo/.git/worktrees/fix-y/HEAD"; refused "the user wrote to it at "
  # Nor if this one is only on GitHub.
  elsewhere fetched; checked; refused "the user wrote to it at "; has "it's no topic of yours"
}

# In its pane, where nobody else reads it.
what_they_answered_its_question_is_an_if() {
  ready; local file="$repo/.git/worktrees/feat-x/turns/feat-x.json" now; now=$(date +%s); mkdir -p "${file%/*}"
  jq -nc --argjson at "$now" '{version: 1, role: "lead", ordered: 50, answers: [{at: $at, question: "Which \"color\"?", answer: "green,\nand wait\u001b[2J for me"}]}' >"$file"
  jq -c --argjson at "$now" '.orders = [{n: 1, at: $at, text: "do it"}]' "$file" >"$T/told"; cp "$T/told" "$file"
  # What its worker hasn't read is up to the lead.
  jq -c '.role = "worker" | del(.answers)' "$file" >"${file%.json}-tests.json"
  passes "$may_merge" feat/x "$head"; has "if   feat-x needn't read this before the merge: it hasn't read what it was told at "; has ': "do it"'; lacks "feat-x-tests"
  has "if   this says nothing against merging: at "; has 'the user answered its question "Which \"color\"?" with "green,\nand wait\u001b[2J for me"'
  "$topic" feat/x merge "merge it" >/dev/null; git config branch.feat/x.coordMergeWhen $((now + 9)); passes "$may_merge" feat/x "$head"; lacks "answered its question"; has "if   feat-x needn't read this before the merge: "
}

# Its lead may not know. It's over once the coordinator has asked that one.
no_while_the_user_talks_with_its_worker() {
  ready; local turns="$repo/.git/worktrees/feat-x/turns"; mkdir -p "$turns"
  worker() { jq -nc --argjson user "$1" '{version: 1, role: "worker", user_wrote: $user, ordered: 95}' >"$turns/feat-x-tests.json"; }
  lead_ordered() { jq -nc --argjson at "$1" '{version: 1, role: "lead", ordered: $at}' >"$turns/feat-x.json"; }
  worker 90; refused "the user wrote to feat-x-tests, a worker of feat-x, at "; lead_ordered 50; refused "the user wrote to feat-x-tests"
  lead_ordered 92; passes "$may_merge" feat/x "$head"
  echo '{' >"$turns/feat-x-tests.json"; refused "nobody knows whether the user wrote to feat-x-tests"
  lead_ordered "$(($(date +%s) + 9))"; passes "$may_merge" feat/x "$head"
  worker 90; lead_ordered 50; "$topic" feat/x merge "merge it" >/dev/null; passes "$may_merge" feat/x "$head"
}

# Its hook couldn't write something down, just as this looks: whatever it has read by then, it never says yes.
no_if_that_becomes_unknown_while_it_looks() {
  ready; local turns="$repo/.git/worktrees/feat-x/turns" real i; mkdir -p "$turns" "$T/bin"; real=$(command -v git)
  echo '{"version": 1, "role": "lead", "user_wrote": 90, "ordered": 50}' >"$turns/feat-x.json"
  # The mark comes with the first command of git's that it runs, or the second and so on: those are between its looks at that file.
  # shellcheck disable=SC2016  # for the git that it writes
  printf '#!/usr/bin/env bash\necho >>"%s"; (( $(wc -l <"%s") != LOOK )) || : >"%s"\nexec "%s" "$@"\n' \
    "$T/looks" "$T/looks" "$turns/feat-x.json.unknown.a" "$real" >"$T/bin/git"; chmod +x "$T/bin/git"
  for (( i = 1; i < 100; i++ )); do
    LOOK=$i PATH="$T/bin:$PATH" exits 1 "$may_merge" feat/x "$head"; lacks "yes "; [[ $out == *"the user wrote to it at "* || $out == *"nobody knows whether the user wrote to feat-x"* ]] || fail "$i: $out"
    [[ -e $turns/feat-x.json.unknown.a ]] || break; rm "$turns/feat-x.json.unknown.a" "$T/looks"
  done
  (( i > 10 && i < 100 )) || fail "it ran git $i times"
}

# While GitHub is asked, its final check ends with something else: before, between or after what this has read of it by then.
no_if_a_reviewer_finds_something_while_it_looks() {
  ready; local review="$root/skills/heel-review/review.sh" mark="$HOME/.config/heel/state/may-merge/$head" i; mkdir -p "$T/bin"; git push -q origin feat/x
  # shellcheck disable=SC2016  # for the gh that it writes
  printf '#!/usr/bin/env bash\necho >>"%s"; (( $(wc -l <"%s") != LOOK )) || "%s" "done" "$(<"%s")" fix >/dev/null 2>&1\nexec "%s" "$@"\n' \
    "$T/looks" "$T/looks" "$review" "$T/id" "$(command -v gh)" >"$T/bin/gh"; chmod +x "$T/bin/gh"
  for (( i = 1; i < 20; i++ )); do
    git config --unset branch.feat/x.coordSentBack || true; checked; : >"$T/looks"
    CLAUDE_PID=$$ "$review" check feat/x | sed -n 's/^Review \([0-9-]*\):.*/\1/p' >"$T/id"
    LOOK=$i PATH="$T/bin:$PATH" run "$may_merge" feat/x "$head"
    (( $(wc -l <"$T/looks") >= i )) || break
    lacks "yes "; has "no   no final check has passed ${head:0:7}: "; [[ ! -e $mark ]] || fail "$i: a merge still gets through"
  done
  has "yes "; (( i > 2 && i < 20 )) || fail "it asked GitHub $i times"
}

# By hand, without git worktree remove.
a_worktree_folder_that_is_gone_is_no_error() {
  ready; local turns="$repo/.git/worktrees/feat-x/turns"; mkdir -p "$turns"; echo '{"version": 1, "role": "lead", "user_wrote": 90, "ordered": 50}' >"$turns/feat-x.json"
  rm -rf "$path"; refused "the user wrote to it at "; lacks "No such file"
}

no_as_long_as_its_a_draft() {
  ready; jq -c '.isDraft = true' "$FAKE/pulls" >"$T/pulls"; mv "$T/pulls" "$FAKE/pulls"; refused "pull request #7 is"; has "draft"
}

# Anybody can open one from a fork, with a branch of the same name.
one_from_a_fork_beside_its_own_is_no_matter() {
  ready; mv "$FAKE/pulls" "$T/own"; pull open feat/x 9 "$(git rev-parse main)"; jq -c '.isCrossRepository = true' "$FAKE/pulls" | cat - "$T/own" >"$T/pulls"
  mv "$T/pulls" "$FAKE/pulls"; passes "$may_merge" feat/x "$head"; has "yes  pull request #7,"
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

# On a branch under try/ a run ends as a success, whatever has failed in it.
a_try_of_the_commit_is_no_run_of_its_own() {
  local name
  ready; rm "$T/runs"; run_of checks completed success 5; cp "$FAKE/runs" "$T/all"
  jq -c 'map(.headBranch = "try/1a2b3c4-1766990000")' "$T/all" >"$FAKE/runs"; refused "CI hasn't run on feat/x at ${head:0:7}, only on a try of it"; lacks "earlier name"
  # Beside those of an earlier name only that counts, and a topic can have a name like that.
  jq -c '. + [.[0] + {headBranch: "feat/old", conclusion: "failure"}]' "$FAKE/runs" >"$T/both"; cp "$T/both" "$FAKE/runs"; refused "CI isn't green: checks is failure, on feat/old"; lacks "try/"
  jq -c 'map(.headBranch = "try/mine")' "$T/all" >"$FAKE/runs"; refused "CI hasn't run on feat/x at ${head:0:7}, only on a try of it"; lacks "earlier name"
  # Not even its own, if it's called that.
  git branch -m feat/x try/new-colors; jq -c '.branch = "try/new-colors"' "$FAKE/pulls" >"$T/pulls"; cp "$T/pulls" "$FAKE/pulls"
  for name in try/new-colors feat/old; do
    jq -c --arg name "$name" 'map(.headBranch = $name)' "$T/all" >"$FAKE/runs"
    run "$may_merge" try/new-colors "$head"; [[ $status != 0 ]] || fail "yes, with runs of $name"; has "CI says nothing on a branch called try/"; has "Give try/new-colors another name"
  done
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
check one_that_was_set_back_is_reviewed_again
check a_review_of_the_one_on_top_isnt_its_own
check no_while_the_user_talks_with_its_lead
check what_they_answered_its_question_is_an_if
check no_while_the_user_talks_with_its_worker
check no_if_that_becomes_unknown_while_it_looks
check no_if_a_reviewer_finds_something_while_it_looks
check a_worktree_folder_that_is_gone_is_no_error
check their_word_ends_it_whatever_the_lead_has_checked_out
check a_word_to_a_lead_is_about_all_the_branches_it_had
check a_word_to_the_lead_on_top_is_an_if
check what_cant_be_read_is_no_yes
check a_lead_without_that_hook_is_an_if
check a_lead_with_general_in_its_name_is_one_too
check a_yes_leaves_a_mark_and_a_no_takes_it_off
check no_while_a_verdict_isnt_kept_yet
check an_ok_that_waited_doesnt_undo_a_later_no
check a_verdict_that_was_cut_off_still_counts
check no_if_nobody_knows_what_a_lead_is_about
check no_as_long_as_its_a_draft
check one_from_a_fork_beside_its_own_is_no_matter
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
check a_try_of_the_commit_is_no_run_of_its_own
check no_when_github_cant_say
check leaves_to_the_coordinator_what_only_it_knows
check a_shared_line_never_lets_the_coordinator_merge
check wrong_calls_are_refused
finish
