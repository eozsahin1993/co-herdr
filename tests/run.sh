#!/usr/bin/env bash
# Every check of this repo: ShellCheck, the lints and tests of the Rust in dashboard/ and tools/, then the
# tests of it all. CI runs this too.
#
#   tests/run.sh                      everything
#   tests/run.sh <name>...            only tests/test-<name>.sh, without the rest
#   tests/run.sh <name>:<check>...    only those checks, as the functions are called
#   tests/run.sh --lints              only ShellCheck and the Rust
#   tests/run.sh --part <n>/<parts>   without those, every <parts>th check of all test files, from the <n>th on, counted
#                                     from 0. CI runs all parts, on a machine each. With HEEL_SINCE, a commit, it leaves out the
#                                     slow test files about one script that nothing changed for since then, and says so
#   tests/run.sh --touched <since> <main>   what goes with the change since those two commits, the nearest first, without
#                                     ShellCheck. After HEEL_SECONDS, or 35 of them, it begins no more: tests/before-push.sh runs this
#
# With HEEL_LIMIT it waits no longer than that many seconds, says what hadn't finished by then, and takes that for no failure. Who
# calls it ends what still runs.
#
# Needs bash, git, jq, python3, curl for ShellCheck (tests/shellcheck.sh) and cargo, with its clippy and rustfmt. The tests
# use a made-up herdr and gh (tests/stand-in.sh), a temp HOME and temp git repos, so they touch nothing real and need no network.
# The checks of all test files run side by side, and the lints beside them: as many at once as half the
# cores, or as HEEL_AT_ONCE says.
set -uo pipefail

cd "$(dirname "$0")/.." || exit 1

