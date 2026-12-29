#!/usr/bin/env bash
# bin/coh: its flags and the name init picks. What init opens in herdr
# isn't checked here.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

coordinator="$root/bin/coh"
role() { mkdir -p "$HOME/.config/heel"; echo role >"$HOME/.config/heel/coordinator.md"; }
setting() { "$root/skills/coh-settings/settings.sh" --project app get "$1"; }
nothing_opened() { not_called " create "; not_called "agent start"; }

# refuses <flag> <value>: exits 1 and names the flag.
refuses() {
  exits 1 "$coordinator" web "$repo" "$1" "$2"
  has "coh: $1 is"
}

wrong_flag_values_are_refused_by_name() {
  role; local flag
  refuses --review deep
  refuses --merge them
  refuses --prs many
  refuses --permissions bypassPermissions
  refuses --busy-at-once 0
  refuses --busy-at-once -1
  refuses --busy-at-once two
  for flag in --coordinator-model --lead-model --worker-model; do
    exits 1 "$coordinator" web "$repo" "$flag" "opus hihg"
    has "coh: $flag: Claude Code has no effort hihg, only low"
    exits 1 "$coordinator" web "$repo" "$flag" "sonnet for now"
    has "coh: $flag: "; has "a model and, after it, an effort"
  done
  refuses --compact-at 99999
  refuses --compact-at 99k
  refuses --compact-at auto
  refuses --compact-at 0100000
  refuses --animations slow
  refuses --message-color pink
  refuses --message-color 'blue teal'
  exits 1 "$coordinator" web "$repo" --coordinator-model auto; has "Coordinator model can be"
  nothing_opened
}

wrong_calls_exit_2() {
  role
  local flag
  exits 2 "$coordinator"
  exits 2 "$coordinator" web "$repo" extra
  exits 2 "$coordinator" web --nonsense
  exits 2 "$coordinator" init "$repo" extra
  for flag in --review --merge --prs --permissions --busy-at-once --workers --coordinator-model --lead-model --worker-model --compact-at --animations --message-color; do exits 2 "$coordinator" web "$repo" "$flag"; done
  nothing_opened
}

general_goes_only_with_init() {
  role
  exits 1 "$coordinator" web "$repo" --general
  has "--general goes with init"
  nothing_opened
}

wrong_names_and_places_are_refused() {
  role
  exits 1 "$coordinator" Web "$repo"
  has "name must match"
  exits 1 "$coordinator" abcdefghijklmnopqrstuvwxyz0 "$repo"
  has "too long for a herdr name"
  exits 1 "$coordinator" web "$T/nowhere"
  has "is not a directory"
  exits 1 "$coordinator" web "$HOME"
  has "is not a git repository"
  HERDR_ENV="" exits 1 "$coordinator" web "$repo"
  has "in a terminal inside herdr"
  nothing_opened
}

a_missing_role_is_refused() {
  exits 1 "$coordinator" web "$repo"
  has "missing $HOME/.config/heel/coordinator.md"
  nothing_opened
}

without_a_login_nothing_starts() {
  role; touch "$FAKE/logged-out"
  exits 1 "$coordinator" init "$repo"
  has "Claude isn't logged in, so nothing was started"
  exits 1 "$coordinator" web "$repo"
  nothing_opened
  # One that can't say is no reason to stop.
  touch "$FAKE/old-claude"
  passes "$coordinator" web "$repo"
}

starts_without_flags_or_settings() {
  role
  passes "$coordinator" web "$repo"
  has "coordinator web "
  has "permissions auto"
  [[ ! -e $HOME/.config/heel/projects/app.md ]] || fail "it wrote settings nobody asked for"
}

every_flag_is_written_to_the_settings() {
  role
  passes "$coordinator" web "$repo" --review none --merge coordinator --prs stacked --permissions manual --busy-at-once 3 --coordinator-model "opus xhigh" --lead-model "sonnet high" --worker-model auto --compact-at 150k --animations off --message-color teal
  has "permissions manual, model opus, effort xhigh"
  equals "$(setting "Coordinator model") $(setting "Coordinator effort"), $(setting "Lead model") $(setting "Lead effort")" "opus xhigh, sonnet high"
  equals "$(setting Review) $(setting Merge) $(setting PRs) $(setting Permissions) $(setting Workers) $(setting "Worker model") $(setting "Compact at") $(setting Animations) $(setting "Message color")" "none me stacked manual 3 auto 150k off teal"
  # Their names from before.
  passes "$coordinator" two "$repo" --merge me --workers 4
  equals "$(setting Merge) $(setting Workers)" "me 4"
}

