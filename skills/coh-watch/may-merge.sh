#!/usr/bin/env bash
# Whether a coordinator may merge a topic's pull request now. Run it from inside
# the repo right before every merge, with the commit you did the final check on.
#
#   may-merge.sh <branch> <checked commit>
#
# It prints the settings in force and the user's rules, then one line per finding, and exits 1 if any of them is a "no":
#   no   why it may not be merged
#   if   something only you know: merge only if it's so
#   yes  the pull request, and the option that merges that commit and no later one
# Without a yes, the coordinator's hook lets no merge through.
# That the user wrote to the lead since the coordinator did is a no, whether that lead is still there or not. It goes by what
# the lead's hook wrote down (turn.sh). For a lead without that hook it's an if. So is what they answered to its questions.
set -euo pipefail

[[ $# -eq 2 ]] || { echo "usage: may-merge.sh <branch> <checked commit>" >&2; exit 2; }
branch=$1
die() { echo "no   $*"; exit 1; }
checked=$(git rev-parse --verify --quiet "$2^{commit}") || die "$2 is no commit here: fetch, and check the branch again. If it's from a fork, the user merges it, on GitHub"
here=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=bin/installed.sh
source "$here/../../bin/installed.sh"
# shellcheck source=skills/coh-watch/turn.sh
source "$here/turn.sh"
settings_sh="$here/../coh-settings/settings.sh"

may=true
no() { echo "no   $*"; may=false; }

merge=$("$settings_sh" get Merge) || die "can't read the project's settings"
"$settings_sh" line --rules || die "can't read the project's settings"
# What the user said about this one, as topic.sh keeps it.
of_topic() { git config --get "branch.$branch.$1" || true; }
asked=$(of_topic coordReviewWords) told=$(of_topic coordMergeWords) why=$(of_topic coordHoldWhy)
if [[ $(of_topic coordReview) == you ]]; then
  if [[ -n $asked ]]; then no "the user reviews it, as they said: \"$asked\". Wait for their word, then: topic.sh $branch merge '<their words>'"
  elif [[ $merge == me ]]; then
    no "it's marked for the user's review, but not with the words they asked for that in. If they did, wait for their word. If they never did: topic.sh $branch unreview"
  else no "the user reviews it: wait for their word, then: topic.sh $branch merge '<their words>'"; fi
elif [[ $merge != me && -z $told ]]; then
  no "the project's Merge setting is you, and nobody wrote down that the user wants this one merged. If they told you or its lead: topic.sh $branch merge '<their words>'"
fi
[[ $(of_topic coordHold) != true ]] || no "on hold: ${why:-the user is talking with its lead}"
waits=$(of_topic coordWaits)
if [[ -n $waits ]]; then
  case $("$here/waiting.sh" --facts | awk -F'\t' -v branch="$branch" '$1 == branch { print $3 }') in
    merged|over) ;;
    *) no "it waits until $waits is merged. If it needs to wait no longer: topic.sh $branch go" ;;
  esac
fi
same=""
if ! git show-ref --verify --quiet "refs/heads/$branch"; then
  same=$(git for-each-ref --contains "$checked" --format='%(refname:short)' refs/heads | paste -sd, -)
  echo "if   it's no topic of yours that has another name here: there is no branch $branch here, and a review or a hold goes along with a new name${same:+. With that commit: $same}"
fi

