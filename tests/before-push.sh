#!/usr/bin/env bash
# The quick checks of a commit before it's pushed, in about a minute: ShellCheck on every script, the Rust lints if the panes'
# program changed, the checks that read the whole repo, and those of what changed, the nearest first (tests/touched.py). CI runs
# all of it, so what there is no time for is left to that.
#
#   tests/before-push.sh [<commit> [<since>]]    HEAD, and what changed since the last push of this branch
#
# .githooks/pre-push runs it when Claude pushes. It checks the commit itself, in a clone that is gone afterwards: nothing that
# isn't committed counts. And with main merged in, as CI does it (.github/as-merged.sh).
set -euo pipefail
cd "$(dirname "$0")/.."
# What git sets for a hook is about this repo, and not for the clone and the tests.
while read -r name; do unset "$name"; done < <(git rev-parse --local-env-vars)

here=$PWD began=$SECONDS
commit=$(git rev-parse --verify "${1:-HEAD}^{commit}")
git fetch --quiet origin main 2>/dev/null || echo "note  main couldn't be fetched: it's checked with the one that was fetched last"
main=$(git rev-parse --verify refs/remotes/origin/main)
since=${2:-$(git rev-parse --verify --quiet '@{push}' || true)}
# A new branch, or one that was set back: then it's all that the branch has.
git merge-base --is-ancestor "${since:-none}" "$commit" 2>/dev/null || since=$(git merge-base "$main" "$commit")

# One that has passed needn't again. This file is the worktree's own.
passed=$(git rev-parse --path-format=absolute --git-path passed-before-push)
if grep -qxF "$commit $main" "$passed" 2>/dev/null; then echo "${commit:0:7} has passed its quick checks already"; exit 0; fi

temp=$(mktemp -d) && [[ -n $temp && -d $temp ]]
run=""
# All that still runs goes first, also when this is stopped: in a folder that is gone, a check would find the real gh and herdr.
trap '[[ -z $run ]] || kill -KILL -- "-$run" 2>/dev/null || true; rm -rf "$temp"' EXIT
trap 'exit 1' INT TERM HUP
git clone --quiet --shared --no-checkout "$here" "$temp/repo"
cd "$temp/repo"
git checkout --quiet --detach "$commit"
if ! git -c user.name=ci -c user.email=ci@localhost merge --quiet --no-edit "$main" >/dev/null 2>&1; then
  echo "FAIL  main (${main:0:7}) can't be merged into ${commit:0:7}, because of $(git diff --name-only --diff-filter=U | paste -sd ' ' -). Merge main into the branch first"
  exit 1
fi
# What cargo has built is used again, and so is the program, if it's that of these sources.
printf '/dashboard/target\n' >>.git/info/exclude
mkdir -p "$here/dashboard/target" dashboard/bin
ln -s "$here/dashboard/target" dashboard/target
# shellcheck source=dashboard/binary.sh
source dashboard/binary.sh
if [[ -x $here/dashboard/bin/${program##*/} ]]; then cp "$here/dashboard/bin/${program##*/}" "$program"
else dashboard/fetch.sh >/dev/null 2>&1 || true; fi

# In a process group of its own, for that. Nothing begins after a while, and what hangs is ended.
status=0
set -m
nice -n 10 tests/run.sh --touched "$since" "$main" >"$temp/said" 2>&1 &
run=$!
set +m
while kill -0 "$run" 2>/dev/null; do
  if (( SECONDS - began > ${COH_SECONDS:-40} + 50 )); then
    kill -KILL -- "-$run"; echo "FAIL  before-push.sh: something hangs, and was ended after $((SECONDS - began)) s" >>"$temp/said"; break
  fi
  sleep 0.5
done
wait "$run" 2>/dev/null || status=$?
if [[ $status == 0 ]]; then
  echo "$commit $main" >"$passed"
  ran=$(sed -nE 's/^([0-9]+) checks of.*/\1/p' "$temp/said")
  echo "${commit:0:7} passed its quick checks, with main at ${main:0:7}, in $((SECONDS - began)) s: ShellCheck, and the ${ran:-0} checks nearest to the change. CI runs the rest"
else grep -vE '^ok ' "$temp/said" || true; fi
exit "$status"
