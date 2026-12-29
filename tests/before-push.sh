#!/usr/bin/env bash
# The quick checks of a commit before it's pushed, in about a minute: ShellCheck on every script, the Rust lints if the panes'
# program changed, the checks that read the whole repo, and those of what changed, the nearest first (tests/touched.py). CI runs
# all of it, so what there is no time for is left to that.
#
#   tests/before-push.sh [<commit> [<since>]]    HEAD, and what changed since the last push of this branch
#   tests/before-push.sh --install               have git run it before each push of Claude's in this repo, in all its worktrees.
#                                                .claude/settings.json does that when a session of Claude's begins
#   tests/before-push.sh --hook                  what git then runs, with a line for each branch or tag on stdin
#
# It checks the commit itself, in a clone that is gone afterwards: nothing that isn't committed counts. And with main merged in,
# as CI does it (.github/as-merged.sh).
set -euo pipefail
cd "$(dirname "$0")/.."

# In the repo's own hooks folder, and not by git's core.hooksPath: that would hold for each repo that a session clones too, and
# run what is in there. The hook asks nothing of a push in a terminal of one's own.
if [[ ${1:-} == --install ]]; then
  hook="$(git rev-parse --path-format=absolute --git-common-dir)/hooks/pre-push"
  if [[ -n $(git config --get core.hooksPath || true) ]] || { [[ -e $hook ]] && ! grep -qF 'tests/before-push.sh --install' "$hook"; }; then
    echo "This repo has git hooks of the user's own, so no quick checks run by themselves: run tests/before-push.sh before each push."
    exit 0
  fi
  mkdir -p "${hook%/*}"
  new=$(mktemp "$hook.XXXXXX")
  cat >"$new" <<'EOF'
#!/bin/sh
# From tests/before-push.sh --install: a push of Claude's goes out only after its quick checks. Your own never asks them.
[ "${CLAUDECODE:-}" = 1 ] || exit 0
top=$(git rev-parse --show-toplevel) && [ -x "$top/tests/before-push.sh" ] || exit 0
exec "$top/tests/before-push.sh" --hook
EOF
  # Into its place at once: a push may read it meanwhile.
  chmod 755 "$new"; mv -f "$new" "$hook"
  exit 0
fi
if [[ ${1:-} == --hook ]]; then
  # "<local ref> <commit> <remote ref> <what's there>". Not for a tag, whose checks are the release's, nor to delete a branch.
  while read -r _ commit ref there; do
    [[ $ref == refs/heads/* && $commit == *[!0]* ]] || continue
    if [[ $there != *[!0]* ]] || ! git cat-file -e "$there" 2>/dev/null; then there=""; fi
    if ! tests/before-push.sh "$commit" ${there:+"$there"} </dev/null >&2; then
      printf '\nNot pushed: %s failed its quick checks, as said above. CI would fail too. Fix them, commit, and push again.\nOne test file alone: tests/run.sh <name>. All of these: tests/before-push.sh\n' "${commit:0:7}" >&2
      exit 1
    fi
  done
  exit 0
fi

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
# What cargo built for the last of these is used again, in a folder apart from the worktree's own: cargo goes by the time of the
# files, and would take one's program for the other's. So is the worktree's program, if it's that of these sources.
printf '/dashboard/target\n' >>.git/info/exclude
mkdir -p "$here/dashboard/target/before-push" dashboard/bin
ln -s "$here/dashboard/target/before-push" dashboard/target
# shellcheck source=dashboard/binary.sh
source dashboard/binary.sh
if [[ -x $here/dashboard/bin/${program##*/} ]]; then cp "$here/dashboard/bin/${program##*/}" "$program"
else dashboard/fetch.sh >/dev/null 2>&1 || true; fi

# tests <argument>...: tests/run.sh with those, into $temp/said. In a process group of its own, for that trap. What hangs is ended.
tests() {
  local status=0 began=$SECONDS
  set -m
  nice -n 10 tests/run.sh "$@" >"$temp/said" 2>&1 &
  run=$!
  set +m
  while kill -0 "$run" 2>/dev/null; do
    if (( SECONDS - began > ${COH_SECONDS:-35} + 50 )); then
      kill -KILL -- "-$run"; echo "FAIL  before-push.sh: something hangs, and was ended after $((SECONDS - began)) s" >>"$temp/said"; break
    fi
    sleep 0.5
  done
  wait "$run" 2>/dev/null || status=$?
  run=""
  return "$status"
}
status=0 note=""
tests --touched "$since" "$main" || status=$?
ran=$(sed -nE 's/^([0-9]+) checks of.*/\1/p' "$temp/said")
if [[ $status != 0 ]]; then
  # On a busy machine one may only have been too slow. So a few that failed get a second try, by themselves.
  failed=()
  while IFS= read -r name; do failed+=("$name"); done < <(sed '1,/^[0-9]* failed:$/d; s/^  //; s/: /:/; s/ /_/g' "$temp/said")
  if (( ${#failed[@]} >= 1 && ${#failed[@]} <= 3 )) && [[ " ${failed[*]}" != *" shellcheck:"* && " ${failed[*]}" != *" cargo_"* ]]; then
    cp "$temp/said" "$temp/first"
    if tests "${failed[@]}"; then status=0 note=" Only at its second try passed: ${failed[*]}"; else cp "$temp/first" "$temp/said"; fi
  fi
fi
if [[ $status == 0 ]]; then
  echo "$commit $main" >"$passed"
  echo "${commit:0:7} passed its quick checks, with main at ${main:0:7}, in $((SECONDS - began)) s: ShellCheck, and the ${ran:-0} checks nearest to the change. CI runs the rest.$note"
else grep -vE '^ok ' "$temp/said" || true; fi
exit "$status"
