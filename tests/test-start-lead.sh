#!/usr/bin/env bash
# skills/heel-kickoff/start-lead.sh, with the real git and the hook of its lead. All else that it says and does is in
# dashboard/src/lead/tests/, in a made-up world, and what it does at the limit in test-queue.sh.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

start="$root/skills/heel-kickoff/start-lead.sh"

starts_a_lead_on_a_new_branch() {
  passes "$start" fix/login-timeout
  has "lead fix-login-timeout: branch fix/login-timeout from origin/main"
  has "permissions auto"
  called "agent start fix-login-timeout "
  equals "$(git -C "$HOME/.herdr/worktrees/app/fix-login-timeout" branch --show-current)" fix/login-timeout
}

# With the conversation that its hook wrote down.
a_lead_that_ended_can_go_on() {
  local turns="$repo/.git/worktrees/fix-x/turns" began='{"hook_event_name": "SessionStart", "source": "startup", "session_id": "abc-1"}'
  passes "$start" fix/x --model sonnet
  "$root/skills/heel-watch/hook.sh" <<<"$began"; [[ ! -e $turns/fix-x.json ]] || fail "without TURN_FILE it wrote to $turns"
  exits 1 "$start" fix/x --again w1; has "nothing says which conversation was fix-x's"
  TURN_FILE="$turns/fix-x.json" "$root/skills/heel-watch/hook.sh" <<<"$began"
  jq -nc --arg cwd "$HOME/.herdr/worktrees/app/fix-x" '{pane_id: "w1", cwd: $cwd, workspace_id: "wNew", tab_id: "t", runs: "", rect: {x: 0, y: 0, width: 300, height: 80}}' >"$FAKE/panes"
  bash -c 'source "$0"; turn_unknown "$1"' "$root/skills/heel-watch/turn.sh" "$turns/fix-x.json"  # its last turn couldn't be written down
  passes "$start" fix/x --again w1 --model opus; has "lead fix-x: continued in pane w1"
  called "herdr agent start fix-x --kind claude --pane w1 -- --resume abc-1 --permission-mode auto --model opus --settings $turns/fix-x.settings.json"
}

base_picks_the_branch_to_start_from() {
  git checkout -q -b feat/lower
  commit "$repo"
  git push -q origin feat/lower
  passes "$start" fix/x --base feat/lower
  equals "$(git rev-parse fix/x)" "$(git rev-parse feat/lower)"
}

check starts_a_lead_on_a_new_branch
check a_lead_that_ended_can_go_on
check base_picks_the_branch_to_start_from
finish
