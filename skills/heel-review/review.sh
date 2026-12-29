#!/usr/bin/env bash
# What a reviewer of a topic reads, all in one go. As every reviewer needs it, it's also what makes the
# user's report say `reviewing`, and in the end what keeps the commit as reviewed: nobody has to say so.
#
#   review.sh diff [<branch>]     for a lead's reviewer: the commits and the diff, as they are here
#   review.sh check <branch>      for the coordinator's final check: the same as pushed, with the pull request
#   review.sh done <id> <verdict> ends it with ok or fix, or with none if there was no answer. In Claude
#                                 Code hook.sh does that. Elsewhere the reviewer: `diff` and `check` say so
#
# While it runs, the lead's pane has a label in herdr, with the reviewer's process: the report believes
# it only as long as that one lives, and herdr drops it after two hours. Each has a label of its own.
#
# What stays is in git's config, and goes with the branch. Each is the full id of a commit, so it's no
# longer true once there is a new one. The report, may-merge.sh and others read them, only this writes them:
#   branch.<branch>.coordReviewed   a lead's reviewer has reviewed it, whatever it found
#   branch.<branch>.coordChecked    it passed the final check
#   branch.<branch>.coordSentBack   its final check found something to fix
# And one that is the folder of a worktree, without the path to it:
#   branch.<branch>.coordLead       whose lead had it reviewed, if it isn't checked out there: so sweep.sh knows whose it is
set -euo pipefail
here=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=bin/installed.sh
source "$here/../../bin/installed.sh"
# shellcheck source=skills/heel-watch/turn.sh
source "$here/../heel-watch/turn.sh"
open="$data/state/reviews"   # one file for each that runs

usage() { sed -n '5,8p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//' >&2; exit 2; }
die() { echo "review.sh: $*" >&2; exit 1; }
label() { herdr pane report-metadata "$1" --source heel-review "${@:2}" >/dev/null 2>&1; }

if [[ ${1:-} == "done" ]]; then
  [[ $# -eq 3 && $2 =~ ^[0-9]+-[0-9]+$ && $3 =~ ^(ok|fix|none)$ ]] || usage
  file="$open/$2.json"
  [[ -r $file ]] || die "no review $2 runs"
  { read -r kind; read -r repo; read -r branch; read -r commit; read -r pane; } \
    < <(jq -r '.kind, .repo, .branch, .commit, .pane' "$file")
  if [[ -n $pane ]]; then
    label "$pane" --clear-token "review_$2" || true
    herdr pane report-metadata "$pane" --source "$old_label" --clear-token "review_$2" >/dev/null 2>&1 || true  # begun before the new name
  fi
  # note <JSON>: into its file.
  note() { jq -c --argjson more "$1" '. + $more' "$file" >"$file.new" && mv "$file.new" "$file"; }
  # Without an answer it's over, but its reviewer may still go on and give one: then that counts. The file goes with its process.
  if [[ $3 == none ]]; then note '{"ended": true}'; exit 0; fi
  note "{\"said\": \"$3\"}"   # until git has it
  in_repo() { git -C "$repo" "$@" 2>/dev/null; }
  get() { in_repo config --get "branch.$branch.$1" || true; }
  # config <args>: another git may have the file locked for a moment. A recent git waits a second for that itself, each
  # time: with that, all tries would take longer than Claude Code gives the hook.
  config() {
    local status _
    for _ in {1..25}; do
      status=0; in_repo -c core.configLockTimeout=0 config "$@" || status=$?
      [[ $status -ne 0 && $status -ne 5 ]] || return 0   # 5: what is to be taken out isn't there
      sleep 0.2
    done
    die "git's config can't be written, so the verdict isn't kept yet"
  }
  # The branch as this kind of review reads it: as pushed, or as it is here. The other one can be ahead, or set back.
  refs=("refs/heads/$branch" "refs/remotes/origin/$branch")
  [[ $kind == diff ]] || refs=("refs/remotes/origin/$branch" "refs/heads/$branch")
  tip=$(in_repo rev-parse --verify --quiet "${refs[0]}" || in_repo rev-parse --verify --quiet "${refs[1]}" || true)
  on_branch() { [[ -n $tip ]] && in_repo merge-base --is-ancestor "$1" "$tip"; }
  # A review of an older commit can end after that of a newer one: the newer one stays, if it's still on the branch.
  keep() {
    local has; has=$(get "$1")
    if [[ -n $has && $has != "$commit" ]] && on_branch "$has"; then
      if in_repo merge-base --is-ancestor "$commit" "$has" || ! on_branch "$commit"; then return 0; fi
    fi
    config "branch.$branch.$1" "$commit"
  }
  drop() { [[ $(get "$1") != "$commit" ]] || config --unset-all "branch.$branch.$1"; }
  # A branch that is gone, here and on GitHub, leaves nothing behind.
  if in_repo rev-parse --verify --quiet "$commit^{commit}" >/dev/null; then
    case $kind-$3 in
      diff-*) keep coordReviewed ;;
      check-ok) keep coordChecked; drop coordSentBack ;;
      check-fix) keep coordSentBack; drop coordChecked ;;
    esac
  fi
  rm -f "$file"
  exit 0