# As many scripts at once as there may be checks.
lint() {
  local shellcheck file
  shellcheck=$(tests/shellcheck.sh 2>&1) || { echo "FAIL  shellcheck: $shellcheck"; return 1; }
  [[ $shellcheck != *$'\n'* ]] || echo "${shellcheck#*$'\n'}"
  # Not the links to bin/starter.sh, which would be read once for each.
  # shellcheck disable=SC2016  # for the bash that it's run in
  for file in get.sh bin/heel bin/*.sh agents/*.sh install.sh release/*.sh dashboard/*.sh tools/*.sh skills/heel*/*.sh tests/*.sh tests/fakes/*; do
    [[ -L $file ]] || echo "$file"
  done |
    xargs -P "$at_once" -n 1 bash -c 'args=(-x)
      # Functions run by name, through `check` or `start`: ShellCheck cannot see that.
      [[ $1 != tests/*.sh ]] || args+=("--exclude=SC2317,SC2329")
      if said=$("$0" "${args[@]}" "$1" 2>&1); then echo "ok    shellcheck: $1"
      else printf "%s\nFAIL  shellcheck: %s\n" "$said" "$1"; exit 1; fi' "${shellcheck%%$'\n'*}"
}

# rust <folder> [<what it is>]: the format, the lints and the tests of the panes' program in dashboard/, or of tools/, whose tests
# are in tests/checks/.
rust() {
  local failures=0 name of=${2:-}
  check_rust() {
    name=$1$of; shift
    if "$@"; then echo "ok    $name"; else echo "FAIL  $name"; failures=1; fi
  }
  cd "$1" || return 1
  check_rust "cargo fmt" cargo fmt --check
  check_rust "cargo clippy" cargo clippy --quiet --locked --all-targets -- -D warnings
  check_rust "cargo test" cargo test --quiet --locked
  return "$failures"
}

results=$(mktemp -d) && [[ -n $results && -d $results ]] || { echo "FAIL  run.sh: mktemp -d gave no folder"; exit 1; }
trap 'rm -rf "$results"' EXIT
names=() pids=() failed=() marks=() late=() picked=""
limit=${HEEL_LIMIT:+$((SECONDS + HEEL_LIMIT))}
export -n HEEL_LIMIT
time_is_up() { [[ -n $limit ]] && (( SECONDS >= limit )); }
at_once=${HEEL_AT_ONCE:-$(( $(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 2) / 2 ))}
(( at_once >= 1 )) || at_once=1
mkfifo "$results/slots" && exec 8<>"$results/slots" || exit 1
printf '%*s' "$at_once" '' | tr ' ' . >&8
room=$at_once
# start <name> <command>...: runs it in the background once there is room, its
# output and exit status kept for later.
start() {
  local name=$1 i=${#names[@]}; shift
  while (( $(jobs -rp | wc -l) >= room )); do
    ! time_is_up || return 0
    sleep 0.1
  done
  { "$@"; echo $? >"$results/$i.status"; } >"$results/$i" 2>&1 8>&- &
  pids+=($!)
  names+=("$name")
}

start_lints() { start shellcheck lint; start rust rust dashboard; start tools rust tools " of the tools"; }
# start_tests <file>...: big files first, so that none is left to run alone at the end.
begun=0
start_tests() {
  local file suite
  for file in "$@"; do [[ -e $file ]] || { echo "FAIL  run.sh: there is no $file"; exit 1; }; done
  # They run the panes' program: built once here, not by each of them.
  # shellcheck source=dashboard/binary.sh
  source dashboard/binary.sh
  if [[ ! -x $program ]]; then dashboard/build.sh || { echo "FAIL  run.sh: couldn't build the panes' program"; exit 1; }; fi
  tests/stand-in.sh >/dev/null || { echo "FAIL  run.sh: couldn't build the made-up herdr and gh"; exit 1; }
  # shellcheck disable=SC2012  # our own names
  while IFS= read -r file; do
    suite=${file##*/test-}
    marks[${#names[@]}]="$results/${suite%.sh}.$begun.finished"
    start "$file" env HEEL_SLOTS="$results/slots" HEEL_PART="$part $begun" HEEL_ROUND="${round:-}" bash "$file"
    begun=$((begun + 1))
  done < <(ls -S "$@")
}

# start_touched <since> <main>: round by round, only the checks of that one. lib.sh begins none after $HEEL_UNTIL.
start_touched() {
  local files round last
  tests/touched.py "$@" >"$results/rounds" || { echo "FAIL  run.sh: tests/touched.py can't tell what goes with this change"; exit 1; }
  HEEL_UNTIL=$(( $(date +%s) + ${HEEL_SECONDS:-35} )); export HEEL_UNTIL
  picked=$(grep -c ' ' "$results/rounds")
  if grep -qx rust "$results/rounds"; then start rust rust dashboard; fi
  if grep -qx tools "$results/rounds"; then start tools rust tools " of the tools"; fi
  # shellcheck source=dashboard/binary.sh
  source dashboard/binary.sh
  if [[ ! -x $program ]]; then
    start "the build of the panes' program" dashboard/build.sh
    until [[ -s $results/$((${#names[@]} - 1)).status ]] || time_is_up; do sleep 0.2; done
    [[ -x $program ]] || return 0   # it failed, or takes too long: that's told with the others
  fi
  room=$((at_once * 2))  # a test file only waits: its checks have a slot each
  last=$(sed -n 's/.* //p' "$results/rounds" | sort -n | tail -n 1)
  for ((round = 0; round <= ${last:--1}; round++)); do
    (( $(date +%s) < HEEL_UNTIL )) || break
    files=()
    while IFS= read -r file; do files+=("tests/test-$file.sh"); done < <(sed -n "s/:.* $round\$//p" "$results/rounds" | sort -u)
    [[ ${#files[@]} -eq 0 ]] || start_tests "${files[@]}"
  done
}

# start_checks <name>:<check>...
start_checks() {
  local files=() file round=0
  printf '%s 0\n' "$@" >"$results/rounds"
  export HEEL_UNTIL=9999999999
  while IFS= read -r file; do files+=("tests/test-$file.sh"); done < <(printf '%s\n' "${@%%:*}" | sort -u)
  start_tests "${files[@]}"
}

part="0 1" wanted=0
case ${1:-} in
  "") start_lints; start_tests tests/test-*.sh ;;
  --lints) start_lints ;;
  --part)
    if ! [[ ${2:-} =~ ^([0-9]+)/([0-9]+)$ ]] || (( BASH_REMATCH[1] >= BASH_REMATCH[2] )); then
      echo "run.sh: --part takes one like 0/4, up to 3/4" >&2; exit 2
    fi
    part="${2/\// }" files=()
    if [[ -n ${HEEL_SINCE:-} ]] && ! tests/touched.py --left-out "$HEEL_SINCE" >"$results/out"; then
      echo "run.sh: can't tell what changed since $HEEL_SINCE, so nothing is left out"; : >"$results/out"
    fi
    for file in tests/test-*.sh; do
      name=${file#tests/test-}
      grep -q "^${name%.sh} " "$results/out" 2>/dev/null || files+=("$file")
    done
    start_tests "${files[@]}" ;;
  --touched)
    [[ $# -eq 3 ]] || { echo "run.sh: --touched takes two commits" >&2; exit 2; }
    start_touched "$2" "$3" ;;
  *:*) wanted=$#; start_checks "$@" ;;
  *) set -- "${@/#/tests/test-}"; start_tests "${@/%/.sh}" ;;
esac

# A status that is there but empty is just being written.
for i in "${!names[@]}"; do
  if [[ -z $limit ]]; then wait "${pids[$i]}"
  else until [[ -s $results/$i.status ]] || ! kill -0 "${pids[$i]}" 2>/dev/null || time_is_up; do sleep 0.2; done; fi
  if [[ ! -s $results/$i.status ]] && time_is_up; then
    if [[ -z ${marks[$i]:-} ]]; then late+=("${names[$i]}")
    else
      # What of that test file has finished counts.
      suite=${names[$i]#tests/test-} suite=${suite%.sh}
      while read -r n check; do
        if [[ -s $results/$suite.$n.status ]]; then cat "$results/$suite.$n" >>"$results/$i"; else late+=("$suite:$check"); fi
      done < <(cat "${marks[$i]%.finished}.begun" 2>/dev/null)
      : >"${marks[$i]}"
    fi
    echo 0 >"$results/$i.status"
  fi
  status=$(cat "$results/$i.status" 2>/dev/null || echo "without a status")
  cat "$results/$i"
  before=${#failed[@]}
  while IFS= read -r line; do failed+=("${line#FAIL  }"); done < <(grep '^FAIL  ' "$results/$i")
  # A test file that broke before it could name a check still counts, and so does one that never came to `finish`.
  why=""
  if [[ $status != 0 && ${#failed[@]} -eq $before ]]; then why="exited $status"
  elif [[ -n ${marks[$i]:-} && ! -e ${marks[$i]} ]]; then
    why="ended without finish, so nothing says how its checks went"
  fi
  if [[ -n $why ]]; then echo "FAIL  ${names[$i]}: $why"; failed+=("${names[$i]}: $why"); fi
done

ran=$(find "$results" -name '*.*.status' | wc -l)
missing=$((wanted - ran - ${#late[@]}))
if (( missing > 0 )); then echo "FAIL  run.sh: $missing of these checks aren't there"; failed+=("run.sh: $missing of these checks aren't there"); fi
echo
# <exit status> <seconds> <check>
sort -k 2nr "$results"/*.*.status 2>/dev/null | awk '{ n++; if (n <= 5) { s = $2; $1 = $2 = ""; slow = slow "\n  " s " s" $0 } } END { if (n) print n " checks of the test files. The slowest:" slow }'
without=""
if [[ -s $results/out ]]; then
  while read -r name script count; do
    echo "left out: the $count checks of tests/test-$name.sh. They are about $script, and nothing of that changed since ${HEEL_SINCE:0:7}. On main and for a release they run"
  done <"$results/out"
  without=", without those left out"
fi
[[ -z $picked ]] || echo "$((ran)) of the $picked checks that go with this change ran"
[[ ${#late[@]} -eq 0 ]] || printf 'not finished: %s\n' "${late[@]}"
if [[ ${#failed[@]} -eq 0 ]]; then echo "all checks passed$without"; exit 0; fi
echo "${#failed[@]} failed:"
printf '  %s\n' "${failed[@]}"
exit 1