# As without the program that reads them. Permissions would be auto then, whatever the user set.
without_the_settings_program_nothing_starts() {
  role
  rm -f "$HOME/.claude/skills/coh-settings"; mkdir -p "$HOME/.claude/skills/coh-settings"
  printf '#!/bin/sh\necho "settings.sh: no program" >&2; exit 1\n' >"$HOME/.claude/skills/coh-settings/settings.sh"
  chmod +x "$HOME/.claude/skills/coh-settings/settings.sh"
  exits 1 "$coordinator" web "$repo"
  has "settings.sh: no program"; has "can't read the settings of app, so nothing was started"
  not_called "worktree create"; not_called "agent start"
  # Nor if only that one can't be.
  # shellcheck disable=SC2016  # the $4 is the script's
  printf '#!/bin/sh\n[ "$4" != Permissions ] || exit 1\n' >"$HOME/.claude/skills/coh-settings/settings.sh"
  exits 1 "$coordinator" web "$repo"; has "can't read Permissions in the settings of app"; not_called "agent start"
}

# Only one flag given: the lines for the others must not end the script.
the_settings_for_all_projects_count() {
  role
  "$root/skills/coh-settings/settings.sh" --shared set Permissions manual >/dev/null
  "$root/skills/coh-settings/settings.sh" --shared set "Compact at" 150k >/dev/null
  passes "$coordinator" web "$repo"
  has "permissions manual"; has "compacts at 150000 tokens"
  has "settings: $HOME/.config/heel/settings.md"
  passes "$coordinator" two "$repo" --permissions acceptEdits
  has "permissions acceptEdits"; has "compacts at 150000 tokens"
}

the_coordinator_gets_its_own_model_and_effort() {
  role
  "$root/skills/coh-settings/settings.sh" --shared set "Lead model" sonnet >/dev/null
  passes "$coordinator" init "$repo"; lacks "model"
  ! grep "agent start.* --model\|agent start.* --effort" "$FAKE/calls" || fail "it got one"
  passes "$coordinator" one "$repo" --coordinator-model "opus xhigh"
  has "permissions auto, model opus, effort xhigh"
  equals "$(grep '^herdr agent start one-coord ' "$FAKE/calls" | sed 's/.* --model /--model /')" "--model opus --effort xhigh"
  passes "$coordinator" two "$repo" --coordinator-model "default max"
  equals "$(grep '^herdr agent start two-coord ' "$FAKE/calls" | sed 's/.* --effort /--effort /')" "--effort max"
  # The general session isn't the coordinator.
  mkdir "$T/desk"; "$root/skills/coh-settings/settings.sh" --shared set "Coordinator model" "opus max" >/dev/null
  passes "$coordinator" init "$T/desk"
  grep -q '^herdr agent start desk-coord .* --model opus --effort max$' "$FAKE/calls" || fail "the coordinator lacks it"
  ! grep '^herdr agent start desk-general .* --model' "$FAKE/calls" || fail "general got it"
}

# It has to come up all the same: the user may be away, and it says so.
a_wrong_model_in_the_settings_file_starts_it_without() {
  role
  by_hand "Coordinator model" "opus hihg"
  passes "$coordinator" one "$repo"
  has "Coordinator effort in the settings of app: Claude Code has no effort hihg"
  has "permissions auto, model opus"; ! grep "agent start.* --effort" "$FAKE/calls" || fail "it got that effort"; called "agent start one-coord "
  by_hand "Coordinator model" "opus for now"
  passes "$coordinator" two "$repo"
  has "isn't a model: opus for now"; lacks ", model"
  by_hand "Coordinator model" auto
  passes "$coordinator" four "$repo"
  has "isn't a model: auto"; lacks ", model"; ! grep "agent start four.* --model" "$FAKE/calls" || fail "it got it"
  by_hand "Coordinator model" "claude-haiku-4-5 high"
  passes "$coordinator" three "$repo"
  has "claude-haiku-4-5 has no effort levels"
}

