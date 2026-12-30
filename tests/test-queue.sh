#!/usr/bin/env bash
# Topics that wait for a place: start-lead.sh at the limit, and skills/heel-kickoff/queue.sh with it. What queue.sh says of each and
# does by itself is in dashboard/src/queue/tests/, in a made-up world, and the lock and the file in dashboard/src/ask/.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

start="$root/skills/heel-kickoff/start-lead.sh"
queue="$root/skills/heel-kickoff/queue.sh"
limit() { "$root/skills/heel-settings/settings.sh" set Workers "$1" >/dev/null; }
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
file() { echo "$HOME/.config/heel/state/queue.$(git config coord.queue).json"; }
lock() { echo "$(dirname "$(file)")/$(basename "$(file)" .json).lock"; }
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

a_raised_or_lifted_limit_makes_places() {
  local n
  full; for n in x y z; do passes "$start" "fix/$n" --brief "$(brief "$n")"; done
  limit 3; passes "$queue" --next; equals "$(awk '{ print $2 }' <<<"$out" | paste -sd' ' -)" "fix/x fix/y"
  limit none; passes "$queue" --next; equals "$(wc -l <<<"$out" | tr -d ' ')" 3
  passes "$start" fix/z; equals "$(queued)" "fix/x fix/y"
}

# No lead's turn ends then, so whoever sets it is told.
a_new_limit_says_what_can_start() {
  local n settings="$root/skills/heel-settings/settings.sh"
  full; for n in x y z; do passes "$start" "fix/$n" --brief "$(brief "$n")"; done
  passes "$settings" set 'Busy at once' 3; has "start fix/x"; has "start fix/y"; lacks fix/z
  passes "$settings" set Workers 1; lacks "start fix"
  passes "$settings" pick Workers 2; equals "$out" "fix/x can start now: tell the coordinator"
  passes "$settings" pick Workers 'no limit'; equals "$out" "fix/x and 2 more can start now: tell the coordinator"
  limit 1; passes "$settings" --shared set Workers 9; lacks "start fix"
  passes "$settings" remove Workers; has "start fix/z"
  # Not where it says nothing about this repository, or for another setting.
  passes "$settings" --project other set Workers 5; lacks "start fix"; passes "$settings" set Review skim; lacks "start fix"
}

# A crash ends no turn either.
a_lead_that_is_gone_says_what_can_start() {
  local wait_agent="$root/skills/heel-watch/wait-agent.sh"
  full; passes "$start" fix/x --brief "$(brief x)"; worktree web-coord; cd "$path" || exit 1
  jq -c --arg cwd "$T" '.cwd = $cwd' "$FAKE/agents" >"$T/agents"; cp "$T/agents" "$FAKE/agents"
  # It's gone while this waits for its turn to end.
  mkdir "$T/bin"
  # shellcheck disable=SC2016  # for the script it writes
  printf '#!/bin/bash\n[[ "$1 $2" != "agent wait" ]] || { : >%q; exit 1; }\nexec %q "$@"\n' "$FAKE/agents" "$root/tests/fakes/herdr" >"$T/bin/herdr"
  chmod +x "$T/bin/herdr"
  PATH="$T/bin:$PATH" exits 1 "$wait_agent" feat-a; has "feat-a gone"; has "start fix/x"
  cp "$T/agents" "$FAKE/agents"; PATH="$T/bin:$PATH" exits 1 "$wait_agent" feat-a --next; has "feat-a gone"; has "start fix/x"
  # Or it was gone before.
  exits 1 "$wait_agent" feat-a; has "no live agent named feat-a"; has "start fix/x"
  # A lead whose worker is gone starts no other lead.
  worktree feat/a; cd "$path" || exit 1; exits 1 "$wait_agent" feat-a-tests; equals "$out" "no live agent named feat-a-tests"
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
  leads_run; limit 3; git config coord.queue abc; mkdir -p "$(dirname "$(file)")"; ln -s "$(process)" "$(lock)"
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
    # With its conversation: all this can be within a second, and it would count for the next one.
    rm -r "$HOME/.claude/projects"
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
  has "The brief wasn't sent. fix/x stays queued: once the setup can work, start-lead.sh fix/x goes on from there"
  passes "$start" fix/x --setup true; has "lead fix-x"; equals "$(queued)" ""
}

