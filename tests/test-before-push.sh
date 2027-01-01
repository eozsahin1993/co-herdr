#!/usr/bin/env bash
# What goes out only after its quick checks: tests/before-push.sh, its hook, and what tests/touched.py picks.
# shellcheck disable=SC2016  # for the scripts that it writes
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# made_up: a repository with the real tools, four scripts and a test for each, on feat/x. The panes' program is a stand-in.
made_up() {
  made="$T/made"
  git init -q "$made"; cd "$made" || exit 1; git symbolic-ref HEAD refs/heads/main
  mkdir -p tests dashboard/src bin tools; script tools/run.sh "exec \"$root/tools/run.sh\" \"\$@\""
  cp "$root"/tests/{run.sh,lib.sh,touched.py,before-push.sh,try.sh} tests/
  echo 'program="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/bin/none"' >dashboard/binary.sh
  script dashboard/fetch.sh 'mkdir -p dashboard/bin; printf "#!/bin/sh\n" >dashboard/bin/none; chmod +x dashboard/bin/none'
  script tests/stand-in.sh 'echo /bin/ls'
  printf '/dashboard/bin/\n/dashboard/target/\n' >.gitignore
  script bin/apple.sh 'echo from apple'; script bin/pear.sh '"$(dirname "$0")/apple.sh"'; script bin/plum.sh 'echo from plum'
  a_test apple '[[ $("$root/bin/apple.sh") == *apple ]] || fail "apple is wrong"'
  a_test plum '[[ $("$root/bin/plum.sh") == *plum ]] || fail "plum is wrong"'
  a_test all '! grep forbidden "$root"/bin/* || fail "a forbidden word"'
  save first; git remote add origin "$T/other.git"; git init -q --bare "$T/other.git"; git push -q origin main
  git checkout -q -b feat/x
  passes tests/before-push.sh --install; equals "$out" ""
  export CLAUDECODE=1
}
script() { printf '#!/usr/bin/env bash\n%s\n' "$2" >"$1"; chmod +x "$1"; }
a_test() { printf '#!/usr/bin/env bash\n# shellcheck source=tests/lib.sh\nsource "$(dirname "$0")/lib.sh"\nworks() {\n  %s\n}\ncheck works\nfinish\n' "$2" >"tests/test-$1.sh"; }
save() { git add -A; git commit -q -m "$1"; }
# there <branch> <commit, or nothing>: what is at the remote.
there() { equals "$(git ls-remote "$T/other.git" "refs/heads/$1" | cut -f1)" "$2"; }

one_that_fails_does_not_go_out() {
  made_up; script bin/apple.sh 'echo from a tree'; save "a mistake"
  exits 1 git push origin feat/x; there feat/x ""
  has "FAIL  apple: works"; has "apple is wrong"; has "Not pushed: $(git rev-parse --short=7 HEAD) failed its quick checks"; has "tests/before-push.sh"
  lacks "ok    "   # the one who reads this is told only what's wrong
  script bin/apple.sh 'echo from apple # again'; save fixed
  passes git push origin feat/x; there feat/x "$(git rev-parse HEAD)"; has "passed its quick checks, with main at"
}

