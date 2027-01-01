#!/usr/bin/env bash
# All checks of a commit at GitHub, before it's pushed to its own branch: on a branch try/<commit>-<time>, which is gone
# afterwards. So nothing red gets to a topic's branch, and what fails only on Linux is seen before.
#
#   tests/try.sh [<commit> [<remote>]]    HEAD, and origin. It fails unless all of it is green. tests/before-push.sh --hook, which
#                                         git runs before a push of Claude's, runs it after the quick checks
#
# That branch starts the same workflows as a push of the commit's own, and each sees for itself whether anything of its own has
# changed. But there a failed job doesn't fail its run (continue-on-error), as GitHub writes the user a mail for each run that
# failed. So what counts here is how each job went, and not only the run.
set -euo pipefail
cd "$(dirname "$0")/.."
# What git sets for a hook is about the push that waits, and not for the ones here.
while read -r name; do unset "$name"; done < <(git rev-parse --local-env-vars)

commit=$(git rev-parse --verify "${1:-HEAD}^{commit}") remote=${2:-origin}
short=${commit:0:7}
refuse() { printf 'FAIL  try: %s\nA person can push it all the same, in a terminal of their own: git push\n' "$1"; exit 1; }

# The workflows that a push of any branch starts, by their files in that commit. A branch of pictures has none.
expected="" mails=""
while IFS= read -r file; do
  text=$(git show "$commit:$file")
  [[ $text == *$'\n  push:\n    branches: [\'**\']'* ]] || continue
  expected+="$file"$'\n'
  [[ $text == *"continue-on-error: \${{ startsWith(github.ref, 'refs/heads/try/') }}"* ]] || mails=$file
done < <(git ls-tree --name-only "$commit" .github/workflows/ | grep '\.yml$' || true)
[[ -n $expected ]] || exit 0
[[ -z $mails ]] || refuse "$mails is from before there were tries, so each failure would be a mail to the user. Merge main into the branch first"

