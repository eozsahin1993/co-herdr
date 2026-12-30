#!/usr/bin/env bash
# agents/: that the scripts take all they know about an agent from its file there. A copy of the repo gets a second one,
# "other", a stand-in: no real agent works this way. The program knows only the kinds that it was built with. That it goes by agents/
# too is checked in Rust, with made-up kinds: dashboard/src/tests/agents.rs says where.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# with_other: the copy, in $copy, with the project's leads and workers on "other".
with_other() {
  copy="$T/copy"; mkdir "$copy"
  cp -R "$root/agents" "$root/bin" "$root/skills" "$root/dashboard" "$copy/"
  cat >"$copy/agents/other.sh" <<'OTHER'
agent_name=Other
agent_check_model() { [[ $2 != cold ]] || { echo "Other has no effort cold"; return 1; }; }
agent_clean_env() { :; }
OTHER
  by_hand Agent other
}

# Its file alone was enough once. With what the program starts another kind is tested in dashboard/src/lead/ and start/.
one_that_the_program_doesnt_know_starts_nothing() {
  with_other
  exits 1 "$copy/skills/heel-kickoff/start-lead.sh" fix/x
  has "doesn't work with the agent other yet, only with: "; has "Nothing was started: change Agent in the settings of app"
  not_called "worktree create"; not_called "agent start"
  worktree feat/x; workspace w1 "$path" feat-x working; agent w1 feat-x working
  cd "$path" || exit 1
  HERDR_WORKSPACE_ID=w1 exits 1 "$copy/skills/heel-kickoff/start-worker.sh" tests
  has "doesn't work with the agent other yet, only with: "; has "Nothing was started: change Agent in the settings of app"
  not_called "tab create"; not_called "agent start"
}

check one_that_the_program_doesnt_know_starts_nothing
finish
