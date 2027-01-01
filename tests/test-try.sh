#!/usr/bin/env bash
# tests/try.sh: a commit's checks at GitHub before it's pushed, with a gh made up here and a remote in a folder.
# shellcheck disable=SC2016  # for the gh that it writes
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# made: a commit on feat/x with try.sh and two workflows for each push. gh says of a run what is in $T/runs and $T/jobs.<run>, and
# writes down what is at the remote each time it's asked.
made() {
  mkdir -p tests tools .github/workflows "$T/bin"; cp "$root/tests/try.sh" tests/
  printf '#!/bin/sh\nexec "%s/tools/run.sh" "$@"\n' "$root" >tools/run.sh; chmod +x tools/run.sh
  cp "$root"/.github/workflows/{checks,install,release,perf}.yml .github/workflows/; save first; git push -q origin main
  git checkout -q -b feat/x; echo 1 >mine; save mine; commit=$(git rev-parse HEAD)
  export HEEL_TRY_EVERY=0.05 PATH="$T/bin:$PATH" T
  cat >"$T/bin/gh" <<'GH'
#!/usr/bin/env bash
echo "gh $*" >>"$T/asked"
[[ ! -e $T/no-gh ]] || { echo "not logged in" >&2; exit 1; }
case "$1 $2" in
  "repo view") json=$(jq -nc --argjson fork "$(cat "$T/fork" 2>/dev/null || echo false)" '{nameWithOwner: "me/app", isFork: $fork}') ;;
  "api "*/jobs\?*) id=${2%/jobs*}; json=$(cat "$T/jobs.${id##*/}") ;;
  "api "*/runs\?*)
    [[ ! -e $T/silent ]] || { echo "no answer" >&2; exit 1; }
    git ls-remote "$T/origin.git" "refs/heads/try/*" >"$T/there"; branch=${2#*branch=}; branch=${branch%%&*}
    [[ ! -e $T/then ]] || { [[ -e $T/once ]] && mv "$T/then" "$T/runs"; touch "$T/once"; }
    json=$(grep -q "refs/heads/$branch\$" "$T/there" && cat "$T/runs" || echo '{"workflow_runs": []}') ;;
  "run view") cat "$T/log.$3"; exit ;;
esac
while [[ $1 != --jq ]]; do shift; done
jq -r "$2" <<<"$json"
GH
  chmod +x "$T/bin/gh"
  runs completed completed >"$T/runs"; jobs lints:success "tests (1):success" >"$T/jobs.1"; jobs touched:success linux:skipped >"$T/jobs.2"
}
save() { git add -A; git commit -q -m "$1"; }
# runs <status of checks> [<status of install>]: their runs, which are never red themselves. CONCLUSION is that of checks.
runs() {
  local n=0 name json=""
  for name in checks install; do
    n=$((n + 1)); [[ -n ${!n:-} ]] || continue
    json+=$(jq -nc --arg name "$name" --arg status "${!n}" --argjson id "$n" '{id: $id, status: $status, conclusion: (if $id == 1 then env.CONCLUSION // "success" else "success" end), html_url: "https://at.example/\($id)", path: ".github/workflows/\($name).yml"}')
  done
  jq -sc '{workflow_runs: .}' <<<"$json"
}
jobs() { printf '%s\n' "$@" | jq -Rnc '{jobs: [inputs / ":" | {name: .[0], conclusion: .[1]}]}'; }
tries() { git ls-remote "$T/origin.git" 'refs/heads/try/*' | cut -f2; }
for_a_person="A person can push it all the same, in a terminal of their own: git push"

