#!/usr/bin/env bash
# skills/heel-watch/wait-agent.sh, with the real git. The rest of it is in dashboard/src/wait_agent/tests/.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

wait_agent="$root/skills/heel-watch/wait-agent.sh"
idle="⏵⏵ auto mode on (shift+tab to cycle)"

settled_when_its_turn_is_over() {
  agent w1 feat-x idle; claude_screen w1 "⏺ Done." "$idle"
  passes "$wait_agent" feat-x; equals "$out" "feat-x settled"
}

wrong_calls_print_the_usage() {
  exits 2 "$wait_agent"; exits 2 "$wait_agent" --next; exits 2 "$wait_agent" feat-x --nonsense
  has "usage: wait-agent.sh"
}

# with_commit <command>: waits with --commit, while the agent runs that in its turn.
with_commit() {
  worktree feat/x; cd "$path" || exit 1; agent w1 feat-x idle
  # The wait looks at the commit first, then waits for the turn: do the work there.
  mkdir "$T/bin"
  printf '#!/usr/bin/env bash\n[[ $* != *--timeout* ]] || { %s; }\nexec "%s/tests/fakes/herdr" "$@"\n' "$1" "$root" >"$T/bin/herdr"
  chmod +x "$T/bin/herdr"
  PATH="$T/bin:$PATH" passes "$wait_agent" feat-x --commit
}
commit_lists_the_new_commits() { with_commit 'git commit -q --allow-empty -m "the fix"'; has "feat-x done"; has "the fix"; }

# It may have ended its turn with a question: that must not go unheard. Nor that it left something behind.
commit_returns_for_a_turn_without_one() { with_commit :; equals "$out" "feat-x settled, without a new commit and a clean tree"; }
commit_says_if_the_tree_isnt_clean() { with_commit 'git commit -q --allow-empty -m "half"; echo x >more'; equals "$out" "feat-x settled, without a new commit and a clean tree"; }

# As after an update, before the new program is there. Whoever waits is told so, and how to get it.
without_the_program_it_fails_and_says_so() {
  local heel="$T/heel"; mkdir -p "$heel/dashboard"; cp -R "$root"/{bin,agents,skills} "$heel/"; cp -R "$root"/dashboard/{*.sh,Cargo.*,src} "$heel/dashboard/"
  agent w1 feat-x idle; HEEL_PANES_URL="file://$T/none" exits 1 "$heel/skills/heel-watch/wait-agent.sh" feat-x
  lacks "settled"; has "isn't published yet"
}

no_such_agent_is_an_error() { exits 1 "$wait_agent" feat-x; has "no live agent named feat-x"; }

check settled_when_its_turn_is_over
check wrong_calls_print_the_usage
check commit_lists_the_new_commits
check commit_returns_for_a_turn_without_one
check commit_says_if_the_tree_isnt_clean
check without_the_program_it_fails_and_says_so
check no_such_agent_is_an_error
finish