# How tests/try.sh does that is in test-try.sh. Main and tags go out as they did.
all_checks_at_github_come_before_the_push() {
  made_up; script tests/try.sh 'echo "tried $(git log -1 --format=%s "$1") for $2"; [[ $(git log -1 --format=%s "$1") != bad ]]'; save good
  passes git push origin feat/x; has "tried good for origin"; there feat/x "$(git rev-parse HEAD)"
  script bin/apple.sh 'echo from apple # new'; save bad; exits 1 git push origin feat/x; there feat/x "$(git rev-parse HEAD~1)"
  has "Not pushed: $(git rev-parse --short=7 HEAD) has not passed all checks at GitHub"
  # A branch of a try is there to be checked. A mistake here ends it before.
  local name head; head=$(git rev-parse --short=7 HEAD)
  passes git push origin "$(tools/run.sh tried --commit HEAD):refs/heads/try/$head-1800000000"; lacks tried; passes git push origin HEAD:main; lacks tried
  # Nothing else goes out under such a name.
  for name in try/some "try/$head" "try/$head-1" "try/$head-1800000001/x" try/1234567-1800000000; do
    exits 1 git push origin "$(tools/run.sh tried --commit HEAD):refs/heads/$name"; has "Give $name another name"; there "$name" ""
  done
  exits 1 git push origin "HEAD:refs/heads/try/$(git rev-parse --short=7 HEAD~1)-1800000000"; has "another name"
  passes git push origin --delete "try/$head-1800000000"
  script bin/apple.sh 'echo from a tree'; save worse; exits 1 git push origin feat/x; lacks tried
}

# Over https git would push it, as it looks the name up again after the hook.
a_commit_made_meanwhile_does_not_go_out() {
  made_up; script tests/try.sh 'git commit -q --allow-empty -m meanwhile'; save good
  local good; good=$(git rev-parse HEAD)
  exits 1 git push origin feat/x; has "Not pushed: ${good:0:7} was checked, but feat/x is at $(git rev-parse --short=7 HEAD) by now"; there feat/x ""
  # Not by a name that moves, it's as good as ever.
  passes git push origin "$good:refs/heads/feat/x"; there feat/x "$good"
}

the_commit_counts_and_not_the_folder() {
  made_up; script bin/apple.sh 'echo from a tree'; save "a mistake"
  script bin/apple.sh 'echo from apple'; exits 1 git push origin feat/x; has "FAIL  apple: works"
  save fixed; script bin/apple.sh 'echo from a tree'; echo forbidden >bin/not-added.sh
  mkdir -p docs/deep; cd docs/deep || exit 1; passes git push origin feat/x   # from any folder
  there feat/x "$(git rev-parse HEAD)"
  # Another branch than the one that's checked out.
  git branch -q feat/y main; passes git push origin feat/y; there feat/y "$(git rev-parse main)"
}

it_is_checked_with_main_merged_in() {
  made_up; script bin/new.sh 'echo strange'; save "fine alone"
  git worktree add -q "$T/main" main; (cd "$T/main" && a_test all '! grep strange "$root"/bin/* || fail "a strange word"' && save "main forbids it" && git push --no-verify -q origin main) || fail "main"
  exits 1 git push origin feat/x; has "a strange word"
  script bin/new.sh 'echo known'; save fixed; passes git push origin feat/x
  (cd "$T/main" && script bin/plum.sh 'echo from plum # main' && save "main's" && git push --no-verify -q origin main) || fail "main"
  script bin/plum.sh 'echo from plum # mine'; save mine
  exits 1 git push origin feat/x; has "can't be merged into $(git rev-parse --short=7 HEAD), because of bin/plum.sh"
}

one_that_has_passed_is_not_checked_again() {
  made_up; script bin/apple.sh 'echo from apple # new'; save one
  passes tests/before-push.sh; lacks already
  passes git push origin feat/x; has "$(git rev-parse --short=7 HEAD) has passed its quick checks already"
  script bin/apple.sh 'echo from a tree'; save two; exits 1 tests/before-push.sh; exits 1 tests/before-push.sh
}

only_claudes_pushes_of_branches_are_held() {
  made_up; script bin/apple.sh 'echo from a tree'; save "a mistake"
  git tag v1; passes git push origin v1
  unset CLAUDECODE; passes git push origin feat/x; there feat/x "$(git rev-parse HEAD)"   # in a terminal
  export CLAUDECODE=1; passes git push origin --delete feat/x; there feat/x ""
  # A commit from before there was such a script, in the same clone.
  git rm -q --cached tests/before-push.sh; rm tests/before-push.sh; git commit -qm "an older one"; passes git push origin feat/x
}

