#!/usr/bin/env bash
# The quick checks of a commit before it's pushed, in about a minute: the Rust lints if the panes' program changed, the checks that
# read the whole repo, and those of what changed, the nearest first (tests/touched.py). ShellCheck, and what there is no time for,
# aren't left out: the push goes out only after all checks have passed at GitHub too (tests/try.sh). Only one straight to main has no
# try, and gets them afterwards, in main's own CI.
#
#   tests/before-push.sh [<commit> [<since>]]    HEAD, and what changed since the last push of this branch
#   tests/before-push.sh --install               have git run it before each push of Claude's in this repo, in all its worktrees.
#                                                .claude/settings.json does that when a session of Claude's begins
#   tests/before-push.sh --hook [<remote>]       what git then runs, with a line for each branch or tag on stdin
#
# It checks the commit itself, in a clone that is gone afterwards: nothing that isn't committed counts. And with main merged in,
# as CI does it (tools/src/as_merged.rs). Whatever isn't done in time is left to GitHub, and said.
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
exec "$top/tests/before-push.sh" --hook "$@"
EOF
  # Into its place at once: a push may read it meanwhile.
  chmod 755 "$new"; mv -f "$new" "$hook"
  exit 0
fi
if [[ ${1:-} == --hook ]]; then
  # "<local ref> <commit> <remote ref> <what's there>". Not for a tag, whose checks are the release's, nor to delete a branch. And
  # a branch of tests/try.sh is there to be checked. No other may look like one: it would go out unchecked, and a try's runs never fail.
  checked=()
  while read -r from commit ref there; do
    [[ $ref == refs/heads/* && $commit == *[!0]* ]] || continue
    if [[ $ref == refs/heads/try/* ]]; then
      of=$(git rev-parse --verify --quiet "$commit^" || true)
      if [[ -n $of && $ref =~ ^refs/heads/try/([0-9a-f]{7})-[0-9]{10}$ && ${BASH_REMATCH[1]} == "${of:0:7}" && $(tools/run.sh tried --commit "$of") == "$commit" ]]; then continue; fi
      printf 'Not pushed: try/ is only for the branches that tests/try.sh makes by itself. Give %s another name\n' "${ref#refs/heads/}" >&2
      exit 1
    fi
    if [[ $there != *[!0]* ]] || ! git cat-file -e "$there" 2>/dev/null; then there=""; fi
    if ! HEEL_REMOTE=${2:-} tests/before-push.sh "$commit" ${there:+"$there"} </dev/null >&2; then
      printf '\nNot pushed: %s failed its quick checks, as said above. CI would fail too. Fix them, commit, and push again.\nOne test file alone: tests/run.sh <name>. All of these: tests/before-push.sh\n' "${commit:0:7}" >&2
      exit 1
    fi
    checked+=("$from $commit")
    # Main itself is checked as it is there.
    [[ $ref != refs/heads/main ]] || continue
    if ! tests/try.sh "$commit" ${2:+"$2"} </dev/null >&2; then
      printf '\nNot pushed: %s has not passed all checks at GitHub, as said above. Fix what failed, commit, and push again.\nOne test file alone: tests/run.sh <name>\n' "${commit:0:7}" >&2
      exit 1
    fi
  done
  # Over https git looks up only now what the name stands for, and would push a commit that came meanwhile, with nothing checked.
  for one in ${checked[@]+"${checked[@]}"}; do
    from=${one% *} commit=${one##* }
    is=$(git rev-parse --verify --quiet "$from^{commit}" || true)
    if [[ $is != "$commit" ]]; then
      printf '\nNot pushed: %s was checked, but %s is at %s by now, which git would push instead. Push again, and commit nothing while a push runs.\n' "${commit:0:7}" "${from#refs/heads/}" "${is:0:7}" >&2
      exit 1
    fi
  done
  exit 0
fi

# What git sets for a hook is about this repo, and not for the clone and the tests.
while read -r name; do unset "$name"; done < <(git rev-parse --local-env-vars)

here=$PWD began=$SECONDS
commit=$(git rev-parse --verify "${1:-HEAD}^{commit}")
# The remote that is pushed to, or else one that has a main.
main=""
while IFS= read -r remote; do
  if [[ -z $remote ]] || ! git show-ref --verify --quiet "refs/remotes/$remote/main"; then continue; fi
  git fetch --quiet "$remote" main 2>/dev/null || echo "note  main couldn't be fetched: it's checked with the one that was fetched last"
  main=$(git rev-parse --verify "refs/remotes/$remote/main")
  break
done < <(printf '%s\norigin\n' "${HEEL_REMOTE:-}"; git remote)
if [[ -z $main ]]; then echo "note  ${commit:0:7} wasn't checked: no remote here has a main to check it with"; exit 0; fi
if ! git merge-base "$main" "$commit" >/dev/null; then
  echo "note  ${commit:0:7} wasn't checked: it has nothing in common with main, like a branch of pictures"; exit 0
fi
# Once it's pushed, a message is public for good, and git writes a folder into that of a merge by itself: "Merge branch 'x' of /..."
if [[ ${HOME:-/} != / ]]; then
  names=$(git log --format='      %h %s' --fixed-strings --grep "$HOME" "$main..$commit")
  if [[ -n $names ]]; then
    printf "FAIL  these messages name your home folder. Write them anew, as with a rebase, and merge a branch by its name (origin/<branch>):\n%s\n" "$names"
    exit 1
  fi
fi
since=${2:-$(git rev-parse --verify --quiet '@{push}' || true)}
# A new branch, or one that was set back: then it's all that the branch has.
git merge-base --is-ancestor "${since:-none}" "$commit" 2>/dev/null || since=$(git merge-base "$main" "$commit")

# One that has passed needn't again. This file is the worktree's own.
passed=$(git rev-parse --path-format=absolute --git-path passed-before-push)
if grep -qsxF "$commit $main" "$passed" "${passed%/*}/passed-at-github"; then echo "${commit:0:7} has passed its quick checks already"; exit 0; fi

# The folder of this run, by a name of this script's own. What is ended and deleted at the end goes by it, so without one it stops
# here, before there is a trap. In "a=$(...) && ...", set -e wouldn't stop it.
folder=${TMPDIR:-/tmp} folder=${folder%/}
temp=$(mktemp -d "$folder/before-push.XXXXXXXXXX") || temp=""
readonly temp
# its_own: whether $temp is such a folder. Asked again each time before anything is ended or deleted: with an empty name, all that
# has "//" in its command would be taken for a part of this run, such as whatever has a web address there.
its_own() {
  local shape='^/(.+/)?before-push\.[A-Za-z0-9]{10}$'
  [[ $temp =~ $shape && -d $temp && ! -L $temp && -O $temp ]]
}
if [[ -z $temp || ! -d $temp ]] || ! its_own; then
  echo "FAIL  before-push.sh: mktemp -d gave no folder in $folder, so nothing was checked. Is the disk full, or TMPDIR a folder that isn't there?"
  exit 1
fi
run=""
# ours [<process>...]: those of them that still run, and all others of the run: its process group, what else has the temp folder in
# its command, as cleanup.sh --later and its like have a group of their own, and what any of these has started.
ours() {
  ps -axww -o pid=,ppid=,pgid=,stat=,command= | known="$*" run="${run:-none}" of="/${temp##*/}/" awk '
    BEGIN { n = split(ENVIRON["known"], list, " "); for (i = 1; i <= n; i++) known[list[i]] }
    $4 ~ /^Z/ { next }
    { parent[$1] = $2; if (($1 in known) || $3 == ENVIRON["run"] || index($0, ENVIRON["of"])) mine[$1] }
    END {
      do { more = 0; for (p in parent) if (!(p in mine) && (parent[p] in mine)) { mine[p]; more = 1 } } while (more)
      for (p in mine) print p
    }'
}
# end_all: first so that each check can still clear its folder away, and after a second for good.
end_all() {
  local all="" n
  for ((n = 0; n < 30; n++)); do
    its_own || break
    # shellcheck disable=SC2086  # a word for each
    all=$(ours $all)
    [[ -n $all ]] || break
    # shellcheck disable=SC2086
    if (( n == 0 )); then kill -TERM $all 2>/dev/null || true; elif (( n >= 10 )); then kill -KILL $all 2>/dev/null || true; fi
    sleep 0.1
  done
  run=""
}
# All that still runs goes first, also when this is stopped: in a folder that is gone, a check would find the real gh and herdr.
clean_up() {
  end_all
  its_own || return 0
  # A test that was ended can leave a folder there that lets nobody in. Only folders are changed for that, and find follows no link.
  find "$temp" -type d ! -perm -700 -exec chmod u+rwx {} \; 2>/dev/null || true
  rm -rf "$temp" || true
}
trap clean_up EXIT
trap 'exit 1' INT TERM HUP
git clone --quiet --shared --no-checkout "$here" "$temp/repo"
cd "$temp/repo"
git checkout --quiet --detach "$commit"
if ! git -c user.name=ci -c user.email=ci@localhost merge --quiet --no-edit "$main" >/dev/null 2>&1; then
  files=$(git diff --name-only --diff-filter=U | paste -sd ' ' -)
  echo "FAIL  main (${main:0:7}) can't be merged into ${commit:0:7}${files:+, because of $files}. Merge main into the branch first"
  exit 1
