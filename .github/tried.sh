#!/usr/bin/env bash
# For the first job of each workflow that a push starts, after as-merged.sh: whether the try before that push (tests/try.sh) has
# checked exactly this already. Then the other jobs have nothing to do, and the run is green by that. It writes green=true or
# green=false to $GITHUB_OUTPUT.
#
#   .github/tried.sh --commit <commit>    makes the commit that a try of that one pushes, and prints it
#
# That one is on top of it, with the same files and message, and always the same. GitHub shows what ran for a commit wherever that
# commit is, so with the real one a try that was refused would leave its red mark on the pull request.
#
# It's green only by a try of this very commit with the same main, whose run of this same workflow passed in each of its jobs. The
# run's own word isn't enough, as a failed job doesn't fail it there. In doubt it's false, and all runs as usual: also for a push
# without a try, when GitHub doesn't answer, on main, for a version and for a pull request. Needs GH_TOKEN and $PUSHED_AT.
set -euo pipefail

commit_of_a_try() {
  git log -1 --format=%B "$1" | GIT_AUTHOR_NAME=try GIT_AUTHOR_EMAIL=try@localhost GIT_AUTHOR_DATE="1800000000 +0000" \
    GIT_COMMITTER_NAME=try GIT_COMMITTER_EMAIL=try@localhost GIT_COMMITTER_DATE="1800000000 +0000" git commit-tree -p "$1" "$1^{tree}"
}
if [[ ${1:-} == --commit ]]; then commit_of_a_try "$(git rev-parse --verify "$2^{commit}")"; exit 0; fi

green=false
trap 'echo "green=$green" >>"$GITHUB_OUTPUT"' EXIT
[[ $GITHUB_EVENT_NAME == push && $GITHUB_REF == refs/heads/* && $GITHUB_REF != refs/heads/main && $GITHUB_REF != refs/heads/try/* ]] || exit 0

file=${GITHUB_WORKFLOW_REF%%@*} file=${file#"$GITHUB_REPOSITORY/"}
# main_at <seconds>: what main was then, as as-merged.sh has it.
main_at() { git rev-list -1 --first-parent --min-age="$1" origin/main; }
main=$(main_at "${PUSHED_AT:?}")
[[ -n $main ]] || exit 0
tried=$(commit_of_a_try "$GITHUB_SHA")

# Each with the last moment that is surely before its push: the time in its name, by the clock of the one who pushed, or that of
# its run. If main is still what it was then, it was checked with that.
if ! tries=$(gh api "repos/$GITHUB_REPOSITORY/actions/runs?event=push&head_sha=$tried&per_page=100" --jq '.workflow_runs[]
  | select(.path == "'"$file"'" and .conclusion == "success" and (.head_branch | test("^try/[0-9a-f]{7}-[0-9]{10}$")))
  | [.id, ([(.head_branch[-10:] | tonumber), (.created_at | fromdateiso8601)] | min), .html_url] | @tsv'); then
  echo "::notice::GitHub doesn't say whether a try has checked this already, so all of it runs"; exit 0
fi
while IFS=$'\t' read -r id at link; do
  [[ -n $id && $(main_at "$at") == "$main" ]] || continue
  passed=$(gh api "repos/$GITHUB_REPOSITORY/actions/runs/$id/jobs?per_page=100" \
    --jq '[.jobs[].conclusion] | all(. == "success" or . == "skipped") and any(. == "success")') || continue
  [[ $passed == true ]] || continue
  green=true
  said="Nothing runs a second time: all of it has passed for ${GITHUB_SHA:0:7} with main at ${main:0:7}, in the try before this push: $link"
  echo "::notice::$said"; echo "$said" >>"${GITHUB_STEP_SUMMARY:-/dev/null}"
  exit 0
done <<<"$tries"
