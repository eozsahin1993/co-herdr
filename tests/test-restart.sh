#!/usr/bin/env bash
# What a restart of herdr does to a lead or a worker: how herdr is told to start it again, and that one that
# was cut off goes on. skills/heel-watch/hook.sh and agents/claude.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/turns.sh
source "$(dirname "$0")/turns.sh"

export TURN_BEGUN_AFTER=0
# begun <source>: the hook that runs beside a session that has begun.
begun() { run "$hook" begun <<<"{\"hook_event_name\": \"SessionStart\", \"source\": \"$1\", \"session_id\": \"abc-1\"}"; }
# again: herdr has started it again.
again() { event SessionStart '{source: "resume", session_id: "abc-1"}'; begun resume; }
wakes() { [[ $status -eq 2 ]] || fail "it wasn't woken: $status $out"; has "go on"; }
stays() { equals "$status$out" 0; }

herdr_is_told_how_to_start_it_again() {
  passes "$root/skills/heel-kickoff/start-lead.sh" fix/x --model opus --effort high
  local file="$repo/.git/worktrees/fix-x/turns/fix-x.settings.json"
  called "herdr agent start fix-x --kind claude --pane pNew -- --permission-mode auto --model opus --effort high --settings $file"
  [[ $(find "$file" -perm 600) ]] || fail "$(ls -l "$file")"
  TURN_FILE=$(jq -r .env.TURN_FILE "$file"); TURN_START=$(jq -r .env.TURN_START "$file"); export TURN_FILE TURN_START HERDR_PANE_ID=w1
  begun startup; stays
  local told="herdr pane report-agent-session w1 --source turns --agent claude --agent-session-id abc-1 -- claude --resume abc-1 --permission-mode auto --model opus --effort high --settings $file"
  called "$told"
  : >"$FAKE/calls"; event Stop '{session_id: "abc-1", background_tasks: []}'; called "$told"
}

# And not with a command that is out of date by then: heel resume reads the settings when it runs.
a_coordinator_has_herdr_start_it_by_its_name() {
  # shellcheck source=bin/old-names.sh
  source "$root/bin/old-names.sh"
  mkdir -p "$HOME/.config/heel" "$T/bin"; echo role >"$HOME/.config/heel/coordinator.md"
  passes "$root/bin/heel" init "$repo"; equals "$(sed -n 's/^herdr agent start app-coord .* --settings //p' "$FAKE/calls" | jq -r '.hooks.SessionStart[0].hooks[0].rewakeSummary')" "Heel: herdr was restarted, so this goes on"
  local who told HERDR_PANE_ID=w1 TURN_START; export HERDR_PANE_ID TURN_START; unset TURN_FILE
  for who in app-coord app-general; do
    TURN_START=$(sed -n "s/^herdr agent start $who .* --settings //p" "$FAKE/calls" | jq -r .env.TURN_START); told="report-agent-session w1 --source turns --agent claude --agent-session-id abc-1 -- heel resume $who --back abc-1"
    event Stop '{session_id: "abc-1"}'; not_called "-- heel resume $who"  # there is no heel that is this one
    ln -sf "$root/bin/heel" "$T/bin/heel"; PATH="$T/bin:$PATH" begun startup; stays; not_called "-- heel resume $who"  # it has no conversation yet
    PATH="$T/bin:$PATH" event Stop '{session_id: "abc-1"}'; called "$told"
    # One that runs since before the name Heel has the old command in there, and gets the new one.
    TURN_START=$(jq -c --arg old "${old_commands[0]}" '.[0] = $old' <<<"$TURN_START")
    PATH="$T/bin:$PATH" event Stop '{session_id: "abc-2"}'; stays; called "${told//abc-1/abc-2}"; rm "$T/bin/heel"
  done
  TURN_START='["other"]' event Stop '{session_id: "abc-1"}'; stays; not_called "-- other"
}

nothing_is_told_without_all_of_it() { lead; export HERDR_PANE_ID=w1; begun startup; stays; not_called report-agent-session; }

a_lead_that_was_cut_off_goes_on() {
  lead; asks; again; wakes; equals "$(kept '[.turn.how, .cut > 0]')" '["cut",true]'
  passes "$wait_agent" feat-x; equals "$(head -1 <<<"$out")" "feat-x cut off: it was started again in the middle of its work, and goes on by itself in a moment"
  jq -c '.cut -= 100' "$TURN_FILE" >"$T/n"; mv "$T/n" "$TURN_FILE"; passes "$wait_agent" feat-x --now; lacks "by itself"  # it should have by now
  again; wakes  # herdr was restarted before it could
  prompt "<task-notification>go on"; equals "$(kept '[.cut, .turn.by, .owed]')" '[null,"itself",true]'
  event Stop '{stop_hook_active: true, background_tasks: []}'; sent_back; stop; again; stays
}