settings_that_cant_be_read_start_nothing() {
  role
  "$root/skills/coh-settings/settings.sh" --shared set "Coordinator model" opus >/dev/null
  chmod 000 "$HOME/.config/heel/settings.md"
  exits 1 "$coordinator" web "$repo"
  has "coh: can't read $HOME/.config/heel/settings.md, so nothing was started"
  nothing_opened
}

one_flag_alone_is_enough() {
  role
  passes "$coordinator" web "$repo" --review thorough
  has "coordinator web "
  equals "$(setting Review)" thorough
  equals "$(setting Workers)" none
  [[ ! -e $HOME/.config/heel/settings.md ]] || fail "a flag counts for its project alone"
}

no_repo_runs_in_a_plain_folder() {
  role
  mkdir "$T/desk"
  passes "$coordinator" --no-repo desk "$T/desk"
  has "$T/desk, in place"
}

# init_name <folder> <name>
init_name() {
  mkdir -p "$T/folders/$1"
  passes "$coordinator" init "$T/folders/$1" --no-general
  has "coordinator $2 "
}

init_turns_the_folder_name_into_a_herdr_name() {
  role
  init_name plain plain
  init_name My.Big_Project my-big_project
  init_name 'two words' two-words
  init_name 2nd-site nd-site
  init_name _.notes notes
}

init_cuts_a_long_folder_name() {
  role
  init_name abcdefghijklmnopqrstuvwxyz-and-more abcdefghijklmnopqrstuvwx
  # With the general session too: the fake herdr refuses a name over 32 characters.
  passes "$coordinator" init "$T/folders/abcdefghijklmnopqrstuvwxyz-and-more"
}

init_refuses_a_folder_name_without_letters() {
  role
  mkdir "$T/2026"
  exits 1 "$coordinator" init "$T/2026" --no-general
  has "name must match"
  nothing_opened
}

# session_settings <agent>: what that Claude got in --settings, which comes last.
session_settings() { sed -n "s/^herdr agent start $1 .* --settings //p" "$FAKE/calls"; }
# compaction <agent>: the part of it that says when to compact.
compaction() { session_settings "$1" | jq -c '{autoCompactWindow, env}'; }
no_size_in_herdrs_environment() { [[ ! -s $FAKE/compact-env ]] || fail "herdr was called with $(cat "$FAKE/compact-env")"; }
compacts_at_no_set_size() { not_called autoCompactWindow; not_called COMPACT; }
compacts_at() { echo "{\"autoCompactWindow\":$1,\"env\":{\"COH_REVIEW_HOOK\":\"1\",\"CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS\":\"$1\"}}"; }

it_compacts_at_what_the_project_says() {
  role
  passes "$coordinator" one "$repo"
  lacks "compacts at"
  compacts_at_no_set_size
  passes "$coordinator" two "$repo" --compact-at 150k
  has "compacts at 150000 tokens"
  equals "$(compaction two-coord)" "$(compacts_at 150000)"
  passes "$coordinator" three "$repo"
  equals "$(compaction three-coord)" "$(compacts_at 150000)"
  [[ ! -e $HOME/.claude/settings.json ]] || fail "it wrote the user's settings"
}

a_wrong_size_in_the_settings_file_sets_none() {
  role
  by_hand "Compact at" 50k
  passes "$coordinator" web "$repo"
  has "isn't a number of tokens of 100000 or more: 50k"
  compacts_at_no_set_size
}

# As when coh runs in a coordinator that compacts early, or the user's shell exports these.
a_size_in_the_callers_environment_is_not_passed_on() {
  role; dashboard_installed
  export CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS=120000 CLAUDE_CODE_AUTO_COMPACT_WINDOW=120000
  passes "$coordinator" init "$repo"
  called "worktree create "; called "agent start app-coord "; called "agent start app-general "
  compacts_at_no_set_size
  no_size_in_herdrs_environment
  passes "$coordinator" web "$repo" --compact-at 150k
  equals "$(compaction web-coord)" "$(compacts_at 150000)"
  no_size_in_herdrs_environment
}