fi

[[ $# -ge 1 && $# -le 2 && ${1:-} =~ ^(diff|check)$ && ${2:-} != -* ]] || usage
kind=$1 branch=${2:-$(git branch --show-current)}
[[ -n $branch && ( $kind == diff || $# -eq 2 ) ]] || usage
git check-ref-format --branch "$branch" >/dev/null 2>&1 || die "$branch is no name of a branch"
default=$(git symbolic-ref --quiet --short refs/remotes/origin/HEAD 2>/dev/null || true)
default=${default#origin/}; default=${default:-main}
# One of a stack goes into the one below it.
into=$(gh pr view "$branch" --json baseRefName --jq '.baseRefName // empty' 2>/dev/null) || into=""
here_too=$(git rev-parse --verify --quiet "refs/heads/$branch" || true)
if git remote get-url origin >/dev/null 2>&1; then
  for name in "$default" $into; do git fetch -q origin "+refs/heads/$name:refs/remotes/origin/$name" 2>/dev/null || true; done
  git fetch -q origin "+refs/heads/$branch:refs/remotes/origin/$branch" 2>/dev/null || true
fi
pushed=$(git rev-parse --verify --quiet "refs/remotes/origin/$branch" || true)
# The final check is of what would be merged: without a remote, or before a push, that is what is here.
if [[ $kind == check ]]; then commit=${pushed:-$here_too}; else commit=${here_too:-$pushed}; fi
[[ -n $commit ]] || die "there is no branch $branch, here or on GitHub"
[[ -z $into ]] || ! git rev-parse --verify --quiet "refs/remotes/origin/$into" >/dev/null || default=$into
base=$(git rev-parse --verify --quiet "refs/remotes/origin/$default" || git rev-parse --verify --quiet "refs/heads/$default") \
  || die "can't find the default branch $default"
tree=$(git worktree list --porcelain | awk -v ref="branch refs/heads/$branch" '/^worktree /{at = substr($0, 10)} $0 == ref {print at}')

if [[ $kind == diff ]]; then
  # The lead has its file in its own worktree, wherever it has gone to work: its reviewer and its workers know that too. That is where
  # sweep.sh looks, not in a clone.
  lead_tree=$(turn_tree "${TURN_FILE:-}") || lead_tree=$(git rev-parse --show-toplevel)
  if [[ $tree != "$lead_tree" ]]; then git -C "$lead_tree" config "branch.$branch.coordLead" "$(basename "$lead_tree")" 2>/dev/null || true; fi
fi

# The lead's pane: the agent that kickoff named after the branch, or else one in its worktree.
pane=$(herdr agent list 2>/dev/null | jq -r --arg name "${branch//\//-}" --arg tree "${tree:-/nowhere}" \
  '.result.agents | (map(select(.name == $name)) + map(select(.cwd == $tree)))[0].pane_id // empty' 2>/dev/null) || pane=""
[[ $kind == diff || -z $pane || ${HERDR_PANE_ID:-} != "$pane" ]] \
  || die "the final check is the coordinator's: a lead has its change reviewed with: review.sh diff $branch"

# The agent's own process: the label ends with it. Claude Code names it. For any other, the one right below its pane's shell.
agent=${CLAUDE_PID:-}
if [[ ! $agent =~ ^[0-9]+$ ]]; then
  agent=""
  shell=$(herdr pane process-info --pane "${HERDR_PANE_ID:-none}" 2>/dev/null | jq -r '.result.process_info.shell_pid // empty' 2>/dev/null) || shell=""
  at=$$
  while [[ -n $shell && -n $at && $at -gt 1 ]]; do
    up=$(ps -o ppid= -p "$at" | tr -d ' ') || break
    [[ $up != "$shell" ]] || { agent=$at; break; }
    at=$up
  done
fi

id="${agent:-0}-$RANDOM$RANDOM"
mkdir -p "$open"
# What was left by one that was killed.
for old in "$open"/*.json; do
  was=${old##*/}; was=${was%%-*}
  [[ ! -e $old || $was == 0 ]] || kill -0 "$was" 2>/dev/null || rm -f "$old"
done
jq -n --arg kind "$kind" --arg branch "$branch" --arg commit "$commit" --arg pane "$pane" --arg by "${HERDR_PANE_ID:-}" \
  --arg repo "$(git rev-parse --path-format=absolute --git-common-dir)" '$ARGS.named + {at: (now * 1000 | floor)}' >"$open/$id.json"
[[ -n $agent && -n $pane ]] && label "$pane" --token "review_$id=$agent $kind ${commit:0:12}" --ttl-ms 7200000 \
  || echo "note: the report won't show that this runs. Go on without it."

echo "Review $id: $branch at $commit, against $default"
echo "The last line of your answer, as plain text: verdict: ok, if nothing has to be fixed before this is merged."
echo "Otherwise: verdict: fix"
[[ -n ${HEEL_REVIEW_HOOK:-} ]] || echo "Then, as your last command: $here/review.sh done $id ok (or fix)"
if [[ $kind == diff && -n $tree && -n $(git -C "$tree" status --porcelain 2>/dev/null) ]]; then
  echo "note: $tree has changes that aren't committed. They aren't in this review."
fi
if [[ $kind == check ]]; then
  [[ -z $here_too || $here_too == "$commit" ]] || echo "note: the branch here is at ${here_too:0:12}, which isn't what was pushed"
  reviewed=$(git config --get "branch.$branch.coordReviewed" || true)
  echo "Reviewed by the lead's reviewer: ${reviewed:-nothing}"
  echo; echo "=== The pull request"
  gh pr view "$branch" --json number,title,body,isDraft --jq '"#\(.number) \(.title)\(if .isDraft then " (draft)" else "" end)\n\n\(.body // "")"' 2>/dev/null \
    || echo "can't be read, or there is none"
  echo; echo "=== Its checks"
  gh pr view "$branch" --json statusCheckRollup --jq '[.statusCheckRollup[]? | "\(.name // .context): \(.conclusion // .state // "" | if . == "" then "not finished" else . end)"] | join("\n")
    | if . == "" then "none" else . end' 2>/dev/null || echo "can't be read. The workflow runs may be: gh run list --commit $commit"
fi
echo; echo "=== Commits"; git log --oneline --no-decorate "$base..$commit"
echo; echo "=== Files"; git diff --stat "$base...$commit"
lines=$(git diff "$base...$commit" | wc -l)
if (( lines > 2500 )); then echo; echo "The diff has $((lines)) lines. Read it in parts: git diff $base...$commit -- <file>"
else echo; echo "=== Diff"; git diff "$base...$commit"; fi
