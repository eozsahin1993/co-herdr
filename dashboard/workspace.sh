# shellcheck shell=bash
# shellcheck disable=SC2034  # what it sets is for the script that sources it
# Sourced by open.sh, show.sh, bin/coh and the coh skill's start.sh: the ready-made
# panes, and which coordinator a herdr workspace belongs to.

# shellcheck source=agents/load.sh
source "$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../agents/load.sh"

# Each is `coh <name>` in any terminal, and /coh <name> in Claude. To add one: its name
# here, its class in dashboard.py, what it needs in pane.sh, its place beside a coordinator in
# open.sh, and its name in the coh skill's SKILL.md.
tiles="report usage"
is_tile() { [[ -n ${1:-} && " $tiles " == *" $1 "* ]]; }
# All the panes there can be beside a coordinator, by their names in herdr. The terminal is
# just a shell, and opens only when asked for.
beside_it="terminal $tiles"
is_beside_it() { [[ -n ${1:-} && " $beside_it " == *" $1 "* ]]; }

# find_coordinator <workspace id>: sets claude (its pane, or nothing if that isn't clear), dir (its
# folder) and no_repo (true or false). If it fails, why says what's wrong.
find_coordinator() {
  local ws=$1 space found
  claude="" dir="" no_repo=false why=""
  [[ -n $ws ]] || { why="run this in a terminal inside herdr"; return 1; }
  space=$(herdr workspace list | jq -ec --arg ws "$ws" '.result.workspaces[] | select(.workspace_id == $ws)') \
    || { why="herdr doesn't know workspace $ws"; return 1; }
  # The coordinator's agent is <name>-coord. If herdr lost that name, it's the only agent of its kind there.
  # The main checkout of a repo named like my-coord has such a label too, but is no coordinator's.
  found=$(herdr agent list | jq -ec --arg ws "$ws" --arg kind "$coordinator_agent" --argjson space "$space" '
    [.result.agents[] | select(.workspace_id == $ws)] as $all
    | [$all[] | select((.name // "") | endswith("-coord"))] as $named
    | [$all[] | select(.agent == $kind)] as $claudes
    | ($space.label // "") as $label
    | ($space.worktree.is_linked_worktree == false and $label == ($space.worktree.checkout_path // "" | split("/") | last)) as $main
    | {coordinator: ($named != [] or ($main | not) and ($label == "coordinator" or ($label | endswith("-coord")))),
       pane: ((if ($named | length) == 1 then $named elif ($claudes | length) == 1 then $claudes else [] end)[0].pane_id // "")}') \
    || { why="herdr didn't list the agents"; return 1; }
  [[ $(jq .coordinator <<<"$found") == true ]] || { why="this isn't a coordinator's workspace: run it in a terminal in one"; return 1; }
  claude=$(jq -r .pane <<<"$found")
  if [[ $(jq '.worktree.is_linked_worktree == true' <<<"$space") == true ]]; then
    dir=$(jq -r .worktree.checkout_path <<<"$space")
  else  # in place: the folder the coordinator, or else a pane of ours, was opened in
    no_repo=true
    dir=$(herdr pane list --workspace "$ws" | jq -r --arg claude "$claude" '.result.panes
      | [(.[] | select($claude != "" and .pane_id == $claude)), (.[] | select(.label == "report")), (.[] | select(.label == "usage"))
         | .cwd // empty][0] // empty') || dir=""
  fi
  dir=$(cd "${dir:-/nowhere}" 2>/dev/null && pwd -P) || { why="can't tell which folder this coordinator works in"; return 1; }
}
