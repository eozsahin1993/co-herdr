#!/usr/bin/env bash
# What GitHub runs, and on what: .github/as-merged.sh in a checkout like GitHub's, and what the workflows say of themselves.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

workflows="$root/.github/workflows"

# at <seconds>: the time of the commits from now on. Main's own are by GitHub's clock, and so is the push.
at() { export GIT_AUTHOR_DATE="@$((1800000000 + $1)) +0000" GIT_COMMITTER_DATE="@$((1800000000 + $1)) +0000"; }
# on <branch> <file> <text>: a commit there, pushed.
on() { git checkout -q "$1"; echo "$3" >"$2"; git add -A; git commit -q -m "$2: $3"; git push -q origin "$1"; }
# made: main with three files, and feat/x from there, in a repository where $T/run is what a machine of GitHub's has.
made() {
  at 0; printf '1\n2\n3\n4\n5\n' >both; git add -A; git commit -q -m both; on main one 1; on main two 2
  git checkout -q -b feat/x
}
# checks <event> <branch> [<path>...]: the script for that, on a checkout of the last commit alone. PUSHED is when, in seconds.
checks() {
  local event=$1 branch=$2; shift 2
  : >"$T/env"; rm -rf "${T:?}/run"; git clone -q --depth 1 --branch "${branch#refs/heads/}" "file://$T/origin.git" "$T/run"
  (cd "$T/run" && env GITHUB_EVENT_NAME="$event" GITHUB_REF="${ref:-refs/heads/$branch}" GITHUB_SHA="$(git rev-parse HEAD)" GITHUB_OUTPUT="$T/output" GITHUB_ENV="$T/env" \
    PUSHED_AT="$((1800000000 + ${PUSHED:-100}))" BEFORE="${BEFORE:-}" "$root/.github/as-merged.sh" "$@")
}
has_file() { [[ -e $T/run/$1 ]] || fail "it lacks $1: $(ls "$T/run")"; }
lacks_file() { [[ ! -e $T/run/$1 ]] || fail "it has $1"; }

a_push_is_checked_with_main_as_it_was_then() {
  made; at 10; on feat/x mine 1
  at 50; on main new 1; at 200; on main later 1
  passes checks push feat/x; has "with main at $(git rev-parse --short=7 main~1) merged in"
  has_file mine; has_file new; lacks_file later
  # By now main has moved on. The next job of that run, or that run again, still has the same.
  at 300; on main even-later 1; passes checks push feat/x; has_file new; lacks_file later
  PUSHED=250 passes checks push feat/x; has_file later
}

one_that_has_main_already_is_checked_as_it_is() {
  made; at 10; on feat/x mine 1; local head; head=$(git rev-parse HEAD)
  passes checks push feat/x; equals "$(git -C "$T/run" rev-parse HEAD)" "$head"
}

when_main_cant_be_merged_in_it_says_so_in_one_line() {
  made; at 10; on feat/x both mine; at 20; on main both theirs
  exits 1 checks push feat/x
  equals "$out" "::error::Nothing was checked: main ($(git rev-parse --short=7 main)) can't be merged into this branch, because of both. Merge main into it, and push that."
}

main_versions_and_pull_requests_are_checked_as_they_are() {
  local head; made; at 10; on feat/x mine 1
  for one in "push main refs/heads/main" "push main refs/tags/v0.1.0" "pull_request feat/x refs/pull/7/merge" "workflow_dispatch feat/x refs/heads/feat/x"; do
    read -r event branch ref <<<"$one"; head=$(git rev-parse "$branch")
    passes checks "$event" "$branch"; equals "$out" ""; equals "$(git -C "$T/run" rev-parse HEAD)" "$head"
    # All is checked for a version, and by hand.
    [[ $event == pull_request ]] || equals "$(cat "$T/env")" ""
  done
}

touched_is_all_that_the_branch_changes_and_nothing_of_mains() {
  made; at 10; mkdir src; on feat/x src/a.rs 1; on feat/x mine 1; at 50; on main one changed
  # Its last push changed only mine, and what the one before changed still counts.
  passes checks push feat/x 'src/*.rs' nothing; has touched=true; equals "$(cat "$T/output")" touched=true
  passes checks push feat/x src; has touched=true
  passes checks push feat/x two nothing; has touched=false
  passes checks push feat/x one; has touched=false   # main's
  equals "$(cat "$T/env")" "COH_SINCE=$(git rev-parse main)"
}

on_main_it_is_what_the_push_changed() {
  made; git checkout -q main; local before; before=$(git rev-parse HEAD); at 10; on main three 1; on main four 1
  BEFORE=$before passes checks push main three; has touched=true
  BEFORE=$before passes checks push main two; has touched=false
  # But the checks are all run there, whatever the push changed.
  BEFORE=$before passes checks push main two; equals "$(cat "$T/env")" ""
  # Without what it was before, all counts.
  BEFORE=0000000000000000000000000000000000000000 passes checks push main two; has touched=true
  passes checks workflow_dispatch main two; has touched=true
}

a_forks_pull_request_is_compared_with_its_base() {
  made; at 10; on feat/x mine 1; at 20; on main theirs 1
  git checkout -q -b merged main; git merge -q --no-edit feat/x; git push -q origin merged   # as GitHub makes it
  ref=refs/pull/7/merge passes checks pull_request merged mine; has touched=true
  ref=refs/pull/7/merge passes checks pull_request merged theirs; has touched=false
}

# --- The workflows ---