only_the_coordinator_compacts_early() {
  role; dashboard_installed
  passes "$coordinator" init "$repo" --compact-at 120k
  equals "$(session_settings app-coord | jq .autoCompactWindow)" 120000
  equals "$(grep -c autoCompactWindow "$FAKE/calls")" 1
  # A lead that this coordinator starts, with its variable set, and that lead's worker.
  export CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS=120000
  : >"$FAKE/calls"; rm -f "$FAKE/compact-env"
  passes "$root/skills/coh-kickoff/start-lead.sh" fix/x
  called "agent start fix-x "
  cd "$HOME/.herdr/worktrees/app/fix-x" || exit 1
  workspace w1 "$PWD" fix-x; agent w1 fix-x working
  HERDR_WORKSPACE_ID=w1 passes "$root/skills/coh-kickoff/start-worker.sh" tests
  called "agent start fix-x-tests "
  not_called autoCompactWindow
  not_called COMPACT
  no_size_in_herdrs_environment
}

themes_installed() { mkdir -p "$HOME/.claude/themes"; ln -s "$root"/themes/*.json "$HOME/.claude/themes/"; }
# look <agent>: the part of its settings that colors the user's messages.
look() { session_settings "$1" | jq -c '{theme, maxProseWidth}'; }
no_color() { not_called '"theme"'; not_called maxProseWidth; }

the_users_messages_get_the_color_of_the_project() {
  role; themes_installed
  passes "$coordinator" init "$repo" --message-color purple
  equals "$(look app-coord)" '{"theme":"custom:co-herdr-purple","maxProseWidth":90}'
  equals "$(session_settings app-general)" '{"theme":"custom:co-herdr-purple","maxProseWidth":90}'
  # Without a repository too, where general has no branch to follow.
  mkdir "$T/desk"
  passes "$coordinator" init "$T/desk" --message-color blue-light
  equals "$(session_settings desk-general)" '{"theme":"custom:co-herdr-blue-light","maxProseWidth":90}'
  [[ ! -e $HOME/.claude/settings.json ]] || fail "it wrote the user's settings"
}

without_a_color_nothing_about_it_is_passed() {
  role; themes_installed
  passes "$coordinator" one "$repo"
  passes "$coordinator" two "$repo" --message-color off
  equals "$(session_settings two-coord)" "$(session_settings one-coord)"
  no_color
}

a_color_that_cant_be_used_is_named_and_left_out() {
  role
  passes "$coordinator" one "$repo" --message-color blue
  has "the message color blue isn't installed"
  themes_installed
  by_hand "Message color" pink
  passes "$coordinator" two "$repo"
  has "blue-light, teal-light, purple-light, amber-light: pink. Going without"
  no_color
}

# herdr_theme <name>: the theme in herdr's config.
herdr_theme() { mkdir -p "$HOME/.config/herdr"; printf '[theme]\nname = "%s"\n' "$1" >"$HOME/.config/herdr/config.toml"; }

the_color_theme_goes_by_herdrs() {
  role; herdr_theme nord
  local file="$HOME/.claude/themes/co-herdr-theme.json"
  passes "$coordinator" init "$repo" --message-color theme
  equals "$(look app-coord)" '{"theme":"custom:co-herdr-theme","maxProseWidth":90}'
  equals "$(session_settings app-general)" '{"theme":"custom:co-herdr-theme","maxProseWidth":90}'
  equals "$(jq -c '[.base, .overrides.claude]' "$file")" '["dark","#81a1c1"]'
  herdr_theme tokyo-night-day
  passes "$coordinator" web "$repo"
  equals "$(jq -c '[.base, .overrides.claude]' "$file")" '["light","#2e7de9"]'
  equals "$(ls "$HOME/.claude/themes")" co-herdr-theme.json
}

a_theme_of_the_users_with_that_name_is_kept() {
  role
  local themes="$HOME/.claude/themes" n
  mkdir -p "$themes"
  for n in one two; do
    echo "{\"name\": \"$n\"}" >"$themes/co-herdr-theme.json"
    passes "$coordinator" "$n" "$repo" --message-color theme
    equals "$(jq -r .name "$themes/co-herdr-theme.json")" "co-herdr, as herdr's theme"
  done
  equals "$(cat "$themes/co-herdr-theme.json.before-co-herdr" "$themes/co-herdr-theme.json.before-co-herdr.2")" '{"name": "one"}
{"name": "two"}'
  passes "$coordinator" three "$repo"
  equals "$(find "$themes" -type f | wc -l | tr -d ' ')" 3  # ours isn't kept
}

every_color_has_a_theme() {
  local color
  # shellcheck source=agents/claude.sh
  source "$root/agents/claude.sh"
  for color in $agent_message_colors; do
    passes "$root/skills/coh-settings/settings.sh" set "Message color" "$color"
    [[ $color != theme ]] || continue  # written, not linked
    passes jq -e '(.base | IN("dark", "light")) and (.overrides.userMessageBackground | test("^#[0-9a-f]{6}$"))' "$root/themes/co-herdr-$color.json"
  done
  equals "$(find "$root/themes" -type f | wc -l | tr -d ' ')" "$(($(wc -w <<<"$agent_message_colors") - 1))"
}

dashboard_installed() { ln -s "$root/dashboard" "$HOME/.config/heel/dashboard"; }
# layout <folder> [<flag>]: exactly the calls that open the dashboard there, in order.
layout() {
  # shellcheck disable=SC2088  # typed as it is: the pane's shell expands it
  local pane="~/.local/bin/coh"
  equals "$(grep -E '^herdr pane (split|rename|run|swap|close)' "$FAKE/calls")" "herdr pane split pNew --direction right --ratio 0.55 --cwd $1 --no-focus
herdr pane rename p1 report
herdr pane run p1 $pane report${2:+ $2}
herdr pane split p1 --direction down --ratio 0.7 --cwd $1 --no-focus
herdr pane rename p2 usage
herdr pane run p2 $pane usage${2:+ $2}"
}

a_new_coordinator_opens_with_the_dashboard() {
  role; dashboard_installed
  passes "$coordinator" web "$repo"
  layout "$FAKE/worktrees/web-coord"
}

# tab_names: the names given to tabs, in order.
tab_names() { sed -n 's/^herdr tab rename wNew:t1 //p' "$FAKE/calls" | xargs; }

the_first_tabs_are_named() {
  role
  passes "$coordinator" web "$repo"
  equals "$(tab_names)" coordinator
  : >"$FAKE/calls"
  passes "$coordinator" init "$repo"
  equals "$(tab_names)" "coordinator general"
  mkdir "$T/desk"
  : >"$FAKE/calls"
  passes "$coordinator" --no-repo web "$T/desk"
  equals "$(tab_names)" coordinator
  : >"$FAKE/calls"
  passes "$coordinator" init "$T/desk"
  equals "$(tab_names)" "coordinator general"
}

a_tab_that_cant_be_named_stops_nothing() {
  role
  touch "$FAKE/tab-rename-fails"
  passes "$coordinator" init "$repo"
  has "couldn't name the tab general"
  called "agent prompt app-coord"
  called "agent start app-general"
}

the_dashboard_opens_before_the_first_prompt() {
  role; dashboard_installed
  passes "$coordinator" web "$repo"
  [[ $(grep -nE 'pane run|agent prompt' "$FAKE/calls" | tail -1) == *"agent prompt"* ]] || fail "$(cat "$FAKE/calls")"
}

layout_takes_a_panes_name_and_needs_the_dashboard() {
  exits 2 "$coordinator" layout web
  exits 1 "$coordinator" layout
  has "run co-herdr's install.sh again"
  HERDR_ENV="" exits 1 "$coordinator" layout
  has "in a terminal inside herdr"
}

init_opens_one_dashboard_and_none_for_general() {
  role; dashboard_installed
  passes "$coordinator" init "$repo"
  called "agent start app-general"
  layout "$FAKE/worktrees/app-coord"
}

without_a_repository_the_dashboard_knows_it() {
  role; dashboard_installed
  mkdir "$T/desk"
  passes "$coordinator" --no-repo desk "$T/desk"
  layout "$T/desk" --no-repo
}

a_failed_split_still_starts_the_coordinator() {
  role; dashboard_installed
  local n
  for n in 1 2; do
    : >"$FAKE/calls"
    rm -f "$FAKE/panes"
    echo "$n" >"$FAKE/split-fails"
    passes "$coordinator" "web$n" "$repo"
    has "its dashboard didn't open completely"
    has "coordinator web$n "
    called "agent prompt web$n-coord"
    equals "$(grep -c '^herdr pane split' "$FAKE/calls")" "$n"
  done
}

without_the_dashboard_installed_it_says_so_and_starts() {
  role
  passes "$coordinator" web "$repo"
  has "run co-herdr's install.sh again"
  not_called "pane split"
}

the_coordinator_gets_the_status_line_and_general_does_not() {
  role; dashboard_installed
  passes "$coordinator" init "$repo"
  equals "$(session_settings app-coord | jq -c .statusLine)" '{"type":"command","command":"~/.config/heel/dashboard/status-line.sh"}'
  [[ $(grep 'agent start app-general' "$FAKE/calls") != *--settings* ]] || fail "general got it too"
}

the_coordinator_goes_without_what_its_role_never_uses() {
  role; dashboard_installed
  passes "$coordinator" init "$repo"
  local got; got=$(session_settings app-coord)
  equals "$(jq -c '[.enableArtifact, .permissions.deny]' <<<"$got")" '[false,["Workflow","ReportFindings","ScheduleWakeup","Agent(claude-code-guide)","Agent(statusline-setup)","Agent(Plan)"]]'
  # Skills are only shortened to their names, never turned off, and its own not even that.
  equals "$(jq -c '[.skillOverrides[]] | unique' <<<"$got")" '["name-only"]'
  equals "$(jq -c '.skillOverrides | [has("code-review"), has("anthropic-skills:docs")]' <<<"$got")" '[true,true]'
  local skill
  for skill in "$root"/skills/*/; do
    skill=$(basename "$skill")
    equals "$(jq --arg skill "$skill" '.skillOverrides | has($skill)' <<<"$got")" false
  done
}