it_is_there_in_every_worktree_and_leaves_other_hooks_alone() {
  local hook command
  made_up; hook=.git/hooks/pre-push
  git worktree add -q -b feat/y "$T/other" main; cd "$T/other" || exit 1
  script bin/apple.sh 'echo from a tree'; save "a mistake"; exits 1 git push origin feat/y; has "FAIL  apple: works"
  cd "$made" || exit 1
  # As .claude/settings.json has it. It sets nothing that would hold for other repos.
  command=$(jq -r '.hooks.SessionStart[0].hooks[0].command' "$root/.claude/settings.json")
  equals "$(jq -c 'keys' "$root/.claude/settings.json")" '["hooks"]'
  rm "$hook"; CLAUDE_PROJECT_DIR=$made passes sh -c "$command"; [[ -x $hook ]] || fail "no hook"
  equals "$(git config --get core.hooksPath)" ""
  echo "echo mine" >"$hook"; passes tests/before-push.sh --install; has "run tests/before-push.sh before each push"; equals "$(cat "$hook")" "echo mine"
  rm "$hook"; git config core.hooksPath "$T/theirs"; passes tests/before-push.sh --install; has "before each push"
  [[ ! -e $hook && ! -e $T/theirs ]] || fail "a hook was written"
}

the_nearest_checks_come_first() {
  made_up; script bin/apple.sh 'echo from apple # new'; save one
  passes tests/touched.py main main; equals "$out" $'all:works 0\napple:works 1'
  # What was there before the last push has had its turn, and what came from main too.
  script bin/plum.sh 'echo from plum # new'; save two; passes tests/touched.py HEAD~1 main; equals "$out" $'all:works 0\nplum:works 1'
  passes tests/touched.py main HEAD~1; equals "$out" $'all:works 0\nplum:works 1'
  echo "apple and plum" >README.md; save docs; passes tests/touched.py HEAD~1 main; equals "$out" "all:works 0"
  mkdir -p dashboard/src; echo "fn apple() {}" >dashboard/src/main.rs; save rust; passes tests/touched.py HEAD~1 main; has $'rust\nall:works 0'
}

# One that is written in a way that touched.py can't read would never run before a push.
it_knows_every_check() {
  local file
  cd "$root" || exit 1
  python3 - >"$T/known" <<'EOF' || fail "touched.py broke"
import contextlib, io, runpy, sys
sys.argv = ["touched.py", "HEAD", "HEAD"]
with contextlib.redirect_stdout(io.StringIO()):
    checks = runpy.run_path("tests/touched.py")["checks"]
print("\n".join(sorted(checks)))
EOF
  # As bash reads them, with a `check` that only says its name.
  for file in tests/test-*.sh; do
    bash -c 'file=$1; shift; suite=${file#tests/test-}; suite=${suite%.sh} root=$PWD T=/nowhere FAKE=/nowhere
      source() { [[ $1 == */lib.sh ]] || builtin source "$@"; }
      check() { echo "$suite:$1"; }; finish() { exit; }; . "$PWD/$file"' "$PWD/$file" "$file" 2>/dev/null
  done | LC_ALL=C sort >"$T/all"
  equals "$(LC_ALL=C sort "$T/known" | diff - "$T/all")" ""
}

# git does that by itself where a branch is merged by its path.
a_message_names_no_home_folder() {
  made_up; script bin/apple.sh 'echo from apple # new'; git add -A
  git commit -qm "Merge branch 'feat/y' of $HOME/worktrees/feat-y into feat/x"; script bin/pear.sh 'echo from pear'; save "more of it"
  exits 1 git push origin feat/x; there feat/x ""; has "these messages name your home folder"; has "$(git rev-parse --short HEAD~1) Merge branch 'feat/y'"; lacks "more of it"
  git reset -q --soft main; git commit -qm $'the same\n\nIt was in ~/worktrees before.'; passes git push origin feat/x; there feat/x "$(git rev-parse HEAD)"
}

