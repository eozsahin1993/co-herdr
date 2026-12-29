#!/usr/bin/env bash
# For perf.yml, the only checks that a pull request from this repo runs itself: whether the others ran at the push of its last
# commit, $HEAD_SHA of $HEAD_REF. For the pull request they show as skipped, which counts as green, so without this nobody would
# see that nothing was checked. There is no run for a branch from before CI ran at a push, for a push with [skip ci] in any of
# its commits, for one by a workflow, and when GitHub loses it. How the run went is its own to say. Needs GH_TOKEN, to read actions.
set -euo pipefail

found=0
for wait in 0 5 10 15 30; do  # one may only be late
  sleep "$wait"
  found=$(gh run list --workflow checks.yml --event push --branch "$HEAD_REF" --commit "$HEAD_SHA" --json databaseId --jq length) \
    || { echo "::error::Can't tell whether the checks ran at the push of ${HEAD_SHA:0:7}: gh failed, as said above. Run this job again."; exit 1; }
  [[ $found == 0 ]] || { echo "the checks ran at the push of ${HEAD_SHA:0:7}"; exit 0; }
done
echo "::error::No checks ran at the push of ${HEAD_SHA:0:7}, so nothing was checked. Merge main into $HEAD_REF, or add an empty commit if it has main already, without [skip ci] in any commit, and push that."
exit 1