only_the_coordinator_goes_without() {
  role; dashboard_installed
  passes "$coordinator" init "$repo"
  passes "$root/skills/coh-kickoff/start-lead.sh" fix/x
  called "agent start app-general "
  called "agent start fix-x "
  equals "$(grep -c -e enableArtifact -e skillOverrides -e ScheduleWakeup "$FAKE/calls")" 1
  [[ ! -e $HOME/.claude/settings.json ]] || fail "it wrote the user's settings"
}

init_in_a_worktree_takes_the_repos_name() {
  role
  worktree feat/x
  passes "$coordinator" init "$path" --no-general
  has "coordinator app "
}

check wrong_flag_values_are_refused_by_name
check wrong_calls_exit_2
check general_goes_only_with_init
check wrong_names_and_places_are_refused
check a_missing_role_is_refused
check without_a_login_nothing_starts
check starts_without_flags_or_settings
check every_flag_is_written_to_the_settings
check without_the_settings_program_nothing_starts
check the_settings_for_all_projects_count
check the_coordinator_gets_its_own_model_and_effort
check a_wrong_model_in_the_settings_file_starts_it_without
check settings_that_cant_be_read_start_nothing
check one_flag_alone_is_enough
check no_repo_runs_in_a_plain_folder
check init_turns_the_folder_name_into_a_herdr_name
check init_cuts_a_long_folder_name
check init_refuses_a_folder_name_without_letters
check init_in_a_worktree_takes_the_repos_name
check a_new_coordinator_opens_with_the_dashboard
check the_first_tabs_are_named
check a_tab_that_cant_be_named_stops_nothing
check the_dashboard_opens_before_the_first_prompt
check layout_takes_a_panes_name_and_needs_the_dashboard
check it_compacts_at_what_the_project_says
check a_wrong_size_in_the_settings_file_sets_none
check a_size_in_the_callers_environment_is_not_passed_on
check only_the_coordinator_compacts_early
check the_users_messages_get_the_color_of_the_project
check without_a_color_nothing_about_it_is_passed
check a_color_that_cant_be_used_is_named_and_left_out
check a_theme_of_the_users_with_that_name_is_kept
check every_color_has_a_theme
check the_color_theme_goes_by_herdrs
check init_opens_one_dashboard_and_none_for_general
check without_a_repository_the_dashboard_knows_it
check a_failed_split_still_starts_the_coordinator
check without_the_dashboard_installed_it_says_so_and_starts
check the_coordinator_gets_the_status_line_and_general_does_not
check the_coordinator_goes_without_what_its_role_never_uses
check only_the_coordinator_goes_without
finish