# Such as those that a lead shows in a pull request. They have no history with main, whose files they don't have either.
pictures_go_out_as_they_are() {
  local first
  made_up; first=$(git commit-tree "$(git rev-parse 'HEAD^{tree}')" -m pictures)
  passes git push origin "$first:refs/heads/screenshots"; there screenshots "$first"; has "like a branch of pictures"
  first=$(git commit-tree "$(git rev-parse 'HEAD^{tree}')" -p "$first" -m more)
  passes git push origin "$first:refs/heads/screenshots"; there screenshots "$first"
  git checkout -q --orphan alone; git rm -rqf .; echo one >picture; save alone; passes git push origin alone
}

the_remote_can_have_any_name() {
  made_up; git remote rename origin github 2>/dev/null
  script bin/apple.sh 'echo from a tree'; save "a mistake"; exits 1 git push github feat/x; has "FAIL  apple: works"
  script bin/apple.sh 'echo from apple # new'; save fixed; passes git push github feat/x; there feat/x "$(git rev-parse HEAD)"
  git update-ref -d refs/remotes/github/main; git config --unset-all remote.github.fetch
  script bin/apple.sh 'echo from apple # newer'; save three; passes git push github feat/x; has "no remote here has a main"
}

# A busy machine holds no push up. But what has failed by then has failed.
what_takes_too_long_is_left_to_ci_and_named() {
  local pid
  # One of them lets nobody look into its folder at that moment.
  made_up; a_test apple "echo \$\$ >'$T/runs'; left=\$(mktemp -d \"\$TMPDIR/left.XXXXXX\"); echo \"\$left\" >'$T/made-there'; mkdir -p \"\$left/none/in\"; chmod 000 \"\$left/none\"; sleep 60"; a_test plum "sleep 0"; save "a slow one"
  export HEEL_LIMIT=6; passes git push origin feat/x; there feat/x "$(git rev-parse HEAD)"
  [[ -s $T/made-there && ! -e $(<"$T/made-there") ]] || fail "a folder of a test that was ended is left" "$(<"$T/made-there")"
  has "note  not finished in the time, and left to GitHub: apple:works"; has "1 of the 2 checks that go with the change"
  read -r pid <"$T/runs"; ! kill -0 "$pid" 2>/dev/null || fail "the check goes on"
  lacks "already"; passes tests/before-push.sh; lacks "already"   # so it's still not taken for passed
  a_test plum "fail 'plum is broken'"; save broken; exits 1 git push origin feat/x; has "FAIL  plum: works"; lacks "FAIL  apple"
}

# As on a machine that's too busy just then.
what_fails_once_gets_a_second_try() {
  made_up; a_test apple "echo x >>'$T/tries'; (( \$(wc -l <'$T/tries') > 1 )) || fail 'too slow'"; save "a slow one"
  passes git push origin feat/x; has "passed only at the second try: apple:works"; equals "$(wc -l <"$T/tries" | tr -d ' ')" 2
  a_test apple "echo x >>'$T/tries'; fail 'broken'"; save broken
  exits 1 git push origin feat/x; has "FAIL  apple: works"; equals "$(wc -l <"$T/tries" | tr -d ' ')" 4
}

# It did fail, and nothing says that it can pass.
a_second_try_without_time_is_no_pass() {
  made_up; a_test apple "echo x >>'$T/tries'; (( \$(wc -l <'$T/tries') % 2 == 0 )) || fail 'too slow'; sleep 60"; save "slower still"
  export HEEL_LIMIT=5
  exits 1 git push origin feat/x; has "FAIL  apple: works"; has "note  the second try had no time for apple:works"; lacks "passed its"; there feat/x ""
}

