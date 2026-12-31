#!/usr/bin/env bash
# tests/run.sh and lib.sh's check, with test files made up here: in parts, as in CI, every check runs once, and nothing that
# goes wrong is lost. And that the made-up gh and herdr let no mistake through that the real ones would stop.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# made_up: the two of them in a folder of their own, with programs that need no building.
made_up() {
  made="$T/made"
  mkdir -p "$made/tests/fakes" "$made/dashboard" "$made/tools"
  cp "$root/tests/run.sh" "$root/tests/lib.sh" "$made/tests/"
  echo 'program=/bin/ls' >"$made/dashboard/binary.sh"
  printf '#!/bin/sh\necho /bin/ls\n' >"$made/tests/stand-in.sh"; chmod +x "$made/tests/stand-in.sh"
}
# test_file <name> <what each check does> <check>...
test_file() {
  local name=$1 does=$2 check; shift 2
  # shellcheck disable=SC2016
  { echo 'source "$(dirname "$0")/lib.sh"'
    for check in "$@"; do echo "$check() { echo \"$name $check\" >>'$T/ran'; $does; }"; done
    printf 'check %s\n' "$@" finish | sed 's/^check finish$/finish/'; } >"$made/tests/test-$name.sh"
}
ran() { sort "$T/ran"; : >"$T/ran"; }

in_parts_every_check_runs_once() {
  local all part parts
  made_up
  test_file one : a b c d e f g; test_file two : a; test_file three : a b c
  passes "$made/tests/run.sh" one two three; all=$(ran); equals "$(wc -l <<<"$all" | tr -d ' ')" 11
  for parts in 1 2 4 13; do
    for ((part = 0; part < parts; part++)); do passes "$made/tests/run.sh" --part "$part/$parts"; done
    equals "$(ran)" "$all"
  done
  # A new file, named nowhere.
  test_file new : x y
  for part in 0 1 2; do passes "$made/tests/run.sh" --part "$part/3"; done
  equals "$(ran)" "$(sort <<<"$all"$'\nnew x\nnew y')"
  for part in 3/3 4/3 1 x/2 ""; do exits 2 "$made/tests/run.sh" --part "$part"; done
}

# Though they are made only once for a whole run.
each_check_has_repos_of_its_own() {
  made_up
  # shellcheck disable=SC2016
  local looks_and_breaks='equals "$(git rev-list --count main) $(git ls-remote origin | cut -f2 | paste -sd, -)" "1 HEAD,refs/heads/main"
    equals "$(git remote get-url origin) $(git rev-parse origin/HEAD)" "$T/origin.git $(git -C "$T/origin.git" rev-parse main)"
    git commit -q --allow-empty -m more && git push -q origin main main:other && rm -rf .git/config "$T/origin.git/objects"'
  test_file one "$looks_and_breaks" a b c; test_file two "$looks_and_breaks" a
  HEEL_AT_ONCE=1 passes "$made/tests/run.sh" one two; equals "$(ran | wc -l | tr -d ' ')" 4
}

# The matrix gives each machine its own, and a failed one stops no other.
ci_runs_all_parts() {
  local workflow; workflow=$(cat "$root/.github/workflows/checks.yml")
  # shellcheck disable=SC2016
  [[ $workflow == *'tests/run.sh --part ${{ strategy.job-index }}/${{ strategy.job-total }}'* ]] || fail "not by the number of machines"
  [[ $workflow == *"fail-fast: false"* ]] || fail "a failure stops the others"
  [[ $workflow == *"tests/run.sh --lints"* ]] || fail "no lints"
}

a_failure_shows_in_its_own_part() {
  made_up
  test_file one : a b; test_file two 'fail "not two"' a
  exits 1 "$made/tests/run.sh" one two
  has "ok    one: a"; has "ok    one: b"; has "      not two"; has "FAIL  two: a"; has $'1 failed:\n  two: a'
  run "$made/tests/run.sh" --part 0/3; local first=$status
  run "$made/tests/run.sh" --part 1/3; local second=$status
  run "$made/tests/run.sh" --part 2/3; equals "$((first + second + status))" 1
}