when_all_is_green_it_passes_and_leaves_no_branch() {
  made; passes tests/try.sh; has "${commit:0:7} passed all checks at GitHub, with main at $(git rev-parse --short=7 main) merged in"; has "https://at.example/2"
  # The same files on top of it, but not itself.
  local tried; tried=$(cut -f1 "$T/there"); git fetch -q "$T/origin.git" "$tried" 2>/dev/null || true
  equals "$(git rev-parse "$tried^" "$tried^{tree}")" "$(git rev-parse "$commit" "$commit^{tree}")"; grep -q "head_sha=$tried&" "$T/asked" || fail "it asked for another"
  [[ $(cut -f2 "$T/there") =~ ^refs/heads/try/${commit:0:7}-[0-9]{10}$ ]] || fail "it was $(cat "$T/there")"
  equals "$(tries)" ""
  # Not again, unless main has moved on.
  : >"$T/asked"; passes tests/try.sh; has "has passed all checks at GitHub already"; equals "$(cat "$T/asked")" ""
  git push -q origin "$(git commit-tree -p main -m more 'main^{tree}'):main"; passes tests/try.sh "$commit" "$T/origin.git"; has "passed all checks at GitHub, with"
}

# As in a try no run is.
a_red_job_is_what_counts() {
  made; jobs lints:success "tests (1):failure" "tests (2):timed_out" >"$T/jobs.1"
  { printf 'tests (1)\tRun tests/run.sh\t2026-01-01T00:00:00.1Z %s\n' '##[group]Run tests/run.sh' 'the command' '##[endgroup]' '      stopped up to step 3' 'ok    move: works' \
      $'      expected: \033[31mapple\033[0m' '      got:      pear' 'FAIL  fruit: is an apple' 'ok    late: works'
    printf 'tests (2)\tRun tests/run.sh\t2026-01-01T00:00:00.1Z %s\n' "$(printf '%5000s' '' | tr ' ' x)" 'FAIL  other: works'; } >"$T/log.1"
  exits 1 tests/try.sh; has "FAIL  checks at GitHub, with main at"; has "merged in: failure tests (1), timed_out tests (2)"; has "https://at.example/1"
  has $'tests (1):\n        expected: apple\n        got:      pear\n  FAIL  fruit: is an apple\ntests (2):\n  xxx'; has $'xxx\n  FAIL  other: works'; (( ${#out} < 2000 )) || fail "too much: ${#out}"
  lacks "ok   "; lacks "step 3"; lacks "the command"; lacks "FAIL  install"; equals "$(tries)" ""
  exits 1 tests/try.sh; lacks already
  jobs lints:skipped tests:skipped >"$T/jobs.1"; exits 1 tests/try.sh; has "none of its jobs ran"
  jobs tests:cancelled >"$T/jobs.1"; exits 1 tests/try.sh; has "cancelled tests"
  # Ended before its last job began, which then counts as skipped.
  jobs lints:success tests:skipped >"$T/jobs.1"; CONCLUSION=cancelled runs completed completed >"$T/runs"; exits 1 tests/try.sh; has "the run is cancelled"
}

what_fails_by_chance_is_named() {
  made; jobs "tests (1):failure" >"$T/jobs.1"; printf 'tests (1)\tRun\t2026-01-01T00:00:00.1Z %s\n' "FAIL  fruit: is an apple" "FAIL  fruit: is an apple" >"$T/log.1"
  exits 1 tests/try.sh; has "push once more"; lacks "by chance: fix it"
  # A change that mends it isn't chance.
  git commit -q --allow-empty -m "the same files"; local same; same=$(git rev-parse HEAD); echo 2 >mine; save mended
  jobs "tests (1):success" >"$T/jobs.1"; passes tests/try.sh; lacks "fruit"
  passes tests/try.sh "$same"; has $'fails by chance: fix it, or name it in your report\n        fruit: is an apple'
  equals "$(grep -c "is an apple" <<<"$out")" 1
}

it_waits_for_each_workflow_that_a_push_starts() {
  made; runs completed >"$T/runs"; runs completed in_progress >"$T/then"; cp "$T/then" "$T/later"
  tests/try.sh >"$T/out" 2>&1 & local one=$!
  until [[ ! -e $T/then ]]; do sleep 0.05; done; sleep 0.3; kill -0 "$one" || fail "it was done before install was"
  runs completed completed >"$T/runs"; wait "$one" || fail "$(cat "$T/out")"
  echo 2 >mine; save more
  runs completed >"$T/runs"; HEEL_TRY_START=0 exits 1 tests/try.sh; has "GitHub hasn't started .github/workflows/install.yml for try/"; has "[skip ci]"
  runs completed queued >"$T/runs"; HEEL_TRY_MINUTES=0 exits 1 tests/try.sh; has "aren't done after 0 minutes: https://at.example/1 https://at.example/2"
  equals "$(tries)" ""
}

without_an_answer_it_is_refused_with_a_way_for_a_person() {
  made
  touch "$T/silent"; exits 1 tests/try.sh; has "GitHub doesn't say how the checks went: no answer"; has "$for_a_person"; equals "$(tries)" ""
  touch "$T/no-gh"; exits 1 tests/try.sh; has "not logged in"; has "gh can't read $T/origin.git"; has "$for_a_person"
  mkdir "$T/few"; local tool; for tool in bash git dirname grep sed cut cat mktemp rm; do ln -s "$(type -P "$tool")" "$T/few/$tool"; done
  PATH="$T/few" exits 1 tests/try.sh; has "this needs gh"; has "$for_a_person"
  rm "$T/no-gh"; printf '#!/bin/sh\necho "not here" >&2; exit 1\n' >"$T/origin.git/hooks/pre-receive"; chmod +x "$T/origin.git/hooks/pre-receive"
  exits 1 tests/try.sh; has "couldn't be pushed: remote: not here"; has "$for_a_person"
  git remote set-url origin "$T/nowhere"; exits 1 tests/try.sh; has "origin can't be reached"; has "$for_a_person"
}

stopped_it_takes_its_branch_along_and_a_later_one_what_is_left() {
  local signal one now; now=$(date +%s)
  made; runs in_progress in_progress >"$T/runs"
  for signal in TERM INT HUP; do
    rm -f "$T/there"; ( trap - INT; HEEL_TRY_EVERY=0.2 exec perl -e '$SIG{INT} = "DEFAULT"; exec @ARGV' tests/try.sh ) >"$T/out" 2>&1 & one=$!
    until [[ -s $T/there ]]; do sleep 0.05; done; [[ -n $(tries) ]] || fail "there was none"
    kill -"$signal" "$one"; wait "$one" && fail "it passed"; equals "$signal: $(tries)" "$signal: "
  done
  # One that was killed for good, one that may still run, and one of somebody's own.
  git push -q origin "main:refs/heads/try/1234567-$((now - 4000))" "main:refs/heads/try/1234567-$((now - 60))" main:refs/heads/try/mine
  runs completed completed >"$T/runs"; passes tests/try.sh
  equals "$(tries)" "$(printf 'refs/heads/try/1234567-%s\nrefs/heads/try/mine' "$((now - 60))")"
}

some_are_not_tried() {
  made
  echo true >"$T/fork"; passes tests/try.sh; has "me/app is a fork, and its pull request runs the checks"
  git rm -rq .github; save pictures; passes tests/try.sh; equals "$out" ""
  # A failure of one from before would be a mail to the user.
  rm "$T/fork"; git checkout -q "$commit" .github; grep -v continue-on-error "$root/.github/workflows/install.yml" >.github/workflows/install.yml; save older
  exits 1 tests/try.sh; has ".github/workflows/install.yml is from before there were tries"; equals "$(tries)" ""
}

check when_all_is_green_it_passes_and_leaves_no_branch
check a_red_job_is_what_counts
check what_fails_by_chance_is_named
check it_waits_for_each_workflow_that_a_push_starts
check without_an_answer_it_is_refused_with_a_way_for_a_person
check stopped_it_takes_its_branch_along_and_a_later_one_what_is_left
check some_are_not_tried
finish