# As cleanup.sh --later does, which waits for its lead with herdr.
a_process_in_a_group_of_its_own_ends_too() {
  local pid child
  made_up; script bin/later.sh 'sleep 60 & echo "$$ $!" >"$1"; wait'
  a_test apple "set -m; nohup \"\$root/bin/later.sh\" '$T/runs' >/dev/null 2>&1 & until [[ -s '$T/runs' ]]; do sleep 0.1; done"; save "one that stays"
  passes git push origin feat/x; has "passed its quick checks"
  read -r pid child <"$T/runs"
  ! kill -0 "$pid" 2>/dev/null || fail "it goes on"
  ! kill -0 "$child" 2>/dev/null || fail "what it started goes on"
}

what_has_failed_counts_also_if_the_run_never_ends() {
  made_up; script tests/run.sh 'echo "FAIL  apple: works"; sleep 60'; save "a run that hangs"
  export HEEL_LIMIT=1; exits 1 git push origin feat/x; has "FAIL  apple: works"
  script tests/run.sh 'sleep 60'; save "another"; passes git push origin feat/x; has "left to GitHub: tests/run.sh itself"
}

after_a_while_none_begins() {
  made_up; script bin/apple.sh 'echo from a tree'; save "a mistake"
  export HEEL_SECONDS=0; passes git push origin feat/x; has "0 of the 2 checks that go with the change"
}

# A check that goes on in a folder that is gone would find the real gh.
stopped_it_leaves_nothing_running() {
  local push temp pid results own
  # Its own temp folder, and that of the run, which is where its slots are.
  made_up; a_test apple "echo \"\$\$ \$root \${HEEL_SLOTS%/*} \$T\" >'$T/runs'; sleep 60"; save "a slow one"
  tests/before-push.sh >/dev/null 2>&1 & push=$!
  for _ in {1..150}; do [[ ! -s $T/runs ]] || break; sleep 0.1; done
  read -r pid temp results own <"$T/runs" || fail "it never began"
  [[ -d $temp && -d $results && -d $own ]] || fail "$temp, $results or $own isn't there"
  kill -0 "$pid" || fail "it doesn't run"
  kill "$push"; ! wait "$push" || fail "it said that all is well"
  for _ in {1..50}; do kill -0 "$pid" 2>/dev/null || break; sleep 0.1; done
  ! kill -0 "$pid" 2>/dev/null || fail "the check goes on"
  for temp in "$temp" "$results" "$own"; do [[ ! -e $temp ]] || fail "$temp is left"; done
}

# stand_ins: for all that finds processes or ends them, so that no mistake in the script can reach a real one from here. The ones
# that ps knows are made up, and their numbers are higher than any system's.
stand_ins() {
  local tool
  export STANDS="$T/stand-ins"; mkdir "$STANDS"; export PATH="$STANDS:$PATH"
  cat >"$STANDS/processes" <<EOF
999999901 1 999999901 S /Applications/Browser --open https://example.com
999999902 999999901 999999901 S its child
999999903 1 999999903 S vi $T/x/notes
999999904 1 999999904 S vi $T/before-push.abc/notes
999999905 1 999999905 S vi $T/before-push.gonegone00/notes
999999906 1 999999906 S vi $T/before-push.linkedlink/notes
999999907 1 999999907 S bash $T/before-push.0123456789/repo/later.sh
999999908 999999907 999999907 S sleep 60
999999909 1 999999910 S one of the group
EOF
  script "$STANDS/ps" 'cat "$STANDS/processes"'
  for tool in kill pkill killall; do script "$STANDS/$tool" 'echo "${0##*/} $*" >>"$STANDS/ended"'; done
  # bash has a kill of its own, which only a function comes before.
  kill() { echo "kill $*" >>"$STANDS/ended"; }; pkill() { echo "pkill $*" >>"$STANDS/ended"; }; export -f kill pkill
  equals "$(bash -c 'type -t kill; type -t pkill; type -P ps')" $'function\nfunction\n'"$STANDS/ps"
}
none_ended() { [[ ! -e $STANDS/ended ]] || fail "it ended something, $1" "$(sort -u "$STANDS/ended")"; }