# With stand-ins: a ShellCheck that finds each "echo badly", and a cargo that finds nothing.
# shellcheck disable=SC2016  # for the scripts it writes
a_finding_of_shellcheck_fails_the_lints() {
  made_up; mkdir "$made/bin" "$T/bin"; export PATH="$T/bin:$PATH"
  stand_in() { printf '#!/usr/bin/env bash\n%s\n' "$2" >"$1"; chmod +x "$1"; }
  stand_in "$made/tests/shellcheck.sh" 'echo "$PWD/tests/fakes/shellcheck"; echo "note  it is another version" >&2'
  stand_in "$made/tests/fakes/shellcheck" '! grep -s "echo badl[y]" "${!#}"'; stand_in "$T/bin/cargo" :
  echo "echo well" >"$made/bin/apple.sh"; echo "echo badly" >"$made/bin/plum.sh"
  exits 1 "$made/tests/run.sh" --lints; has "ok    shellcheck: bin/apple.sh"; has $'1 failed:\n  shellcheck: bin/plum.sh'; has "note  it is another version"
  echo "echo well" >"$made/bin/plum.sh"; passes "$made/tests/run.sh" --lints; has "ok    shellcheck: bin/plum.sh"
}

# As when memory runs out. The checks beside it are printed all the same.
one_that_is_killed_counts_as_failed() {
  made_up
  # shellcheck disable=SC2016
  test_file one 'sh -c "echo \$PPID" >"$T/me"; kill -9 "$(ps -o ppid= -p "$(cat "$T/me")" | tr -d " ")"' killed
  test_file two : a
  # Its place is free again for the next: with one alone, too.
  HEEL_AT_ONCE=1 exits 1 "$made/tests/run.sh" one two; has "ok    two: a"; has $'it was killed\nFAIL  one: killed'
  has $'1 failed:\n  one: killed'
}

a_file_that_breaks_counts_as_failed() {
  made_up
  test_file one : a; echo 'nonsense(' >"$made/tests/test-two.sh"
  exits 1 "$made/tests/run.sh" one two; has "ok    one: a"; has "FAIL  tests/test-two.sh: exited"
  exits 1 "$made/tests/run.sh" --part 0/2; has "FAIL  tests/test-two.sh: exited"
  exits 1 "$made/tests/run.sh" gone; has "there is no tests/test-gone.sh"
}

# Its checks run in the background, and only finish prints them.
a_file_that_ends_without_finish_counts_as_failed() {
  local end
  made_up
  test_file two : a
  for end in "" "exit 0"; do
    test_file one 'fail "not one"' a
    sed '$d' "$made/tests/test-one.sh" >"$T/one"; { cat "$T/one"; echo "$end"; } >"$made/tests/test-one.sh"
    exits 1 "$made/tests/run.sh" one two; has "FAIL  tests/test-one.sh: ended without finish"; has "ok    two: a"
    # Also when no check of it is in this part.
    exits 1 "$made/tests/run.sh" --part 0/9; exits 1 "$made/tests/run.sh" --part 8/9; has "tests/test-one.sh: ended without finish"
  done
  test_file one : a; passes "$made/tests/run.sh" one two
}

# Those of the slow test files about one script. Whoever reads the end of the output has to see it.
what_is_left_out_is_said() {
  local since
  made_up; cp "$root/tests/touched.py" "$made/tests/"; mkdir "$made/bin"
  test_file one : a b; test_file slow : c d
  sed "1i\\
# Slow, and about one script: CI runs it only when that has changed: bin/cart.sh with bin/salt*.txt bin/pepper.txt\\
# shellcheck source=tests/lib.sh
" "$made/tests/test-slow.sh" >"$T/slow"; cp "$T/slow" "$made/tests/test-slow.sh"
  # shellcheck disable=SC2016  # for the script it writes
  echo 'source "$here/wheel.sh"; "$here/horse.sh"' >"$made/bin/cart.sh"; echo "./cart.sh" >"$made/bin/farm.sh"
  for name in wheel horse other road stone; do echo "# cart.sh is elsewhere" >"$made/bin/$name.sh"; done
  echo salt >"$made/bin/salt-1.txt"
  printf '# shellcheck source=bin/stone.sh\n. bin/stone.sh\n' >"$made/bin/road.sh"
  echo "road() { bin/road.sh; }" >>"$made/tests/test-slow.sh"
  cd "$made" || exit 1; git init -q; save() { git add -A; git commit -qm "$1"; }; save first
  part() { : >"$T/ran"; HEEL_SINCE=$since passes "$made/tests/run.sh" --part 0/1; }
  since=$(git rev-parse HEAD); echo new >>bin/other.sh; save other
  part; equals "$(sort "$T/ran" | paste -sd ' ' -)" "one a one b"
  has "left out: the 2 checks of tests/test-slow.sh. They are about bin/cart.sh, and nothing of that changed since ${since:0:7}. On main and for a release they run"
  has "all checks passed, without those left out"
  # left <what>: whether they still are, after that change.
  left() { save "$1"; passes tests/touched.py --left-out "$since"; since=$(git rev-parse HEAD); }
  since=$(git rev-parse HEAD); mkdir -p .github/workflows dashboard/src/tests/stand_in
  for name in bin/cart.sh bin/wheel.sh bin/horse.sh bin/farm.sh bin/road.sh bin/stone.sh bin/salt-1.txt bin/pepper.txt tests/test-slow.sh tests/lib.sh \
      tests/run.sh tests/fakes/gh tests/stand-in.sh dashboard/src/tests/stand_in/gh.rs .github/workflows/checks.yml; do
    echo "# new" >>"$name"; left "$name"; [[ -z $out ]] || fail "$name doesn't count" "$out"
  done
  # One that is gone or has another name now, though something still goes by the old one.
  git mv bin/horse.sh bin/pony.sh; left "a new name"; [[ -z $out ]] || fail "a renamed one doesn't count" "$out"
  git rm -q bin/farm.sh; left "a caller less"; [[ -z $out ]] || fail "a caller that is gone doesn't count" "$out"
  echo "# new" >>bin/other.sh; left other; has "slow bin/cart.sh 2"
  # Without a commit to compare with, as for a release, and with one that isn't there, all run.
  since=""; part; lacks "left out"; equals "$(wc -l <"$T/ran" | tr -d ' ')" 4
  since=1234567; part; has "nothing is left out"; equals "$(wc -l <"$T/ran" | tr -d ' ')" 4
}

