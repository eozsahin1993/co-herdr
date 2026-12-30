# shellcheck shell=bash
# Sourced by may-merge.sh: how CI went on a commit. handover.sh, which has moved into the program, sees the same with `Went` in
# dashboard/src/shared/ci.rs.

# ci_runs <branch> <commit>: the latest run of each workflow there, one for each event, as watch-ci.sh waits for them. Each a line,
# with tabs: how it went, the workflow's id, its name, and the branch it ran on. Fails if GitHub can't say.
#
# Another branch can have the commit too, and its run may have been ended by its next push: that's not this one's. Only if none ran
# on this branch, those of others are told, as it may have had another name then. But never those of a branch whose name begins
# with try/, on which a commit is checked before it's pushed: a run there ends as a success whatever has failed in it.
# If there are only such, or this one has such a name itself, all it says is "tried": see ci_tried.
#
# A workflow that has only skipped runs, and none for the push, is told as "unchecked".
ci_runs() {
  local runs query
  if [[ $1 == try/* ]]; then echo tried; return; fi
  # shellcheck disable=SC2016  # the $names are jq's
  query='
    map(select(.headBranch // "" | startswith("try/") | not)) as $its
    | if $its == [] and . != [] then "tried" else $its
      | group_by(.workflowName)[] | [group_by([.event, .headBranch])[] | max_by(.databaseId) | .result = if .status == "completed" then .conclusion else .status end]
      | if all(.[]; .result == "skipped" and .event != "push") then .[:1][] | .result = "unchecked" else .[] end
      | [.result, .workflowDatabaseId // .workflowName, .workflowName, .headBranch // ""] | map(tostring) | join("\t") end'
  on_it() { gh run list "$@" --limit 100 --json workflowName,workflowDatabaseId,event,headBranch,status,conclusion,databaseId --jq "$query"; }
  runs=$(on_it --branch "$1" --commit "$2") || return 1
  if [[ -z $runs ]]; then runs=$(on_it --commit "$2") || return 1; fi
  [[ -z $runs ]] || printf '%s\n' "$runs"
}
# ci_tried <branch> <commit>: what that "tried" means, and what to do then.
ci_tried() {
  if [[ $1 == try/* ]]; then echo "CI says nothing on a branch called try/...: each run there ends as a success, whatever failed in it. Give $1 another name with git branch -m, and push that"
  else echo "CI hasn't run on $1 at ${2:0:7}, only on a try of it, where a run ends as a success, whatever failed in it. Wait for its own with watch-ci.sh $1"; fi
}