one_that_never_waited_and_is_refused_is_not_queued() {
  leads_run; limit 2
  exits 1 "$start" fix/x --brief "$(brief x)" --setup false; has "the setup failed"; equals "$(queued)" ""
  has "The brief wasn't sent. To start it again, remove that worktree and the branch fix/x first"; lacks "stays queued"
  # What it does at its end leaves no lock, on the old bash of a Mac as well.
  no_locks
}

# typed <name> <text>: the user types that to a lead, as Claude Code records it. Its folder is in $path.
typed() {
  path="$HOME/.herdr/worktrees/app/$1"; mkdir -p "$HOME/.claude/projects/${path//[^A-Za-z0-9]/-}"
  jq -nc --arg cwd "$path" --arg text "$2" '{type: "user", timestamp: (now | todate), cwd: $cwd, message: {content: [{type: "text", text: $text}]}}' \
    >>"$HOME/.claude/projects/${path//[^A-Za-z0-9]/-}/two.jsonl"
}

# Its lead was started in another way, by one who forgot the queue.
one_whose_lead_has_the_brief_already_is_taken_off() {
  local n
  full; for n in x y z; do passes "$start" "fix/$n" --brief "$(brief "$n")"; done
  # In other words around it, and with other blanks. The lead can be gone by now.
  typed fix-x "Here it is: $(tr '\n' ' ' <"$T/x.md") Go on"
  typed fix-y "From the coordinator: y, but only the start of it"
  passes "$queue"; equals "$(queued)" "fix/y fix/z"
}

# That it works says nothing: the user answered its question at the start, and typed something else.
a_lead_that_works_on_something_else_still_gets_its_brief() {
  full; passes "$start" fix/x --brief "$(brief x)"; is feat-a idle
  touch "$FAKE/prompt-fails"; exits 1 "$start" fix/x; is fix-x working; rm "$FAKE/prompt-fails"
  typed fix-x "what is this?"; commit "$path"
  passes "$queue"; has "queue fix/x"; has "doesn't have its brief yet"; equals "$(queued)" fix/x
  exits 1 "$start" fix/x; has "works on something else"; has "Once fix-x is ready: start-lead.sh fix/x"; equals "$(prompted fix-x)" 1
  is fix-x "done"; passes "$queue" --next; has "start fix/x"
  passes "$start" fix/x; has "it has its brief"; equals "$(prompted fix-x)" 2; equals "$(queued)" ""
}

# Killed between the sending and the note of it, or after that: then its turn ends without a commit, and nobody saw it.
a_brief_that_was_sent_is_not_sent_again() {
  local when
  full; passes "$start" fix/y --brief "$(brief y)"; passes "$start" fix/x --brief "$(brief x)"; passes "$queue" first fix/x; is feat-a idle
  for when in prompt wait; do
    echo "$when" >"$FAKE/kill-after"; run "$start" fix/x 2>/dev/null; [[ $status -eq 137 ]] || fail "it wasn't killed: $status $out"
    equals "$(queued)" "fix/x fix/y"; is fix-x idle
    # The note alone is enough, for an agent without a record of its own.
    if [[ $when == wait ]]; then rm -r "$HOME/.claude/projects"; fi
    if [[ $when == prompt ]]; then passes "$start" fix/x; has "has the brief that was queued"
    else passes "$queue" --next; lacks fix/x; fi
    equals "$(prompted fix-x)" 1; equals "$(queued)" "fix/y"
    is fix-x gone; git worktree remove --force "$HOME/.herdr/worktrees/app/fix-x"; git branch -qD fix/x
    rm "$FAKE/workspaces"; : >"$FAKE/calls"; workspace w1 "$T/worktrees/1" feat-a; rm -rf "$HOME/.claude/projects"
    is feat-a working; passes "$start" fix/x --brief "$(brief x)"; passes "$queue" first fix/x; is feat-a idle
  done
}