without_a_folder_it_stops_and_ends_nothing() {
  local how
  made_up; script bin/apple.sh 'echo from apple # again'; save change; stand_ins
  # A full disk, one that says nothing of it, and a folder that isn't its own.
  for how in 'echo "mktemp: No space left on device" >&2; exit 1' : 'echo "$HOME"'; do
    script "$STANDS/mktemp" "$how"
    run tests/before-push.sh; none_ended "with $how"; equals "$status" 1; has "mktemp -d gave no folder in "; lacks "passed its"
  done
  [[ -d $HOME ]] || fail "it deleted a folder that isn't its own"
  run git push origin feat/x; none_ended "at a push"; equals "$status" 1; has "mktemp -d gave no folder in "; there feat/x ""
  rm "$STANDS/mktemp"
  export TMPDIR="$T/nowhere"; run tests/before-push.sh; none_ended "without a TMPDIR"; equals "$status" 1; has "mktemp -d gave no folder in $T/nowhere"
}

# The same once more where they are ended, whatever the folder's name is by then.
nothing_is_ended_or_deleted_but_by_its_own_folder() {
  local parts name
  stand_ins; cd "$T" || exit 1
  mkdir x before-push.abc before-push.0123456789; ln -s x before-push.linkedlink
  parts=$(for name in its_own ours end_all clean_up; do sed -n "/^$name() {\$/,/^}\$/p" "$root/tests/before-push.sh"; done)
  # ends <temp>: what the script would end and delete with that. All of these are in this check's own folder, or nowhere.
  ends() (
    rm() { echo "rm $*" >>"$STANDS/ended"; }; sleep() { :; }
    eval "$parts"
    equals "$(type -t kill rm its_own ours end_all clean_up | sort | uniq -c | tr -d ' ')" 6function
    # shellcheck disable=SC2034  # for what was just read
    temp=$1 run=999999910
    clean_up
  )
  for name in "" x "$T/x" "$T/x/" "$T/before-push.abc" before-push.0123456789 "$T/before-push.0123456789/" "$T/before-push.gonegone00" "$T/before-push.linkedlink"; do
    ends "$name" || fail "with '$name'"; none_ended "with '$name'"
  done
  ends "$T/before-push.0123456789" || fail "with its own"
  equals "$(sed -n 's/^kill -TERM //p' "$STANDS/ended" | tr ' ' '\n' | sort | paste -sd ' ' -)" "999999907 999999908 999999909"
  equals "$(sed -n 's/^kill -KILL //p' "$STANDS/ended" | tr ' ' '\n' | sort -u | paste -sd ' ' -)" "999999907 999999908 999999909"
  equals "$(grep '^rm' "$STANDS/ended")" "rm -rf $T/before-push.0123456789"
}

check one_that_fails_does_not_go_out
check all_checks_at_github_come_before_the_push
check a_commit_made_meanwhile_does_not_go_out
check the_commit_counts_and_not_the_folder
check it_is_checked_with_main_merged_in
check one_that_has_passed_is_not_checked_again
check only_claudes_pushes_of_branches_are_held
check it_is_there_in_every_worktree_and_leaves_other_hooks_alone
check the_nearest_checks_come_first
check it_knows_every_check
check a_message_names_no_home_folder
check pictures_go_out_as_they_are
check the_remote_can_have_any_name
check what_takes_too_long_is_left_to_ci_and_named
check what_fails_once_gets_a_second_try
check a_second_try_without_time_is_no_pass
check a_process_in_a_group_of_its_own_ends_too
check what_has_failed_counts_also_if_the_run_never_ends
check after_a_while_none_begins
check stopped_it_leaves_nothing_running
check without_a_folder_it_stops_and_ends_nothing
check nothing_is_ended_or_deleted_but_by_its_own_folder
finish
