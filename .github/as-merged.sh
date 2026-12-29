#!/usr/bin/env bash
# For the workflows, right after the checkout: what a push to a branch is checked as, which is with main merged in, as
# GitHub itself does it for a pull request. Some mistakes only show in that merge. Elsewhere it does nothing.
#
#   .github/as-merged.sh [<path>...]    with paths as git takes them, it also writes touched=true or touched=false to
#                                       $GITHUB_OUTPUT: whether anything there is changed by this branch, or on main by this push
#
# For the steps after it, $HEEL_SINCE is the commit that a branch's changes are since. There is none for main and a release, where
# all is to be checked: if two topics clash on main, the next push there, about something else, must not look green.
#
# The jobs of a run have to agree on what they check, also when main moves on meanwhile. So it's main as it was at the
# push, by $PUSHED_AT and the time of its commits. That holds as only GitHub's merges go to main, which are made when they get
# there: a commit made earlier and pushed straight to main during a run could be in some of its jobs only. $BEFORE is what main was
# before a push to it. Both are in the env of the workflows that need them.
set -euo pipefail

# get <what>...: that, with all of the history, of which the checkout has only the last commit.
get() {
  if [[ $(git rev-parse --is-shallow-repository) == true ]]; then set -- --unshallow "$@"; fi
  git fetch --quiet --no-tags "$@"
}
from=""
case $GITHUB_EVENT_NAME:$GITHUB_REF in
  push:refs/heads/main)
    if [[ $# -gt 0 ]]; then get origin "$GITHUB_SHA"; from=$(git rev-parse --verify --quiet "${BEFORE:-}^{commit}" || true); fi ;;
  push:refs/heads/*)
    get origin "$GITHUB_SHA" +refs/heads/main:refs/remotes/origin/main
    main=$(git rev-list -1 --first-parent --min-age="${PUSHED_AT:?}" origin/main)
    [[ -n $main ]] || { echo "::error::can't tell what main was at the push, $PUSHED_AT"; exit 1; }
    if ! git -c user.name=ci -c user.email=ci@localhost merge --quiet --no-edit "$main" >/dev/null 2>&1; then
      files=$(git diff --name-only --diff-filter=U | paste -sd ' ' -)
      echo "::error::Nothing was checked: main (${main:0:7}) can't be merged into this branch${files:+, because of $files}. Merge main into it, and push that."
      exit 1
    fi
    echo "checked with main at ${main:0:7} merged in"
    from=$(git merge-base "$main" HEAD) ;;
  pull_request:*)
    get origin "$GITHUB_SHA"; from=$(git rev-parse HEAD^1) ;;
esac
[[ -z $from || $GITHUB_REF == refs/heads/main ]] || echo "HEEL_SINCE=$from" >>"$GITHUB_ENV"
[[ $# -gt 0 ]] || exit 0
# In doubt, as after a push by hand to run it, all counts as changed.
touched=true
if [[ -n $from ]] && git diff --quiet "$from" HEAD -- "$@"; then touched=false; fi
echo "touched=$touched" | tee -a "$GITHUB_OUTPUT"