# A word of the user to a lead is about each branch that its worktree has had. Their word that this one can be merged ends
# that, if it came later. For any other lead that they wrote to, only you know that it has nothing to do with this.
lead=${branch//\//-} word=$(of_topic coordMergeWhen)
[[ $word =~ ^[0-9]+$ ]] || word=0
while IFS=$'\t' read -r had name when line; do
  if [[ -z $name ]] || (( when <= word )); then continue; fi
  if [[ $name == "$lead" || " $had " == *" $branch "* ]]; then
    no "$line. Ask the lead what came of it, with herdr agent prompt: that ends this, if its hook is still there. So does the user's word that it can be merged: topic.sh $branch merge '<their words>'"
  else echo "if   that isn't about this topic: $name has ${had// /, }, and $line"; fi
done <<<"$(turn_talks)"
# What they answered to a question of its own, in its pane, it has gone on with. Only the words can tell whether they are against this.
while IFS=$'\t' read -r had name when line; do
  if [[ -z $name ]] || (( when <= word )); then continue; fi
  if [[ $name == "$lead" || " $had " == *" $branch "* ]]; then echo "if   this says nothing against merging: $line"; fi
done <<<"$(turn_answers)"
# An agent without the hook that can be a lead of this: one with that name, wherever it is, or in a worktree that has had
# this branch, whatever it's called. The worktree is that of its workspace, as its shell can be in any folder.
common=$(git rev-parse --path-format=absolute --git-common-dir)
if all=$({ herdr agent list && herdr workspace list; } 2>/dev/null | jq -rs --arg repo "$common" '
    (.[1].result.workspaces | arrays | map({key: .workspace_id, value: (.worktree // {})}) | from_entries) as $of
    | .[0].result.agents | arrays | "answered", (.[] | $of[.workspace_id // ""] as $its | select(($its.repo_key // $repo) == $repo)
      | [.name // "-", .pane_id // "-", $its.checkout_path // .cwd // "-"] | join("\t"))' 2>/dev/null) && [[ -n $all ]]; then
  while IFS=$'\t' read -r name pane tree; do
    [[ -n $tree ]] && [[ $name == "$lead" || ( $name != *-coord && $name != *-general ) ]] || continue
    if [[ $name != "$lead" ]]; then
      [[ " $(turn_branches "$tree" "$(basename "$tree")") " == *" $branch "* ]] || continue
      # With the lead's own hook there, this is none.
      file=$(turn_find "$(basename "$tree")"); if [[ -n $file ]] && turn_hooks "$file"; then continue; fi
    fi
    file=$(turn_find "$name"); if [[ -n $file ]] && turn_hooks "$file"; then continue; fi
    if [[ $name == - ]]; then echo "if   the user hasn't written to the agent in pane $pane since you did: it's in a worktree of this topic, without a hook that writes that down. Look with: herdr pane read $pane"
    else echo "if   the user hasn't written to $name since you did: it has no hook that writes that down, so look with wait-agent.sh $name --now"; fi
  done <<<"$all"
else echo "if   the user hasn't written to the lead of this topic since you did: herdr doesn't answer, so nobody knows whether there is one without a hook"; fi

# A fork's branch can have the same name: that's not this topic's.
pull=$(gh pr list --state open --head "$branch" --json number,headRefOid,isDraft,isCrossRepository \
  --jq '(map(select(.isCrossRepository != true)) + .)[0] // empty | "\(.number) \(.headRefOid) \(.isDraft // false) \(.isCrossRepository // false)"') || die "can't read the pull requests"
[[ -n $pull ]] || die "no open pull request from $branch"
read -r number head draft fork <<<"$pull"
[[ $fork != true ]] || die "pull request #$number is from a fork, which nothing here can check by its branch: the user reviews and merges it, on GitHub. Tell them so"
[[ $draft != true ]] || no "pull request #$number is a draft"
if [[ -n $told ]]; then
  at=$(of_topic coordMergeAt)
  if [[ $at == "$head" ]]; then echo "if   they said to merge this one, not only that they like it: \"$told\""
  else echo "if   their word covers what came after it: they said \"$told\" at ${at:0:7}, and now it's at ${head:0:7}"; fi
fi
# What review.sh of the coh-review skill has kept: only it writes these down.
passed=$(git config --get "branch.$branch.coordChecked" || true)
[[ $passed == "$checked" ]] || no "no final check has passed ${checked:0:7}${passed:+, only ${passed:0:7}}: have a subagent run the coh-review skill's review.sh check $branch, and do what it says"
if [[ $("$settings_sh" get Review) != none ]]; then
  # git takes it along to a new name.
  reviewed="" of=""
  while read -r name; do
    [[ -n $reviewed || -z $name ]] || { reviewed=$(git config --get "branch.$name.coordReviewed" || true); of=$name; }
  done <<<"$branch"$'\n'"${same//,/$'\n'}"
  if [[ $of == "$branch" && -n $reviewed && $reviewed != "$checked" ]] && git merge-base --is-ancestor "$checked" "$reviewed" 2>/dev/null; then
    # That review doesn't stand for this one: what came after can have taken back just what was wrong here.
    back=""
    [[ $(git rev-parse --verify --quiet "refs/heads/$branch") == "$checked" ]] || back="its lead sets it back here too, with: git reset --keep ${checked:0:7}. Then "
    no "the review of $branch was of ${reviewed:0:7}, a later commit that it was set back from: ${back}have ${checked:0:7} reviewed with the coh-review skill"
  elif [[ -z $reviewed ]] || ! git merge-base --is-ancestor "$reviewed" "$checked" 2>/dev/null; then
    no "no review of $branch is known${reviewed:+, only one of ${reviewed:0:7}, a commit it no longer has}: its lead, or a subagent of yours if it has none, has it reviewed with the coh-review skill"
  fi
fi
[[ $head == "$checked" ]] || no "pull request #$number is at ${head:0:7}, not at ${checked:0:7}, which you checked: check what's new"

# The latest run of each workflow on that commit, as watch-ci.sh waits for them. Another branch can have the commit too, and
# its run may have been ended by its next push: that's not this one's.
# A workflow that has only skipped runs, and none for the push, is told as "unchecked", with its id.
runs_on_it() {
  gh run list "$@" --commit "$head" --limit 100 --json workflowName,workflowDatabaseId,event,headBranch,status,conclusion,databaseId --jq '
    group_by(.workflowName)[] | [group_by([.event, .headBranch])[] | max_by(.databaseId) | .result = if .status == "completed" then .conclusion else .status end]
      | if all(.[]; .result == "skipped" and .event != "push") then .[:1][] | .result = "unchecked" else .[] end
      | [.result, .workflowDatabaseId // .workflowName, .workflowName, .headBranch // ""] | map(tostring) | join("\t")'
}
runs=$(runs_on_it --branch "$branch") || die "can't read the CI runs"
renamed=false
if [[ -z $runs ]]; then
  # The branch may have had another name when they ran.
  runs=$(runs_on_it) || die "can't read the CI runs"
  if [[ -z $runs ]]; then echo "if   the repo has no CI for this change: no run on ${head:0:7}"
  else
    renamed=true
    echo "if   $(cut -f4 <<<"$runs" | sort -u | paste -sd, - | sed 's/,/, /g') is an earlier name of $branch: CI ran on ${head:0:7} only there"
  fi
fi
default=$(git symbolic-ref --quiet --short refs/remotes/origin/HEAD 2>/dev/null || echo origin/main)
while IFS=$'\t' read -r result id workflow on; do
  case $result in
    ""|success|skipped|neutral) ;;
    unchecked)
      # Many never have anything to do for a topic, as those for tags, releases or bots. But one that lately ran for a commit's
      # push and for its pull request both, on some branch, does its work at the push, and here it didn't.
      at_push=$(gh run list --workflow "$id" --limit 100 --json event,headBranch,headSha --jq "map(select(.headBranch != \"${default#origin/}\"))"'
        | any(group_by([.headBranch, .headSha])[]; map(.event) | contains(["push"]) and contains(["pull_request"]))') || die "can't read the CI runs"
      [[ $at_push != true ]] || no "CI checked nothing in $workflow: all of it was skipped, and it didn't run at the push of ${head:0:7}. Its lead adds a commit, without [skip ci], and pushes that. If that changes nothing, the user merges it, on GitHub" ;;
    *)
      $renamed || on=""
      no "CI isn't green: $workflow is $result${on:+, on $on}" ;;
  esac
done <<<"$runs"

# The coordinator's hook, bin/guard.sh, lets no merge through without this mark.
marks="$data/state/may-merge"
rm -f "$marks/$head"
$may || exit 1
mkdir -p "$marks"; find "$marks" -type f -mmin +60 -delete; : >"$marks/$head"
echo "yes  pull request #$number, with --match-head-commit $head"
