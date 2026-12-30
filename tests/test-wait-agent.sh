#!/usr/bin/env bash
# skills/heel-watch/wait-agent.sh, and background-job.sh, which it shares
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

wait_agent="$root/skills/heel-watch/wait-agent.sh"
idle="⏵⏵ auto mode on (shift+tab to cycle)"

settled_when_its_turn_is_over() {
  agent w1 feat-x idle; claude_screen w1 "⏺ Done." "$idle"
  passes "$wait_agent" feat-x; equals "$out" "feat-x settled"
}

blocked_when_it_asks() { agent w1 feat-x blocked; passes "$wait_agent" feat-x; equals "$out" "feat-x blocked"; }

# Answered in its own pane: the wait doesn't say "blocked" again meanwhile.
next_waits_until_a_blocked_one_goes_on() {
  agent w1 feat-x blocked; echo "done" >"$FAKE/next-status"
  passes "$wait_agent" feat-x --next; equals "$out" "feat-x settled"
  called "herdr agent wait feat-x --until working --until idle --until done"
}

# answer.sh closes the question first, and only then sends the answer.
next_gives_an_answer_time_to_arrive() {
  agent w1 feat-x blocked; echo idle >"$FAKE/next-status"
  passes "$wait_agent" feat-x --next; equals "$out" "feat-x settled"
  called "herdr agent wait feat-x --until working --until blocked --timeout"
}

# A lead whose turn is over while it waits for a worker in the background.
waits_for_a_lead_that_waits_for_a_worker() {
  agent w1 feat-x idle; claude_screen w1 "⏺ The tests worker is at it." "⏵⏵ auto mode on · 1 shell · ↓ to manage"
  exits 1 "$wait_agent" feat-x; lacks settled
}

next_waits_for_a_new_turn_of_an_idle_one() {
  agent w1 feat-x idle; echo blocked >"$FAKE/next-status"
  passes "$wait_agent" feat-x --next; equals "$out" "feat-x blocked"
  called "herdr agent wait feat-x --until working --until blocked"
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

# It may have ended its turn with a question: that must not go unheard.
commit_returns_for_a_turn_without_one() { with_commit :; equals "$out" "feat-x settled, without a new commit and a clean tree"; }

# The fake says the agent is gone when asked to wait for its next turn.
waits_out_a_background_job() {
  agent w1 feat-x idle; claude_screen w1 "" "⏵⏵ auto mode on · 1 shell · ↓ to manage"
  exits 1 "$wait_agent" feat-x; equals "$out" "feat-x gone"
}

text_about_shells_on_the_screen_is_no_background_job() {
  agent w1 feat-x idle; claude_screen w1 "✻ Worked for 26s · done 12:24 PM · 1 shell still running" "$idle"
  passes "$wait_agent" feat-x; equals "$out" "feat-x settled"
}

# What a coordinator read at its start may have changed since.
a_coordinator_gets_the_settings_in_force_with_it() {
  worktree feat/x; ( cd "$path" && agent w1 feat-x idle ); "$root/skills/heel-settings/settings.sh" set Merge me >/dev/null
  passes "$wait_agent" feat-x; has "feat-x settled"; has "in force now: "; has "Merge me: the coordinator merges"
  passes "$wait_agent" feat-x --commit; has "Merge me"
  rm "$FAKE/agents"; ( cd "$path" && agent w1 feat-x blocked )
  passes "$wait_agent" feat-x; equals "$out" "feat-x blocked"
}
a_lead_that_waits_for_its_worker_does_not() {
  worktree feat/x; cd "$path" || exit 1; agent w1 feat-x-tests idle
  passes "$wait_agent" feat-x-tests; equals "$out" "feat-x-tests settled"
}

# As after an update, before the new program is there. The place that this one had can be what another topic waits for.
without_the_program_it_says_what_it_cant_tell() {
  local heel="$T/heel"; mkdir -p "$heel/dashboard"; cp -R "$root"/{bin,agents,skills} "$heel/"; cp -R "$root"/dashboard/{*.sh,Cargo.*,src} "$heel/dashboard/"
  worktree feat/x; ( cd "$path" && agent w1 feat-x idle )
  HEEL_PANES_URL="file://$T/none" passes "$heel/skills/heel-watch/wait-agent.sh" feat-x
  has "feat-x settled"; has "in force now: unknown"; has "what else can go on or start now: unknown, as that can't be looked up"
}

no_such_agent_is_an_error() { exits 1 "$wait_agent" feat-x; has "no live agent named feat-x"; }

# job <footer>: whether the shared check sees a job in that footer.
job() { claude_screen w1 "⏺ 1 shell still running" "$1"; shown; }
shown() { bash -c 'source "$1"; shows_background_job' _ "$root/skills/heel-watch/background-job.sh" <"$FAKE/screen-w1"; }
every_kind_of_footer() {
  local footer
  for footer in "⏵⏵ auto mode on · 4 shells · ⧉ A page · ↓ to manage" "⏵⏵ auto mode on · 3 background tasks" \
    "1 shell" "⏵⏵ auto mode on · 1 shell, 1 monitor · ↓ to manage" "⏵⏵ auto mode on · 1 background agent   " \
    $'\n  ⏵⏵ auto mode on · 4 background tasks · /tasks to see subagents' $'\n \n\n  ⏵⏵ auto mode on · 1 shell' \
    "⏵⏵ auto mode on · 4 background" $'⏵⏵ auto mode on\n\n  ◯ reviewer  · 1 shell' \
    $'a status line of the user\'s own\n  ⏵⏵ auto mode on · 1 shell'; do
    job "$footer" || fail "no job seen in: $footer"
  done
  for footer in "$idle" "⏵⏵ auto mode on · PR #1" "⏵⏵ auto mode on · ⧉ Fix 2 shells" "? for shortcuts" $'\n  ⏵⏵ auto mode on (shift+tab to cycle)'; do
    ! job "$footer" || fail "a job seen in: $footer"
  done
}

in_doubt_the_whole_screen_counts() {
  claude_screen w1 "⏵⏵ auto mode on · 1 shell · ↓ to manage" ""
  shown || fail "no job seen with nothing below the input box"
  screen w1 "⏵⏵ auto mode on · 1 shell · ↓ to manage"
  shown || fail "no job seen on a screen without an input box"
  screen w1 "app % "  # the agent is gone
  ! shown || fail "a job seen in a plain shell"
}

check settled_when_its_turn_is_over
check blocked_when_it_asks
check next_waits_until_a_blocked_one_goes_on
check next_gives_an_answer_time_to_arrive
check waits_for_a_lead_that_waits_for_a_worker
check next_waits_for_a_new_turn_of_an_idle_one
check wrong_calls_print_the_usage
check commit_lists_the_new_commits
check commit_returns_for_a_turn_without_one
check waits_out_a_background_job
check text_about_shells_on_the_screen_is_no_background_job
check a_coordinator_gets_the_settings_in_force_with_it
check a_lead_that_waits_for_its_worker_does_not
check without_the_program_it_says_what_it_cant_tell
check no_such_agent_is_an_error
check every_kind_of_footer
check in_doubt_the_whole_screen_counts
finish
