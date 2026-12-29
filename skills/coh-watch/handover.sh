#!/usr/bin/env bash
# What a lead tells the coordinator at the end of a turn that the coordinator began: in fixed fields, and
# checked, as the coordinator goes by it. Not a message to the user: that is the lead's last message.
#
#   handover.sh ready      the topic is done, and its pull request can have the final check
#   handover.sh answered   it asked something, or for something without a pull request: the last message has it
#   handover.sh stuck      it can't go on by itself
#
# The fields go in as lines on stdin, each as long as it needs to be, but at most 800 characters:
#
#   handover.sh ready <<'END'
#   user: what the user can see or do now, in plain words, as it's passed on to them
#   tested: what you ran, with the results, and what you didn't run
#   review: what the review found, and what you did about it
#   open: what the user or the coordinator should decide or know, or: nothing
#   END
#
# `ready` needs user, tested and review; `stuck` needs user, and open for what's in the way. It looks up
# the pull request, the commit, CI and the reviewed commit itself. For `ready` they have to be
# right: all is committed and pushed, CI is green, or there is none, and the branch was reviewed, unless
# the project's Review setting is none. If not, it says what's missing, and nothing was handed over.
set -euo pipefail
here=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=skills/coh-watch/turn.sh
source "$here/turn.sh"

