#!/usr/bin/env bash
# Every check of this repo: ShellCheck, the lints and tests of the Rust in dashboard/, then the
# tests of it all. CI runs this too.
#
#   tests/run.sh                      everything
#   tests/run.sh <name>...            only tests/test-<name>.sh, without the rest
#   tests/run.sh --lints              only ShellCheck and the Rust
#   tests/run.sh --part <n>/<parts>   without those, every <parts>th check of all test files, from the <n>th on, counted
#                                     from 0. CI runs all parts, on a machine each
#
# Needs bash, git, jq, python3, shellcheck and cargo, with its clippy and rustfmt. The tests use a fake herdr and gh, a temp
# HOME and temp git repos, so they touch nothing real and need no network.
# The checks of all test files run side by side, and the lints beside them: as many at once as half the
# cores, or as COH_AT_ONCE says.
set -uo pipefail

cd "$(dirname "$0")/.." || exit 1

lint() {
  local script failures=0 args
  if ! command -v shellcheck >/dev/null; then
    echo "FAIL  shellcheck: not installed (brew install shellcheck, or apt install shellcheck)"
    return 1
  fi
  for script in .github/*.sh get.sh bin/coh bin/*.sh agents/*.sh install.sh release/*.sh dashboard/*.sh skills/co*/*.sh tests/*.sh tests/fakes/*; do
    args=(-x)
    # Functions run by name, through `check` or `start`: ShellCheck can't see that.
    [[ $script == tests/*.sh ]] && args+=("--exclude=SC2317,SC2329")
    if shellcheck "${args[@]}" "$script"; then echo "ok    shellcheck: $script"
    else echo "FAIL  shellcheck: $script"; failures=1; fi
  done
  return "$failures"
}

# The panes' program: its format, its lints and its own tests.
rust() {
  local failures=0 name
  check_rust() {
    name=$1; shift
    if "$@"; then echo "ok    $name"; else echo "FAIL  $name"; failures=1; fi
  }
  cd dashboard || return 1
  check_rust "cargo fmt" cargo fmt --check
  check_rust "cargo clippy" cargo clippy --quiet --locked --all-targets -- -D warnings
  check_rust "cargo test" cargo test --quiet --locked
  return "$failures"
}

results=$(mktemp -d) && [[ -n $results && -d $results ]] || { echo "FAIL  run.sh: mktemp -d gave no folder"; exit 1; }
trap 'rm -rf "$results"' EXIT
names=() pids=() failed=()
at_once=${COH_AT_ONCE:-$(( $(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 2) / 2 ))}
(( at_once >= 1 )) || at_once=1
mkfifo "$results/slots" && exec 8<>"$results/slots" || exit 1
printf '%*s' "$at_once" '' | tr ' ' . >&8
# start <name> <command>...: runs it in the background once there is room, its
# output and exit status kept for later.
start() {
  local name=$1 i=${#names[@]}; shift
  while (( $(jobs -rp | wc -l) >= at_once )); do sleep 0.1; done
  { "$@"; echo $? >"$results/$i.status"; } >"$results/$i" 2>&1 8>&- &
  pids+=($!)
  names+=("$name")
}

start_lints() { start shellcheck lint; start rust rust; }
# start_tests <file>...: big files first, so that none is left to run alone at the end.
start_tests() {
  local file i=0
  for file in "$@"; do [[ -e $file ]] || { echo "FAIL  run.sh: there is no $file"; exit 1; }; done
  # They run the panes' program: built once here, not by each of them.
  # shellcheck source=dashboard/binary.sh
  source dashboard/binary.sh
  if [[ ! -x $program ]]; then dashboard/build.sh || { echo "FAIL  run.sh: couldn't build the panes' program"; exit 1; }; fi
  # shellcheck disable=SC2012  # our own names
  while IFS= read -r file; do
    start "$file" env COH_SLOTS="$results/slots" COH_PART="$part $i" bash "$file"
    i=$((i + 1))
  done < <(ls -S "$@")
}

part="0 1"
case ${1:-} in
  "") start_lints; start_tests tests/test-*.sh ;;
  --lints) start_lints ;;
  --part)
    if ! [[ ${2:-} =~ ^([0-9]+)/([0-9]+)$ ]] || (( BASH_REMATCH[1] >= BASH_REMATCH[2] )); then
      echo "run.sh: --part takes one like 0/4, up to 3/4" >&2; exit 2
    fi
    part="${2/\// }"; start_tests tests/test-*.sh ;;
  *) set -- "${@/#/tests/test-}"; start_tests "${@/%/.sh}" ;;
esac

for i in "${!names[@]}"; do
  wait "${pids[$i]}"
  status=$(cat "$results/$i.status" 2>/dev/null || echo "without a status")
  cat "$results/$i"
  before=${#failed[@]}
  while IFS= read -r line; do failed+=("${line#FAIL  }"); done < <(grep '^FAIL  ' "$results/$i")
  # A test file that broke before it could name a check still counts, and so does one that never came to `finish`.
  why=""
  if [[ $status != 0 && ${#failed[@]} -eq $before ]]; then why="exited $status"
  elif [[ ${names[$i]} =~ ^tests/test-(.*)\.sh$ && ! -e $results/${BASH_REMATCH[1]}.finished ]]; then
    why="ended without finish, so nothing says how its checks went"
  fi
  if [[ -n $why ]]; then echo "FAIL  ${names[$i]}: $why"; failed+=("${names[$i]}: $why"); fi
done

echo
# <exit status> <seconds> <check>
sort -k 2nr "$results"/*.*.status 2>/dev/null | awk '{ n++; if (n <= 5) { s = $2; $1 = $2 = ""; slow = slow "\n  " s " s" $0 } } END { if (n) print n " checks of the test files. The slowest:" slow }'
if [[ ${#failed[@]} -eq 0 ]]; then echo "all checks passed"; exit 0; fi
echo "${#failed[@]} failed:"
printf '  %s\n' "${failed[@]}"
exit 1