# This repo's own that say so: none now. One that does has to be named here, with its script.
only_slow_ones_about_one_script_are_ever_left_out() {
  equals "$(grep -l '^# .*CI runs it only when that has changed' "$root"/tests/test-*.sh | sed 's|.*/||' | grep -v '^test-run.sh' | paste -sd ' ' -)" ""
  cd "$root" || exit 1
  equals "$(tests/touched.py --left-out HEAD | cut -d' ' -f1,2 | paste -sd, -)" ""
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

a_single_check_can_be_run() {
  made_up; test_file one : a b; test_file two : a b
  passes "$made/tests/run.sh" one:b two:a; has "ok    one: b"; has "ok    two: a"; lacks "one: a"; lacks "two: b"
  exits 1 "$made/tests/run.sh" one:b one:c; has "FAIL  run.sh: 1 of these checks aren't there"
}

only_as_many_at_once_as_it_may() {
  local most
  made_up
  test_file one "echo start >>'$T/log'; sleep 0.3; echo end >>'$T/log'" a b c d e f
  HEEL_AT_ONCE=2 passes "$made/tests/run.sh" one
  most=$(awk '/start/ { n++; if (n > most) most = n } /end/ { n-- } END { print most }' "$T/log")
  equals "$most" 2
}

the_made_up_commands_are_strict() {
  pull open feat/a 1; pull merged feat/b 2
  equals "$(gh pr list --json number --jq 'map(.number) | join(" ")')" 1  # gh gives only the open ones, unless it's told otherwise
  equals "$(gh pr list --state all --json number --jq 'map(.number) | join(" ")')" "1 2"
  mkdir "$T/to" "$FAKE/programs"
  exits 1 gh release download v1 --dir "$T/to"; has "release not found"
  echo '{"tagName": "v1"}' >"$FAKE/releases"
  exits 1 gh release download v1 --dir "$T/to"; has "no assets to download"
  touch "$FAKE/programs/heel-a" "$FAKE/programs/heel-b" "$FAKE/programs/sums" "$FAKE/programs/other"
  exits 1 gh release download v1 --dir "$T/to" --pattern 'none-*'; has "no assets match the file pattern"
  exits 1 gh release download v1 --dir "$T/none"
  passes gh release download v1 --dir "$T/to" --pattern 'heel-*' --pattern sums
  equals "$(cd "$T/to" && echo *)" "heel-a heel-b sums"
  # The one thing where the real herdr takes more: a config that isn't there is ok to it.
  HERDR_CONFIG_PATH="$T/none" exits 1 herdr config check; has "$T/none"
  echo "onboarding = false" >"$T/config"
  HERDR_CONFIG_PATH="$T/config" passes herdr config check; equals "$(cat "$FAKE/checked")" "onboarding = false"
}

check in_parts_every_check_runs_once
check each_check_has_repos_of_its_own
check ci_runs_all_parts
check a_failure_shows_in_its_own_part
check a_finding_of_shellcheck_fails_the_lints
check one_that_is_killed_counts_as_failed
check a_file_that_breaks_counts_as_failed
check a_file_that_ends_without_finish_counts_as_failed
check what_is_left_out_is_said
check only_slow_ones_about_one_script_are_ever_left_out
check it_knows_every_check
check a_single_check_can_be_run
check only_as_many_at_once_as_it_may
check the_made_up_commands_are_strict
finish