fi
# What cargo built for the last of these is used again, in a folder apart from the worktree's own: cargo goes by the time of the
# files, and would take one's program for the other's. So is the worktree's program, if it's that of these sources.
for of in dashboard tools; do
  printf '/%s/target\n' "$of" >>.git/info/exclude
  mkdir -p "$here/$of/target/before-push" "$of"
  ln -s "$here/$of/target/before-push" "$of/target"
done
mkdir -p dashboard/bin
# shellcheck source=dashboard/binary.sh
source dashboard/binary.sh
if [[ -x $here/dashboard/bin/${program##*/} ]]; then cp "$here/dashboard/bin/${program##*/}" "$program"
else dashboard/fetch.sh >/dev/null 2>&1 || true; fi

# tests <seconds> <argument>...: tests/run.sh with those, into $temp/said, for so long. In a process group of its own,
# to end what still runs then. What a test that is ended leaves behind is in $temp, and goes with it.
tests() {
  local status=0 last=$((SECONDS + $1 + $1 / 4 + 5)) limit=$1; shift
  set -m
  TMPDIR=$temp HEEL_LIMIT=$limit nice -n 10 tests/run.sh "$@" >"$temp/said" 2>&1 &
  run=$!
  set +m
  while kill -0 "$run" 2>/dev/null; do
    if (( SECONDS > last )); then break; fi
    sleep 0.5
  done
  if (( SECONDS <= last )); then wait "$run" 2>/dev/null || status=$?
  else
    # It should have stopped by itself. What it had said by then still holds.
    ! grep -q '^FAIL  ' "$temp/said" || status=1
    echo "not finished: tests/run.sh itself" >>"$temp/said"
  fi
  end_all
  return "$status"
}
# unfinished: what it had no time for, in a line.
unfinished() { sed -n 's/^not finished: //p' "$temp/said" | paste -sd, - | sed 's/,/, /g'; }

status=0 notes=() limit=${HEEL_LIMIT:-55}
tests "$limit" --touched "$since" "$main" || status=$?
ran=$(sed -nE 's/^([0-9]+ of the [0-9]+) checks that go with this change ran$/\1/p' "$temp/said")
late=$(unfinished)
if [[ $status != 0 ]]; then
  # On a busy machine one may only have been too slow. So a few that failed get a second try, by themselves.
  failed=()
  while IFS= read -r name; do failed+=("$name"); done < <(sed '1,/^[0-9]* failed:$/d; s/^  //; s/: /:/; s/ /_/g' "$temp/said")
  if (( ${#failed[@]} >= 1 && ${#failed[@]} <= 3 )) && [[ " ${failed[*]}" != *" cargo_"* ]]; then
    cp "$temp/said" "$temp/first"
    if tests "$((limit < 30 ? limit : 30))" "${failed[@]}"; then
      again=$(unfinished)
      if [[ -z $again ]]; then status=0; notes+=("passed only at the second try: ${failed[*]}")
      else
        # It did fail once, and nothing says that it can pass.
        cp "$temp/first" "$temp/said"; echo "note  the second try had no time for $again" >>"$temp/said"
      fi
    else cp "$temp/first" "$temp/said"; fi
  fi
fi
if [[ $status == 0 ]]; then
  [[ -n $late ]] || echo "$commit $main" >"$passed"
  echo "${commit:0:7} passed its quick checks, with main at ${main:0:7}, in $((SECONDS - began)) s: ${ran:-none of the} checks that go with the change, the nearest first"
  [[ -z $late ]] || echo "note  not finished in the time, and left to GitHub: $late"
  [[ ${#notes[@]} -eq 0 ]] || printf 'note  %s\n' "${notes[@]}"
else grep -vE '^ok ' "$temp/said" || true; fi
exit "$status"