main=$(git ls-remote "$remote" refs/heads/main | cut -f1) || refuse "$remote can't be reached, so nothing was checked at GitHub"
if [[ -z $main ]]; then echo "note  $short wasn't tried at GitHub: $remote has no main to check it with"; exit 0; fi
passed=$(git rev-parse --path-format=absolute --git-path passed-at-github)
# "<tree> <check>" for each that failed in a try of those files: if it passes later without a change, it fails by chance.
files=$(git rev-parse "$commit^{tree}") by_chance=${passed%/*}/failed-at-github
if grep -qxF "$commit $main" "$passed" 2>/dev/null; then echo "$short has passed all checks at GitHub already"; exit 0; fi

command -v gh >/dev/null || refuse "this needs gh, to see how the checks went at GitHub: https://cli.github.com"
url=$(git remote get-url --push "$remote" 2>/dev/null || echo "$remote")
about=$(gh repo view "$url" --json nameWithOwner,isFork --jq '"\(.nameWithOwner) \(.isFork)"') || refuse "gh can't read $url, as said above"
read -r repo fork <<<"$about"
if [[ $fork == true ]]; then echo "note  $short wasn't tried at GitHub: $repo is a fork, and its pull request runs the checks"; exit 0; fi

now=$(date +%s)
# Its own commit there, so that nothing of a try is shown for the real one.
tried=$(tools/run.sh tried --commit "$commit")
branch=try/$short-$now
# Those that a killed one has left. No try takes an hour.
old=()
while read -r _ ref; do
  if [[ $ref =~ ^refs/heads/try/[0-9a-f]{7}-([0-9]{10})$ ]] && (( now - BASH_REMATCH[1] > 3600 )); then old+=("$ref"); fi
done < <(git ls-remote "$remote" 'refs/heads/try/*' 2>/dev/null)
if (( ${#old[@]} )); then git push --quiet "$remote" --delete "${old[@]}" >/dev/null 2>&1 || true; fi

pushed=false said=$(mktemp)
# Its runs go on without the branch. To end them could be one more mail.
clean_up() {
  rm -f "$said"
  if $pushed && ! git push --quiet "$remote" --delete "$branch" >/dev/null 2>&1; then echo "note  $branch couldn't be deleted: a later try does that"; fi
}
trap clean_up EXIT
trap 'exit 1' INT TERM HUP
# In the background, or it would only notice at the end of it that it's to stop.
pause() { sleep "$1" >/dev/null 2>&1 & wait $! || true; }

echo "$short goes to GitHub as $branch first, where all checks run. That takes about 4 minutes: run git push in the background, or give it 10"
pushed=true
# GitHub's offer to open a pull request for it is for nobody.
git push --quiet "$remote" "$tried:refs/heads/$branch" 2>"$said" || refuse "$branch couldn't be pushed: $(cat "$said")"

began=$SECONDS failed=0 runs=""
while :; do
  pause "${HEEL_TRY_EVERY:-10}"
  minutes=$(( (SECONDS - began) / 60 ))
  if runs=$(gh api "repos/$repo/actions/runs?event=push&branch=$branch&head_sha=$tried&per_page=100" \
    --jq '.workflow_runs[] | [.id, .status, .html_url, .path, .conclusion] | @tsv' 2>"$said"); then
    failed=0
    missing=$(grep -vxF "$(cut -f4 <<<"$runs")" <<<"${expected%$'\n'}" | paste -sd, - || true)
    if [[ -n $missing ]]; then
      (( SECONDS - began < ${HEEL_TRY_START:-180} )) || refuse "GitHub hasn't started $missing for $branch. It starts nothing for a commit with [skip ci] in its message"
    elif ! cut -f2 <<<"$runs" | grep -qvx completed; then break; fi
  else
    failed=$((failed + 1))
    (( failed < 6 )) || refuse "GitHub doesn't say how the checks went: $(head -1 "$said")"
  fi
  (( minutes < ${HEEL_TRY_MINUTES:-30} )) || refuse "the checks at GitHub aren't done after $minutes minutes: $(cut -f3 <<<"$runs" | paste -sd ' ' -)"
done

# what_failed <run>: what the failed jobs of that run said, without the checks that passed and the commands of the steps. Of each at
# most 100 lines, and the beginning of a long one: all that a terminal has shown can be in one.
what_failed() {
  gh run view "$1" -R "$repo" --log-failed 2>&1 </dev/null | sed $'s/\033\\[[0-9;?]*[A-Za-z]//g' | LC_ALL=C tr -d '\000-\010\013-\037\177' | awk -F '\t' '
    function flush(  i) { for (i = (n > 100 ? n - 99 : 1); i <= n; i++) print "  " substr(lines[i], 1, 300); n = 0 }
    { job = NF > 2 ? $1 : ""; line = $0; if (NF > 2) { sub(/^[^\t]*\t[^\t]*\t/, "", line); sub(/^[^ ]*Z /, "", line) } }
    job != last { flush(); held = 0; quiet = 0; if (job != "") print job ":"; last = job }
    line ~ /^##\[group\]/ { quiet = 1 }
    line ~ /^##\[endgroup\]/ { quiet = 0; next }
    quiet { next }
    line ~ /^ok / { n -= held; held = 0; next }           # with what it had said itself
    { lines[++n] = line; held = line ~ /^      / ? held + 1 : 0 }
    END { flush() }'
}
red=""
while IFS=$'\t' read -r id _ link workflow ended; do
  workflow=${workflow##*/} workflow=${workflow%.yml}
  jobs=$(gh api "repos/$repo/actions/runs/$id/jobs?per_page=100" --jq '.jobs[] | [.conclusion, .name] | @tsv') || refuse "GitHub doesn't say how $workflow went: $link"
  bad=$(grep -vE $'^(success|skipped|neutral)\t' <<<"$jobs" | tr '\t' ' ' | paste -sd, - | sed 's/,/, /g' || true)
  [[ -n $bad ]] || grep -q $'^success\t' <<<"$jobs" || bad="none of its jobs ran"
  # As one that was cancelled before its last job began.
  [[ -n $bad || $ended == success ]] || bad="the run is ${ended:-without a result}"
  [[ -n $bad ]] || continue
  red+="${red:+, }$workflow"
  printf 'FAIL  %s at GitHub, with main at %s merged in: %s\n%s\n' "$workflow" "${main:0:7}" "$bad" "$link"
  what_failed "$id" | tee "$said"
  names=$(sed -n 's/^  FAIL  //p' "$said" | sort -u)
  while IFS= read -r name; do echo "$files $name"; done <<<"${names:-$workflow: $bad}" >>"$by_chance"
done <<<"$runs"
if [[ -n $red ]]; then
  echo "If that has nothing to do with the change, push once more: what passes then is named as one that fails by chance"
  exit 1
fi

echo "$commit $main" >>"$passed"
names=$(sed -n "s/^$files //p" "$by_chance" 2>/dev/null | sort -u || true)
if [[ -n $names ]]; then
  echo "note  failed in a try of these same files before, and passed now. Unless main has changed that, it fails by chance: fix it, or name it in your report"
  while IFS= read -r name; do echo "        $name"; done <<<"$names"
fi
echo "$short passed all checks at GitHub, with main at ${main:0:7} merged in, in $(( (SECONDS - began + 30) / 60 )) minutes:"
cut -f3 <<<"$runs" | sed 's/^/  /'