one_that_waited_for_a_job_of_its_own_goes_on_too() { lead; asks; stop "CI runs" "$job"; again; wakes; equals "$(kept .turn.waits)" "[]"; }

nobody_else_is_woken() {
  lead; again; stays                                       # it never had a turn
  prompt "what is this?"; again; stays                     # the user's own chat
  asks; prompt "use blue instead"; again; stays; passes "$wait_agent" feat-x --now; has "feat-x cut off"; lacks "by itself"; has "the user wrote to it"
  asks; passes "$handover" answered </dev/null; stop; again; stays; passes "$wait_agent" feat-x --now; has "feat-x answered"
  asks; event SessionEnd '{reason: "prompt_input_exit"}'; again; stays; again; stays  # they closed it, and opened it again
  prompt "From the coordinator: go on"; again; wakes; prompt "never mind"
  asks; stop "CI runs" "$job"; event SessionEnd '{reason: "prompt_input_exit"}'; again; stays; again; stays
  asks; begun compact; stays; begun startup; stays
}

# Nor does the wait say that it goes on.
one_on_hold_waits() {
  lead; asks; git config branch.feat/x.coordHold true; again; stays
  passes "$wait_agent" feat-x --now; equals "$out" "feat-x cut off: it was started again in the middle of its work"
}

# It comes back with its hook all the same, so what the user writes to it is seen.
without_resume_it_waits_for_a_prompt() {
  lead; asks; local value
  for value in off maybe; do
    "$root/skills/heel-settings/settings.sh" set Resume off >/dev/null; sed -i.old "s/Resume:.*/Resume: $value/" "$HOME/.config/heel/projects/app.md"
    again; stays; passes "$wait_agent" feat-x --now; equals "$out" "feat-x cut off: it was started again in the middle of its work"
  done
  "$root/skills/heel-settings/settings.sh" set Resume on >/dev/null; asks; again; wakes
}

# Only a turn that is over makes a handover count, and any later one ends it.
one_that_had_handed_over_goes_on_if_it_had_more_to_do() {
  lead; asks; passes "$handover" answered </dev/null; again; wakes
  itself; stop; sent_back; passes "$handover" answered </dev/null; stop; again; stays
  itself; again; wakes; itself; stop; sent_back
}

one_that_was_told_as_dead_goes_on_too() {
  lead; asks; killed; exits 1 "$wait_agent" feat-x; has "feat-x died"; again; wakes
  passes "$wait_agent" feat-x --now; has "cut off"; has "goes on by itself"
}

# Claude Code brings that back itself.
what_it_has_scheduled_wakes_it_anyway() {
  lead; asks; event Stop '{session_crons: [{id: "a", prompt: "look at the build", recurring: true}]}'; sent_back; stop "x" '[], session_crons: [{id: "a", prompt: "look at the build", recurring: true}]'; again; stays
}

a_worker_goes_on_and_a_finished_one_does_not() {
  lead; export HEEL_WORKER=1; prompt "From your lead: write the tests"; equals "$(kept '[.turn.by, .owed]')" '["lead",true]'
  again; wakes; prompt "<task-notification>"; stop "All written."; again; stays
  prompt "hi, what is this about?"; equals "$(kept '[.turn.by, .owed]')" '["user",false]'; again; stays  # the user, in its tab
}

a_workers_lead_isnt_taken_for_the_user() {
  lead; export HEEL_WORKER=1; prompt "$(sed 's/<lead>/feat-x/' "$root/skills/heel-kickoff/worker-brief.md")"; stop "Written."
  passes "$wait_agent" feat-x; has "it said: Written."; lacks "the user wrote"
}

# herdr doesn't give the tab of a worker its variable again.
a_worker_stays_a_worker() {
  worktree feat/x; cd "$path" || exit 1; workspace w1 "$path" feat-x; agent w1 feat-x working
  HERDR_WORKSPACE_ID=w1 passes "$root/skills/heel-kickoff/start-worker.sh" tests
  equals "$(session_settings feat-x-tests | jq -c '[.env.HEEL_WORKER, .permissions.deny]')" '["1",["AskUserQuestion"]]'
}

check herdr_is_told_how_to_start_it_again
check nothing_is_told_without_all_of_it
check a_lead_that_was_cut_off_goes_on
check one_that_waited_for_a_job_of_its_own_goes_on_too
check nobody_else_is_woken
check one_on_hold_waits
check without_resume_it_waits_for_a_prompt
check a_coordinator_has_herdr_start_it_by_its_name
check one_that_had_handed_over_goes_on_if_it_had_more_to_do
check one_that_was_told_as_dead_goes_on_too
check what_it_has_scheduled_wakes_it_anyway
check a_worker_goes_on_and_a_finished_one_does_not
check a_workers_lead_isnt_taken_for_the_user
check a_worker_stays_a_worker
finish