# those_with <event>: the workflows that it starts.
those_with() { grep -lE "^  $1:" "$workflows"/*.yml; }

every_push_runs_the_checks_and_none_runs_twice() {
  local file once="github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name != github.repository"
  for file in checks install panes; do
    grep -qF "branches: ['**']" <<<"$(grep -A1 '^  push:' "$workflows/$file.yml")" || fail "$file doesn't run at every push"
    grep -q '^  pull_request:' "$workflows/$file.yml" || fail "$file doesn't run for a fork"
    grep -qF "$once" "$workflows/$file.yml" || fail "$file runs again for the pull request"
  done
  # What has no such condition runs only for a pull request.
  equals "$(those_with pull_request | xargs grep -LF "$once")" "$workflows/perf.yml"
  ! grep -q '^  push:' "$workflows/perf.yml" || fail "perf has nothing to compare with"
  grep -q 'run: .github/ran-at-push.sh' "$workflows/perf.yml" || fail "perf doesn't look whether the push ran the checks"
}

# Only that says so when nothing ran at a push. The sleeps are for a run that is late.
a_pull_request_whose_push_ran_nothing_is_red() {
  local ran="$root/.github/ran-at-push.sh"
  export HEAD_SHA=1234567890 HEAD_REF=feat/x
  mkdir "$T/quick"; PATH="$T/quick:$PATH"
  cat >"$T/quick/sleep" <<EOF
#!/bin/sh
echo "\$1" >>"$T/slept"
[ ! -e "$T/late" ] || cp "$T/late" "$FAKE/runs"
EOF
  chmod +x "$T/quick/sleep"
  runs() { jq -nc --arg event "$1" --arg branch "$2" --arg sha "$3" '[{databaseId: 1, workflowName: "checks", event: $event, headBranch: $branch, headSha: $sha}]'; }
  runs pull_request feat/x 1234567890 >"$FAKE/runs"; exits 1 "$ran"; has "::error::No checks ran at the push of 1234567, so nothing was checked. Merge main into feat/x"
  equals "$(paste -sd ' ' "$T/slept")" "0 5 10 15 30"
  runs push feat/x older >"$FAKE/runs"; exits 1 "$ran"
  runs push feat/y 1234567890 >"$FAKE/runs"; exits 1 "$ran"
  runs push feat/x 1234567890 >"$T/late"; passes "$ran"; has "the checks ran at the push of 1234567"
  passes "$ran"
  touch "$FAKE/no-runs"; exits 1 "$ran"; has "::error::Can't tell whether the checks ran"
}

a_newer_push_ends_the_older_run_but_never_on_main_or_for_a_version() {
  local file
  for file in checks install panes; do
    grep -qF "(github.ref == 'refs/heads/main' || startsWith(github.ref, 'refs/tags/')) && github.run_id || github.ref }}" <<<"$(grep -A2 '^concurrency:' "$workflows/$file.yml")" ||
      fail "$file: two runs on main can be in one group"
  done
  ! grep -q 'cancel-in-progress' "$workflows/release.yml" || fail "a release can be ended"
}

# GitHub writes a mail for each run that failed. What can't run on such a branch needs it not.
a_failed_job_fails_no_run_of_a_try() {
  local file
  for file in $(those_with push); do
    grep -qF "branches: ['**']" "$file" || continue
    awk '
      function told() { if (job != "" && !quiet && !only_main) { print FILENAME ": " job; bad = 1 } }
      /^jobs:/ { inside = 1; next }
      inside && /^  [a-z-]+:$/ { told(); job = $1; quiet = only_main = 0 }
      $0 == "    continue-on-error: ${{ startsWith(github.ref, \047refs/heads/try/\047) }}" { quiet = 1 }
      /^    if: .*&& github.ref == .refs\/heads\/main.$/ { only_main = 1 }
      END { told(); exit bad }' "$file" >&2 || fail "these fail a run of tests/try.sh, as said above"
  done
}

only_main_and_a_version_can_write() {
  local file
  for file in $(those_with push; those_with pull_request); do
    ! grep -E '^  [a-z-]+: write' "$file" || fail "${file##*/} may write"
    grep -q 'contents: read' <<<"$(grep -A1 '^permissions:' "$file")" || fail "${file##*/} has more rights than to read"
  done
  ! grep -lE 'secrets\.|pull_request_target' "$workflows"/*.yml || fail "a workflow has a secret"
  equals "$(grep -l 'contents: write' "$workflows"/*.yml | sed 's|.*/||' | paste -sd ' ' -)" "panes.yml release.yml"
  grep -q "if: github.event_name != 'pull_request' && github.ref == 'refs/heads/main'" <<<"$(grep -B12 'contents: write' "$workflows/panes.yml")" || fail "panes.yml publishes elsewhere"
}

check a_push_is_checked_with_main_as_it_was_then
check one_that_has_main_already_is_checked_as_it_is
check when_main_cant_be_merged_in_it_says_so_in_one_line
check main_versions_and_pull_requests_are_checked_as_they_are
check touched_is_all_that_the_branch_changes_and_nothing_of_mains
check on_main_it_is_what_the_push_changed
check a_forks_pull_request_is_compared_with_its_base
check every_push_runs_the_checks_and_none_runs_twice
check a_pull_request_whose_push_ran_nothing_is_red
check a_newer_push_ends_the_older_run_but_never_on_main_or_for_a_version
check a_failed_job_fails_no_run_of_a_try
check only_main_and_a_version_can_write
finish