usage() { sed -n '5,21p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2; exit 2; }
die() { echo "handover.sh: $*. Nothing was handed over" >&2; exit 1; }
[[ $# -eq 1 && $1 =~ ^(ready|answered|stuck)$ ]] || usage
state=$1
[[ -z ${HERDR_COORD_WORKER:-} ]] || die "you are a worker: your last message is what your lead gets, whole"
[[ ! -t 0 ]] || usage

fields=$(jq -Rsc 'reduce split("\n")[] as $line ({};
    ($line | capture("^\\s*(?<key>user|tested|review|open):\\s*(?<text>.*)$")? // null) as $new
    | if $new then .at = $new.key | .fields[$new.key] += $new.text
      elif .at then .fields[.at] += "\n" + $line
      elif $line | test("\\S") then .stray = (.stray // $line) else . end)
  | .fields = ((.fields // {}) | map_values(gsub("^\\s+|\\s+$"; "")) | with_entries(select(.value != "")))')
field() { jq -r --arg key "$1" '.fields[$key] // empty' <<<"$fields"; }
wrong=()
stray=$(jq -r '.stray // empty' <<<"$fields")
[[ -z $stray ]] || wrong+=("no field starts with: $stray. They are user:, tested:, review: and open:")
while read -r key length; do
  [[ -z $key ]] || wrong+=("$key has $length characters, and 800 is the most: the pull request can have more")
done < <(jq -r '.fields | to_entries[] | select(.value | length > 800) | "\(.key) \(.value | length)"' <<<"$fields")

# Whose it is: the hook's own file, or else, for an agent without hooks, by its pane.
file=${TURN_FILE:-}
if [[ -z $file ]]; then
  its=$(herdr agent list 2>/dev/null | jq -r --arg pane "${HERDR_PANE_ID:-}" '.result.agents[] | select(.pane_id == $pane and .name != null) | "\(.name)\t\(.cwd)"') || its=""
  [[ -n $its ]] || die "this isn't the pane of an agent that herdr has a name for"
  file=$(turn_file "${its%%$'\t'*}" "${its#*$'\t'}")
fi

facts=() review_setting="" head=""
fact() { facts+=("$1"); }
if tree=$(turn_tree "$file") && cd "$tree"; then
  review_setting=$("$here/../coh-settings/settings.sh" get Review 2>/dev/null) || review_setting=""
  branch=$(git branch --show-current)
  head=$(git rev-parse --verify --quiet HEAD) || head=""
  if [[ $state == ready ]]; then
    [[ -n $branch ]] || wrong+=("no branch is checked out here: git switch to yours")
    changed=$(git status --porcelain | wc -l)
    (( changed == 0 )) || wrong+=("$((changed)) files have changes that aren't committed: git status")
    if [[ $review_setting != none ]]; then
      reviewed=$(git config --get "branch.$branch.coordReviewed" || true)
      if [[ -n $reviewed ]] && [[ $reviewed != "$head" ]] && git merge-base --is-ancestor HEAD "$reviewed" 2>/dev/null; then
        wrong+=("the review was of ${reviewed:0:7}, a later commit that the branch was set back from: have ${head:0:7} reviewed")
      elif [[ -z $reviewed ]] || ! git merge-base --is-ancestor "$reviewed" HEAD 2>/dev/null; then
        wrong+=("no review of $branch is known${reviewed:+, only one of ${reviewed:0:7}, a commit it no longer has}: have its reviewer read it with the coh-review skill's review.sh diff")
      fi
    fi
  fi
  if [[ -n $branch && -n $(git remote) ]]; then
    # As may-merge.sh looks at them: a fork's branch can have the same name, and of each workflow only the last run counts.
    if ! pull=$(gh pr list --state open --head "$branch" --json number,headRefOid,isDraft,isCrossRepository \
      --jq 'map(select(.isCrossRepository != true))[0] // empty | "\(.number) \(.headRefOid) \(.isDraft // false)"' 2>/dev/null); then
      fact "GitHub couldn't be read, so neither pull request nor CI were checked"
      if [[ $state != ready ]]; then :
      elif ! pushed=$(git ls-remote origin "refs/heads/$branch" 2>/dev/null); then fact "nor whether it's pushed"
      elif pushed=${pushed%%[[:space:]]*}; [[ $pushed != "$head" ]]; then
        pushed=${pushed:0:7}
        wrong+=("$branch isn't pushed: it's at ${head:0:7} here, and at ${pushed:-no commit} in the remote")
      fi
    elif [[ -z $pull ]]; then
      [[ $state != ready ]] || wrong+=("there is no open pull request from $branch: open one, or hand over answered if this needs none")
    else
      read -r number pushed draft <<<"$pull"
      fact "#$number$([[ $draft != true ]] || echo ", a draft")"
      if [[ $state == ready ]]; then
        [[ $pushed == "$head" ]] || wrong+=("#$number is at ${pushed:0:7}, and the branch here at ${head:0:7}: push it")
        # One of which all was skipped, and that didn't run for the push, may have checked nothing: may-merge.sh finds that out.
        runs_on_it() {
          gh run list "$@" --commit "$pushed" --limit 100 --json workflowName,event,headBranch,status,conclusion,databaseId \
            --jq 'group_by(.workflowName)[] | [group_by([.event, .headBranch])[] | max_by(.databaseId) | .result = if .status == "completed" then .conclusion else .status end]
              | if all(.[]; .result == "skipped" and .event != "push") then .[:1][] | .result = "unchecked" else .[] end | "\(.result) \(.workflowName)"' 2>/dev/null
        }
        # The branch may have had another name when they ran.
        if ! runs=$(runs_on_it --branch "$branch") || { [[ -z $runs ]] && ! runs=$(runs_on_it); }; then
          fact "CI couldn't be read"
        elif [[ -z $runs ]]; then
          if (( $(date +%s) - $(git log -1 --format=%ct) < 120 )); then wrong+=("CI has no run for ${pushed:0:7} yet, which is new: wait for it with watch-ci.sh $branch in the background")
          else fact "no CI run"; fi
        else
          bad=false unchecked=false
          while read -r result workflow; do
            case $result in
              success|skipped|neutral) ;;
              unchecked) unchecked=true; fact "all of $workflow was skipped" ;;
              queued|in_progress|waiting|pending|requested) bad=true; wrong+=("CI still runs: $workflow. Wait for it with watch-ci.sh $branch in the background") ;;
              *) bad=true; wrong+=("CI isn't green: $workflow is $result") ;;
            esac
          done <<<"$runs"
          $bad || { $unchecked && [[ $runs != *success* ]]; } || fact "CI green"
        fi
      fi
    fi
  fi
  [[ -z $head ]] || fact "commit ${head:0:7}"
  if [[ $state == ready && -n ${reviewed:-} ]]; then
    after=$(git rev-list --count "$reviewed..HEAD" 2>/dev/null || echo 0)
    fact "reviewed at ${reviewed:0:7}$( (( after == 0 )) || echo ", $after commits ago")"
  fi
fi

need() { local key; for key in "$@"; do [[ -n $(field "$key") ]] || wrong+=("$key: is missing"); done; }
case $state in
  ready) need user tested; [[ $review_setting == none ]] || need review ;;
  stuck) need user open ;;
esac
if [[ ${#wrong[@]} -gt 0 ]]; then
  { echo "Nothing was handed over:"; printf -- '- %s\n' "${wrong[@]}"; } >&2
  exit 1
fi

said=$(jq -nc --arg state "$state" --argjson told "$fields" --arg none "$review_setting" --args '$told.fields + {state: $state, facts: $ARGS.positional}
  | if $none == "none" and $state == "ready" then .review = (.review // "none by an agent, as the project has it") else . end' ${facts[@]+"${facts[@]}"})
name=${file##*/}
# Without the hook, the last turn that is written down is from before, and says nothing about this one.
of='.'; turn_hooks "$file" || of='.turn = null'
# shellcheck disable=SC2016  # the $names are jq's
turn_change "$file" "$of"' | .agent = $agent | .role = "lead" | .handover = ($with + {at: now, turn: .turn.n, commit: $commit})' "$said" --arg commit "$head" --arg agent "${name%.json}" \
  || die "couldn't write $file"
echo "Handed over as $state$([[ ${#facts[@]} -eq 0 ]] || printf ': %s' "$(printf '%s · ' "${facts[@]}" | sed 's/ · $//')")"
echo "Now end your turn with your report in plain words, as your last message: the user reads it here."
