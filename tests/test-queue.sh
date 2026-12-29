#!/usr/bin/env bash
# Topics that wait for a place: start-lead.sh at the limit, and skills/coh-kickoff/queue.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

start="$root/skills/coh-kickoff/start-lead.sh"
queue="$root/skills/coh-kickoff/queue.sh"
limit() { "$root/skills/coh-settings/settings.sh" set Workers "$1" >/dev/null; }
# leads_run: a lead that is started runs from then on, and works once it has its brief.
leads_run() { touch "$FAKE/lists-new" "$FAKE/leads-run"; }
# is <name> <status>: herdr says that of an agent from now on, or "gone".
is() {
  jq -c --arg name "$1" --arg status "$2" 'if .name != $name then . elif $status == "gone" then empty else .agent_status = $status end' \
    "$FAKE/agents" >"$FAKE/agents.new"
  mv "$FAKE/agents.new" "$FAKE/agents"
}
# full: a limit of 1, and a lead that works.
full() { leads_run; limit 1; workspace w1 "$T/worktrees/1" feat-a; agent w1 feat-a working; }
# brief <name>: a file with a brief, of several lines and with what a shell or JSON could trip over.
# shellcheck disable=SC2016  # it's to come out as it is
brief() { printf 'From the coordinator: %s\n\n> it'\''s "50%%" $HOME \\n off\n\n## Done' "$1" >"$T/$1.md"; echo "$T/$1.md"; }
file() { echo "$HOME/.config/heel/state/app.queue.json"; }
lock() { echo "$HOME/.config/heel/state/app.queue.lock"; }
# process: this one, as the lock has it.
# shellcheck source=/dev/null  # it has a variable named queue too
process() ( source "$queue"; echo "$$ $(started "$$")" )
queued() { if [[ -e $(file) ]]; then jq -r '.[].branch' "$(file)" | paste -sd' ' -; fi; }
prompted() { grep -cF "herdr agent prompt $1 " "$FAKE/calls" || true; }

at_the_limit_a_topic_is_queued_with_its_brief() {
  full
  passes "$start" fix/x --brief "$(brief x)" --setup 'touch ready' --model opus --effort high
  has "queued fix/x, with its brief: 1 leads and workers are already busy"; has "(Busy at once: 1)"
  not_called "worktree create"; not_called "agent start"
  equals "$(queued)" fix/x
  passes "$queue" brief fix/x; equals "$out" "$(cat "$T/x.md")"
  passes "$queue"; equals "$(xargs <<<"$out")" "queue fix/x limited by Busy at once (1)"
  passes "$queue" --next; equals "$out" ""
  # The brief is the user's words, for nobody else on this computer.
  [[ $(ls -l "$(file)") == -rw-------* ]] || fail "others can read it: $(ls -l "$(file)")"
}

it_starts_with_all_of_that_once_there_is_a_place() {
  full; passes "$start" fix/x --brief "$(brief x)" --setup 'touch ready' --model opus --effort high
  # A new session knows nothing of it but what the file has, and the file it came from is gone. Main went on meanwhile.
  rm "$T/x.md"; is feat-a idle
  git clone -q "$T/origin.git" "$T/other"; commit "$T/other"; git -C "$T/other" push -q
  passes "$queue" --next; has "start fix/x"; has "start-lead.sh fix/x"
  passes "$start" fix/x
  has "it has its brief"; has "model opus, effort high"
  [[ -e $HOME/.herdr/worktrees/app/fix-x/ready ]] || fail "its setup didn't run"
  equals "$(git rev-parse fix/x)" "$(git -C "$T/origin.git" rev-parse main)"
  called "it's \"50%\" \$HOME \\n off"
  equals "$(queued)" ""; [[ ! -e $(file) ]] || fail "the file is still there"
}

without_its_brief_it_is_queued_all_the_same_and_says_so() {
  full
  exits 1 "$start" fix/x; has "1 leads and workers are already busy"; has "its brief isn't"; has "start-lead.sh fix/x --brief <file>"
  equals "$(queued)" fix/x
  passes "$queue"; has "its brief isn't kept yet"
  # Given later, it keeps its place, and it isn't lost when the topic is only tried again.
  passes "$start" fix/y --brief "$(brief y)"
  passes "$start" fix/x --brief "$(brief x)"; equals "$(queued)" "fix/x fix/y"
  passes "$start" fix/x; passes "$queue" brief fix/x; equals "$out" "$(cat "$T/x.md")"
}

one_whose_brief_was_never_kept_says_so_when_it_can_start() {
  full; exits 1 "$start" fix/x; is feat-a idle
  passes "$queue" --next; has "its brief was never kept"; has "ask the user again"
}

they_start_in_the_order_they_came() {
  local n
  full; for n in x y z; do passes "$start" "fix/$n" --brief "$(brief "$n")"; done
  is feat-a idle
  passes "$queue"; equals "$(awk '{ print $1, $2 }' <<<"$out" | paste -sd, -)" "start fix/x,queue fix/y,queue fix/z"
  # A later one, or a new one, doesn't get the place of the first.
  passes "$start" fix/y; has "queued fix/y"; has "fix/x was queued first"
  passes "$start" fix/new --brief "$(brief new)"; has "fix/x was queued first"
  equals "$(queued)" "fix/x fix/y fix/z fix/new"; not_called "agent start"
  passes "$start" fix/x; has "lead fix-x"
  # It works now, so the place is taken again.
  passes "$queue" --next; equals "$out" ""
  passes "$start" fix/y; has "are already busy"
  is fix-x "done"; passes "$start" fix/y; has "lead fix-y"; equals "$(queued)" "fix/z fix/new"
}

the_user_can_put_one_first_or_drop_it() {
  local n
  full; for n in x y; do passes "$start" "fix/$n" --brief "$(brief "$n")"; done
  passes "$queue" first fix/y; equals "$(queued)" "fix/y fix/x"
  passes "$queue" drop fix/y; equals "$(queued)" "fix/x"
  exits 1 "$queue" drop fix/y; has "fix/y isn't queued"
  passes "$queue" drop fix/x; [[ ! -e $(file) ]] || fail "the file is still there"
}

a_raised_or_lifted_limit_makes_places() {
  local n
  full; for n in x y z; do passes "$start" "fix/$n" --brief "$(brief "$n")"; done
  limit 3; passes "$queue" --next; equals "$(awk '{ print $2 }' <<<"$out" | paste -sd' ' -)" "fix/x fix/y"
  limit none; passes "$queue" --next; equals "$(wc -l <<<"$out" | tr -d ' ')" 3
  passes "$start" fix/z; equals "$(queued)" "fix/x fix/y"
}

# Several at once, as a coordinator starts them: only as many as there are places.
of_several_starts_at_once_only_one_finds_the_place() {
  local n
  leads_run; limit 1
  for n in 1 2 3 4 5; do "$start" "fix/n$n" --brief "$(brief "n$n")" --setup 'sleep 1' >"$T/out$n" 2>&1 & done
  wait
  equals "$(cat "$T"/out? | grep -c '^lead ')" 1
  equals "$(cat "$T"/out? | grep -c '^queued ')" 4
  equals "$(jq length "$(file)")" 4
}

# Both have looked before one of them has the lock: that is held here until then.
of_two_starts_of_one_topic_only_one_goes_on() {
  local n
  leads_run; limit 3; mkdir -p "$(dirname "$(file)")"; ln -s "$(process)" "$(lock)"
  for n in 1 2; do "$start" fix/x --brief "$(brief "$n")" --setup "touch $T/began; until [[ -e $T/end ]]; do sleep 0.1; done" >"$T/out$n" 2>&1 & done
  sleep 1; rm "$(lock)"
  soon test -e "$T/began"; soon grep -q "is being started already" "$T/out1" "$T/out2"
  # The one that was refused leaves the other's brief where it is.
  equals "$(queued)" fix/x; passes "$queue"; has "it's being started now"
  touch "$T/end"; wait
  equals "$(cat "$T"/out? | grep -c '^lead ')" 1; equals "$(prompted fix-x)" 1; equals "$(queued)" ""
}

# soon <command>...: waits until it succeeds.
soon() { local n; for n in {1..300}; do ! "$@" || return 0; sleep 0.1; done; fail "not within 30 seconds: $*"; }
# killed <signal>: a start of fix/x that ends that way during its setup, which lasts until then.
killed() {
  "$start" fix/x --brief "$(brief x)" --setup "touch $T/began; until [[ -e $T/end ]]; do sleep 0.1; done" >/dev/null 2>&1 &
  local pid=$!
  soon test -e "$T/began"
  # While it runs, nobody else starts it, and it has a place.
  passes "$queue"; has "it's being started now"; passes "$queue" --next; equals "$out" ""
  exits 1 "$start" fix/x; has "fix/x is being started already"
  passes "$start" fix/y --brief "$(brief y)"; has "queued fix/y"
  kill "-$1" "$pid"; touch "$T/end"; wait "$pid"
}

a_start_that_is_killed_is_not_lost() {
  local signal
  leads_run; limit 1
  for signal in KILL TERM; do
    killed "$signal" 2>/dev/null
    equals "$(queued)" "fix/x fix/y"
    passes "$queue" --next; has "its start was cut off"
    # Its worktree is there: it goes on with that.
    passes "$start" fix/x --setup 'touch again'; has "lead fix-x"; equals "$(prompted fix-x)" 1
    [[ -e $HOME/.herdr/worktrees/app/fix-x/again ]] || fail "its setup didn't run again"
    equals "$(queued)" "fix/y"
    # The same once more, for the other signal.
    is fix-x gone; git worktree remove --force "$HOME/.herdr/worktrees/app/fix-x"; git branch -qD fix/x; rm "$(file)" "$T/began" "$T/end" "$FAKE/workspaces"; : >"$FAKE/calls"
  done
}

a_worktree_whose_workspace_was_closed_is_opened_again() {
  full; passes "$start" fix/x --brief "$(brief x)"
  git worktree add -q -b fix/x "$HOME/.herdr/worktrees/app/fix-x" origin/main
  is feat-a idle; passes "$start" fix/x; called "worktree open"; has "lead fix-x"; equals "$(queued)" ""
}

a_lead_that_did_not_get_its_brief_gets_it_the_next_time() {
  full; passes "$start" fix/x --brief "$(brief x)"; is feat-a idle
  touch "$FAKE/prompt-fails"; exits 1 "$start" fix/x; has "didn't take its brief"; equals "$(queued)" fix/x
  passes "$queue" --next; has "its start was cut off"
  rm "$FAKE/prompt-fails"; passes "$start" fix/x; has "runs already"; equals "$(queued)" ""
  equals "$(grep -c '^herdr agent start' "$FAKE/calls")" 1
}

# A question at its start, such as whether to trust the folder, stops it before it has its brief.
a_lead_that_stops_at_a_question_keeps_its_brief_queued() {
  full; passes "$start" fix/x --brief "$(brief x)"; is feat-a idle
  touch "$FAKE/prompt-fails"; exits 1 "$start" fix/x; is fix-x blocked; rm "$FAKE/prompt-fails"
  passes "$queue"; equals "$(queued)" fix/x; passes "$queue" brief fix/x; equals "$out" "$(cat "$T/x.md")"
  # Nor is the brief typed into the question.
  exits 1 "$start" fix/x; has "waits for an answer"; equals "$(prompted fix-x)" 1; equals "$(queued)" fix/x
  is fix-x idle; passes "$start" fix/x; has "it has its brief"; equals "$(prompted fix-x)" 2; equals "$(queued)" ""
}

a_setup_that_fails_keeps_it_queued() {
  full; passes "$start" fix/x --brief "$(brief x)" --setup false; is feat-a idle
  exits 1 "$start" fix/x; has "the setup failed"; equals "$(queued)" fix/x
  passes "$start" fix/x --setup true; has "lead fix-x"; equals "$(queued)" ""
}

one_that_never_waited_and_is_refused_is_not_queued() {
  leads_run; limit 2
  exits 1 "$start" fix/x --brief "$(brief x)" --setup false; has "the setup failed"; equals "$(queued)" ""
}

# Its lead was started in another way, by one who forgot the queue.
one_that_runs_already_is_taken_off() {
  full; passes "$start" fix/x --brief "$(brief x)"; passes "$start" fix/y --brief "$(brief y)"; passes "$start" fix/z --brief "$(brief z)"
  workspace w2 "$T/w2" fix-x; agent w2 fix-x working
  worktree fix/y; commit "$path"
  passes "$queue"; equals "$(queued)" "fix/z"
}

# herdr's names count for all projects.
a_lead_of_another_project_with_that_name_is_not_its() {
  full; passes "$start" fix/x --brief "$(brief x)"
  git init -q "$T/code/other"; git -C "$T/code/other" commit -q --allow-empty -m first; git -C "$T/code/other" worktree add -q -b fix/x "$T/other-x"
  jq -nc --arg path "$T/other-x" --arg key "$T/code/other/.git" '{workspace_id: "w9", label: "fix-x", worktree: {is_linked_worktree: true, repo_key: $key, checkout_path: $path}}' >>"$FAKE/workspaces"
  agent w9 fix-x working
  passes "$queue"; equals "$(queued)" fix/x
  # Nor does it get the brief.
  is feat-a idle; is fix-x idle
  exits 1 "$start" fix/x; has "in another project"; equals "$(prompted fix-x)" 0; equals "$(queued)" fix/x; not_called "worktree create"
  is fix-x gone; passes "$start" fix/x; has "lead fix-x"; equals "$(queued)" ""
}

without_a_limit_nothing_is_kept() {
  leads_run
  passes "$start" fix/x --brief "$(brief x)"; has "it has its brief"; equals "$(prompted fix-x)" 1
  [[ ! -e $(file) ]] || fail "a file for nothing"
  passes "$start" fix/y; lacks brief
  passes "$queue"; equals "$out" ""; not_called "agent list"
}

a_brief_that_is_not_there_starts_nothing() {
  exits 1 "$start" fix/x --brief "$T/none"; has "can't read the brief"
  printf ' \n' >"$T/empty"; exits 1 "$start" fix/x --brief "$T/empty"; has "there is nothing in"
  not_called "worktree create"
}

a_branch_that_is_there_already_is_not_queued() {
  full; git branch fix/x; exits 1 "$start" fix/x --brief "$(brief x)"; has "can't be queued"; equals "$(queued)" ""
}

# A lock left by a process that was killed doesn't count, and a broken file isn't written over.
what_a_crash_leaves_behind_stops_nothing() {
  full; mkdir -p "$(dirname "$(file)")"
  sleep 0 & wait $!; ln -s "$! then" "$(lock)"
  passes "$start" fix/x --brief "$(brief x)"; equals "$(queued)" fix/x
  echo '[{"branch":' >"$(file)"
  exits 1 "$start" fix/y --brief "$(brief y)"; has "can't read the queued topics"; equals "$(cat "$(file)")" '[{"branch":'
}

# Two see the lock of a dead process. The other one has removed it and has its own by the time that this one would.
a_live_lock_is_not_taken_for_the_dead_one() {
  full; passes "$start" fix/x --brief "$(brief x)"; sleep 0 & wait $!
  local dead=$! real mine; real=$(command -v ln) mine=$(process)
  ln -s "$dead then" "$(lock)"; mkdir "$T/slow"
  # shellcheck disable=SC2016  # for the script it writes
  printf '#!/bin/bash\nif [[ ${!#} == *.%s && ! -e %q ]]; then touch %q; rm %q; %q -s %q %q; fi\nexec %q "$@"\n' \
    "$dead" "$T/came" "$T/came" "$(lock)" "$real" "$mine" "$(lock)" "$real" >"$T/slow/ln"; chmod +x "$T/slow/ln"
  PATH="$T/slow:$PATH" "$queue" drop fix/x >"$T/out" 2>&1 &
  soon test -e "$T/came"; sleep 1
  equals "$(readlink "$(lock)")" "$mine"; equals "$(queued)" fix/x
  rm "$(lock)"; wait $! || fail "$(cat "$T/out")"; equals "$(queued)" ""
  equals "$(find "$(dirname "$(file)")" -name '*.lock*')" ""
}

workers_are_still_refused() {
  full; HERDR_WORKSPACE_ID=w1 exits 1 "$root/skills/coh-kickoff/start-worker.sh" tests
  equals "$(queued)" ""
}

wrong_calls_print_the_usage() { exits 2 "$queue" --nonsense; exits 2 "$queue" drop; has "queue.sh drop <branch>"; }

check at_the_limit_a_topic_is_queued_with_its_brief
check it_starts_with_all_of_that_once_there_is_a_place
check without_its_brief_it_is_queued_all_the_same_and_says_so
check one_whose_brief_was_never_kept_says_so_when_it_can_start
check they_start_in_the_order_they_came
check the_user_can_put_one_first_or_drop_it
check a_raised_or_lifted_limit_makes_places
check of_several_starts_at_once_only_one_finds_the_place
check of_two_starts_of_one_topic_only_one_goes_on
check a_start_that_is_killed_is_not_lost
check a_worktree_whose_workspace_was_closed_is_opened_again
check a_lead_that_did_not_get_its_brief_gets_it_the_next_time
check a_lead_that_stops_at_a_question_keeps_its_brief_queued
check a_setup_that_fails_keeps_it_queued
check one_that_never_waited_and_is_refused_is_not_queued
check one_that_runs_already_is_taken_off
check a_lead_of_another_project_with_that_name_is_not_its
check without_a_limit_nothing_is_kept
check a_brief_that_is_not_there_starts_nothing
check a_branch_that_is_there_already_is_not_queued
check what_a_crash_leaves_behind_stops_nothing
check a_live_lock_is_not_taken_for_the_dead_one
check workers_are_still_refused
check wrong_calls_print_the_usage
finish