# How it gets its brief is said, with a limit and without one, and also the second time.
a_lead_that_does_not_come_up_did_not_get_its_brief() {
  leads_run; echo "timed out" >"$FAKE/start-errors"
  exits 1 "$start" fix/x --brief "$(brief x)"; has "didn't come up ready"; has "This brief wasn't sent"
  has "herdr agent prompt fix-x \"\$(cat $T/x.md)\""
  workspace w2 "$HOME/.herdr/worktrees/app/fix-x" fix-x; agent w2 fix-x idle
  exits 1 "$start" fix/x --brief "$T/x.md"; has "already named fix-x"; has "herdr agent prompt fix-x \"\$(cat $T/x.md)\""
  # That is one that works.
  eval "${out##*once it\'s ready: }" >/dev/null; called "it's \"50%\" \$HOME \n off"
  # A queued one is still there.
  is fix-x working; limit 1; passes "$start" fix/y --brief "$(brief y)"; is fix-x "done"
  echo "timed out" >"$FAKE/start-errors"; exits 1 "$start" fix/y; has "fix/y stays queued"; has "Once fix-y is ready: start-lead.sh fix/y"
}

# Another repository in a folder of the same name: even a clone of this one.
the_queue_is_this_repositorys_alone() {
  full; passes "$start" fix/x --brief "$(brief x)"; is feat-a idle
  git clone -q "$T/origin.git" "$T/other/app"; cd "$T/other/app" || exit 1
  passes "$queue"; equals "$out" ""; passes "$root/skills/heel-watch/quiet.sh"; lacks fix/x
  passes "$start" fix/x --brief "$(brief other)"; has "lead fix-x"
  equals "$(git -C "$HOME/.herdr/worktrees/app/fix-x" rev-parse --path-format=absolute --git-common-dir)" "$PWD/.git"
  # Its worktree is where this one's would be. That isn't the start of this one that was cut off.
  is fix-x gone; cd "$repo" || exit 1; : >"$FAKE/calls"
  passes "$queue" --next; has "start fix/x"; lacks "cut off"
  exits 1 "$start" fix/x; has "another project's"; not_called "agent start"; equals "$(queued)" fix/x
}

# Where the queue has no name yet, or a broken one: nothing is written anywhere else.
the_queue_gets_a_name_of_its_own() {
  full; git config coord.queue ''; passes "$start" fix/x --brief "$(brief x)"; equals "$(queued)" fix/x
  [[ $(git config coord.queue) =~ ^[0-9]+$ ]] || fail "its name: $(git config coord.queue)"
  equals "$(git status --porcelain)" ""
  # A config that can't be written, as on a full disk: then it isn't queued, and says so.
  git config --unset coord.queue; mkdir "$T/bin"
  # shellcheck disable=SC2016  # for the script it writes
  printf '#!/bin/bash\n[[ "$*" != *"--replace-all coord.queue"* ]] || exit 1\nexec %q "$@"\n' "$(command -v git)" >"$T/bin/git"; chmod +x "$T/bin/git"
  PATH="$T/bin:$PATH" exits 1 "$start" fix/y --brief "$(brief y)"; has "can't keep fix/y in the queue. Nothing was started"
  equals "$(git status --porcelain)" ""; not_called "agent start"
}

# The folder can be renamed: the queue goes with the repository.
the_queue_stays_when_the_folder_is_renamed() {
  full; passes "$start" fix/x --brief "$(brief x)"; is feat-a idle
  mv "$repo" "$T/code/better"; cd "$T/code/better" || exit 1
  passes "$queue" --next; has "start fix/x"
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
  full; git config coord.queue abc; mkdir -p "$(dirname "$(file)")"
  sleep 0 & wait $!; ln -s "$! then" "$(lock)"
  # Nor does one that was killed while it took such a lock away, or while it did that for that one's.
  local dead=$!; sleep 0 & wait $!; ln -s "$! then" "$(lock).$dead"; ln -s "$dead then" "$(lock).$dead.$!"
  passes "$start" fix/x --brief "$(brief x)"; equals "$(queued)" fix/x; no_locks
  echo '[{"branch":' >"$(file)"
  exits 1 "$start" fix/y --brief "$(brief y)"; has "can't read the queued topics"; equals "$(cat "$(file)")" '[{"branch":'
}

