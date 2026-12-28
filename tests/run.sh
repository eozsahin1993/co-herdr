#!/usr/bin/env bash
# Every check of this repo: ShellCheck, the lints and tests of the Rust in dashboard/, then the
# tests of it all. CI runs this too.
#
#   tests/run.sh             everything
#   tests/run.sh <name>...   only tests/test-<name>.sh, without the rest
#
# Needs bash, git, jq, python3, shellcheck and cargo, with its clippy and rustfmt. The tests use a fake herdr and gh, a temp
# HOME and temp git repos, so they touch nothing real and need no network.
# ShellCheck and the test files run side by side, as many at once as half the
# cores; the output keeps their order.
set -uo pipefail

cd "$(dirname "$0")/.." || exit 1

lint() {
  local script failures=0 args
  if ! command -v shellcheck >/dev/null; then
    echo "FAIL  shellcheck: not installed (brew install shellcheck, or apt install shellcheck)"
    return 1
  fi
  for script in get.sh bin/coh bin/*.sh agents/*.sh install.sh release/*.sh dashboard/*.sh skills/co*/*.sh tests/*.sh tests/fakes/*; do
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

# The test files run the panes' program: built once here, not by each of them.
# shellcheck source=dashboard/binary.sh
source dashboard/binary.sh
if [[ ! -x $program ]]; then dashboard/build.sh || { echo "FAIL  run.sh: couldn't build the panes' program"; exit 1; }; fi

results=$(mktemp -d) && [[ -n $results && -d $results ]] || { echo "FAIL  run.sh: mktemp -d gave no folder"; exit 1; }
trap 'rm -rf "$results"' EXIT
names=() pids=() failed=()
at_once=$(( $(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 2) / 2 ))
(( at_once >= 1 )) || at_once=1
# start <name> <command>...: runs it in the background once there is room, its
# output and exit status kept for later.
start() {
  local name=$1 i=${#names[@]}; shift
  while (( $(jobs -rp | wc -l) >= at_once )); do sleep 0.1; done
  { "$@"; echo $? >"$results/$i.status"; } >"$results/$i" 2>&1 &
  pids+=($!)
  names+=("$name")
}

if [[ $# -eq 0 ]]; then
  start shellcheck lint
  start rust rust
  for file in tests/test-*.sh; do start "$file" bash "$file"; done
else
  for name in "$@"; do start "tests/test-$name.sh" bash "tests/test-$name.sh"; done
fi

for i in "${!names[@]}"; do
  wait "${pids[$i]}"
  status=$(cat "$results/$i.status" 2>/dev/null || echo "without a status")
  cat "$results/$i"
  before=${#failed[@]}
  while IFS= read -r line; do failed+=("${line#FAIL  }"); done < <(grep '^FAIL  ' "$results/$i")
  # A test file that broke before it could name a check still counts.
  if [[ $status != 0 && ${#failed[@]} -eq $before ]]; then
    echo "FAIL  ${names[$i]}: exited $status"
    failed+=("${names[$i]}: exited $status")
  fi
done

echo
if [[ ${#failed[@]} -eq 0 ]]; then echo "all checks passed"; exit 0; fi
echo "${#failed[@]} failed:"
printf '  %s\n' "${failed[@]}"
exit 1