# Two see the lock of a dead process. The other one has removed it and has its own by the time that this one would. This is the
# lock of the shell, which start-lead.sh has.
a_live_lock_is_not_taken_for_the_dead_one() {
  full; passes "$start" fix/x --brief "$(brief x)"; sleep 0 & wait $!
  local dead=$! real mine; real=$(command -v ln) mine=$(process)
  ln -s "$dead then" "$(lock)"; mkdir "$T/slow"
  # shellcheck disable=SC2016  # for the script it writes
  printf '#!/bin/bash\nif [[ ${!#} == *.%s && ! -e %q ]]; then touch %q; rm %q; %q -s %q %q; fi\nexec %q "$@"\n' \
    "$dead" "$T/came" "$T/came" "$(lock)" "$real" "$mine" "$(lock)" "$real" >"$T/slow/ln"; chmod +x "$T/slow/ln"
  # shellcheck source=/dev/null disable=SC2034  # $data is for what it sources
  ( source "$queue"; export PATH="$T/slow:$PATH"; data="$HOME/.config/heel"; die() { echo "$*"; exit 1; }
    on_queue change_queue 'map(select(.branch != "fix/x"))' ) >"$T/out" 2>&1 &
  soon test -e "$T/came"; sleep 1
  equals "$(readlink "$(lock)")" "$mine"; equals "$(queued)" fix/x
  rm "$(lock)"; wait $! || fail "$(cat "$T/out")"; equals "$(queued)" ""
  no_locks
}
no_locks() { equals "$(find "$(dirname "$(file)")" -name '*.lock*')" ""; }

workers_are_still_refused() {
  full; HERDR_WORKSPACE_ID=w1 exits 1 "$root/skills/heel-kickoff/start-worker.sh" tests
  equals "$(queued)" ""
}

wrong_calls_print_the_usage() {
  exits 2 "$queue" --nonsense; exits 2 "$queue" drop; has "queue.sh drop <branch>"
  exits 1 "$queue" drop fix/x; equals "$out" "queue.sh: fix/x isn't queued"
  # As git says it, outside of any repository.
  cd "$T" || exit 1; exits 128 "$queue"; has "not a git repository"
}

# Another one can have the place then.
what_can_start_is_said_after_a_change() {
  full; for n in x y; do passes "$start" "fix/$n" --brief "$(brief "$n")"; done
  passes "$queue" first fix/y; equals "$out" "fix/y goes first"; is feat-a idle
  passes "$queue" drop fix/y; equals "${out%%$'\n'*}" "fix/y isn't queued any more"; has "start fix/x"; equals "$(wc -l <<<"$out" | xargs)" 2
}

check at_the_limit_a_topic_is_queued_with_its_brief
check it_starts_with_all_of_that_once_there_is_a_place
check without_its_brief_it_is_queued_all_the_same_and_says_so
check they_start_in_the_order_they_came
check a_raised_or_lifted_limit_makes_places
check a_new_limit_says_what_can_start
check a_lead_that_is_gone_says_what_can_start
check of_several_starts_at_once_only_one_finds_the_place
check of_two_starts_of_one_topic_only_one_goes_on
check a_start_that_is_killed_is_not_lost
check a_worktree_whose_workspace_was_closed_is_opened_again
check a_lead_that_did_not_get_its_brief_gets_it_the_next_time
check a_lead_that_stops_at_a_question_keeps_its_brief_queued
check a_setup_that_fails_keeps_it_queued
check one_that_never_waited_and_is_refused_is_not_queued
check one_whose_lead_has_the_brief_already_is_taken_off
check a_lead_that_works_on_something_else_still_gets_its_brief
check a_brief_that_was_sent_is_not_sent_again
check a_lead_that_does_not_come_up_did_not_get_its_brief
check the_queue_is_this_repositorys_alone
check the_queue_gets_a_name_of_its_own
check the_queue_stays_when_the_folder_is_renamed
check a_lead_of_another_project_with_that_name_is_not_its
check without_a_limit_nothing_is_kept
check a_brief_that_is_not_there_starts_nothing
check a_branch_that_is_there_already_is_not_queued
check what_a_crash_leaves_behind_stops_nothing
check a_live_lock_is_not_taken_for_the_dead_one
check workers_are_still_refused
check wrong_calls_print_the_usage
check what_can_start_is_said_after_a_change
finish
