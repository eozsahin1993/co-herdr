#!/usr/bin/env bash
# bin/old-names.sh: whoever had Heel by its old names keeps them, and nobody else gets them. All about the old names is
# here, but what bin/move.sh does with the old folders, and what get.sh does with an old clone.
# shellcheck disable=SC2016  # the $ in quotes are for other shells
# shellcheck source=tests/throwaway.sh
source "$(dirname "$0")/throwaway.sh"
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

skills_then=(coh coh-cleanup coh-kickoff coh-review coh-settings coh-watch)
colors=(blue teal purple amber blue-light teal-light purple-light amber-light)

# had_it [<clone>]: a home as an install of co-herdr 0.3.0 left it, with this checkout pulled into its clone.
had_it() {
  local name
  clone=${1:-$HOME/.local/share/co-herdr} old="$HOME/.claude/co-herdr" new="$HOME/.config/heel"
  mkdir -p "$clone" "$HOME/.local/bin" "$HOME/.claude/themes" "$HOME/.claude/skills/herdr" "$old/projects" "$old/state"
  (cd "$root" && git ls-files -z --cached --others --exclude-standard | xargs -0 tar cf - 2>/dev/null) | tar xf - -C "$clone"
  mkdir -p "$clone/dashboard/bin"; cp "$program" "$clone/dashboard/bin/"; echo old >"$clone/dashboard/bin/coh-panes-0123456789ab"
  (cd "$clone" && git init -q && git symbolic-ref HEAD refs/heads/main && git add -A && git commit -qm Heel)
  rm "$HOME/.claude/skills/heel-settings"  # lib.sh's, which leads into this checkout
  echo skill >"$HOME/.claude/skills/herdr/SKILL.md"
  ln -s "$clone/bin/coh" "$HOME/.local/bin/coh"
  for name in "${skills_then[@]}"; do ln -s "$clone/skills/$name" "$HOME/.claude/skills/$name"; done
  for name in "${colors[@]}"; do ln -s "$clone/themes/co-herdr-$name.json" "$HOME/.claude/themes/co-herdr-$name.json"; done
  ln -s "$clone/roles/coordinator.md" "$old/coordinator.md"; ln -s "$clone/dashboard" "$old/dashboard"
  printf '# app\n\n- Merge: me\n' >"$old/projects/app.md"
}
snapshot() { find "$HOME" -path "$clone" -prune -o -print | sort | while IFS= read -r p; do if [[ -L $p ]]; then echo "$p -> $(readlink "$p")"; elif [[ -f $p ]]; then echo "$p $(cksum <"$p")"; else echo "$p"; fi; done; }
# listed: the skills that Claude Code lists: those with a SKILL.md.
listed() { (cd "$HOME/.claude/skills" && for s in */SKILL.md; do echo "${s%/*}"; done) | LC_ALL=C sort | xargs; }
in_terminal() { python3 -I "$root/tests/terminal.py" -- "$@"; }

an_update_brings_the_new_names_and_the_old_ones_go_on_working() {
  had_it
  passes "$clone/install.sh" --main
  has "it's called Heel now: type heel in a terminal, and /heel in Claude. coh goes on working, and so does /coh"
  local name before
  for name in "$HOME/.local/bin/heel" "$HOME/.local/bin/coh"; do equals "$("$name" --version)" "$(bash -c 'source "$1/bin/version.sh"; version_of "$1"' _ "$clone")"; done
  # Each skill once: the old ones are only for sessions that call their scripts by the path. /coh is only for the user.
  equals "$(listed)" "coh heel heel-cleanup heel-kickoff heel-review heel-settings heel-watch herdr"
  grep -qx 'disable-model-invocation: true' "$HOME/.claude/skills/coh/SKILL.md" || fail "Claude finds /coh by itself"
  for name in heel coh; do equals "$("$HOME/.claude/skills/$name-settings/settings.sh" --project app get Merge)" me; done
  [[ $old -ef $new && -r $old/coordinator.md && -x $old/dashboard/status-line.sh ]] || fail "the old folder leads nowhere"
  equals "$(find "$HOME/.claude/themes" -name 'co-herdr*')" ""
  equals "$(cd "$clone/dashboard/bin" && echo coh-panes-*)" "coh-panes-*"
  equals "$(find "$HOME" -type l ! -path "$clone/themes/*" ! -exec test -e {} \; -print; find "$HOME" -name '*.before-*')" ""
  before=$(snapshot)
  passes "$clone/install.sh" --main; lacks "linked "; lacks "called Heel now"
  equals "$(snapshot)" "$before"
}

a_new_install_gets_none_of_them() {
  local clone="$T/heel"
  mkdir -p "$clone" "$HOME/.claude/skills/herdr"; echo skill >"$HOME/.claude/skills/herdr/SKILL.md"
  (cd "$root" && git ls-files -z --cached --others --exclude-standard | xargs -0 tar cf - 2>/dev/null) | tar xf - -C "$clone"
  mkdir -p "$clone/dashboard/bin"; cp "$program" "$clone/dashboard/bin/"
  passes "$clone/install.sh" --main; lacks "coh"; lacks "co-herdr"; lacks "coordinator goes on"
  equals "$(find "$HOME" -name '*coh*' -o -name 'co-herdr*' -o -name herdr-coord -o -name coordinator)" ""
}

one_from_when_it_was_coordinator_keeps_that() {
  had_it
  ln -s "$clone/bin/coordinator" "$HOME/.local/bin/coordinator"; rm "$HOME/.local/bin/coh"
  passes "$clone/install.sh" --main; has "coordinator goes on working"; lacks "and so does /coh"
  equals "$("$HOME/.local/bin/coordinator" --version)" "$("$HOME/.local/bin/heel" --version)"
  [[ ! -L $HOME/.local/bin/coh ]] || fail "it got coh too"
}

what_is_the_users_own_stays() {
  had_it
  rm "$HOME/.local/bin/coh" "$HOME/.claude/skills/coh-watch" "$HOME/.claude/skills/coh-review" "$HOME/.claude/themes/co-herdr-blue.json"
  echo mine >"$HOME/.local/bin/coh"; mkdir "$HOME/.claude/skills/coh-watch"; echo mine >"$HOME/.claude/skills/coh-watch/SKILL.md"
  mkdir -p "$T/mine/skills/coh-review"; ln -s "$T/mine/skills/coh-review" "$HOME/.claude/skills/coh-review"
  echo '{"name": "mine"}' >"$HOME/.claude/themes/co-herdr-blue.json"
  # Links of theirs: to a theme by the name of one of ours, to one that we never had, and to one on a disk that isn't there now.
  mkdir "$T/mine/themes"; echo '{}' | tee "$T/mine/themes/co-herdr-teal.json" >"$T/mine/themes/co-herdr-mine.json"
  local name; for name in teal mine gone; do ln -sf "$T/mine/themes/co-herdr-$name.json" "$HOME/.claude/themes/co-herdr-$name.json"; done
  passes "$clone/install.sh" --main
  equals "$(find "$HOME/.claude/themes" -name 'co-herdr*' | sed 's/.*co-herdr-//' | sort | xargs)" "blue.json gone.json mine.json teal.json"
  equals "$(cat "$HOME/.local/bin/coh" "$HOME/.claude/skills/coh-watch/SKILL.md" "$HOME/.claude/themes/co-herdr-blue.json")" $'mine\nmine\n{"name": "mine"}'
  equals "$(readlink "$HOME/.claude/skills/coh-review")" "$T/mine/skills/coh-review"
  passes "$HOME/.local/bin/heel" uninstall --yes
  [[ -e $HOME/.local/bin/coh && -d $HOME/.claude/skills/coh-watch && -L $HOME/.claude/skills/coh-review && -e $HOME/.claude/themes/co-herdr-blue.json ]] || fail "uninstall took something of the user's"
}

# As when they cloned it anew: the old names lead where the new ones do.
from_another_clone_they_go_along() {
  had_it "$T/first"
  cp -R "$clone" "$T/second"
  passes "$T/second/install.sh" --main
  equals "$(readlink "$HOME/.local/bin/coh") $(readlink "$HOME/.claude/skills/coh-watch")" "$T/second/bin/coh $T/second/skills/coh-watch"
  equals "$(find "$HOME" -name 'co*h*.before-*')" ""
}

# In a copy where each script says only which one it is.
each_old_script_runs_the_new_one() {
  local file to
  mkdir "$T/copy"; (cd "$root" && tar cf - bin skills roles) | tar xf - -C "$T/copy"
  for file in "$T"/copy/skills/heel*/*.sh "$T/copy/bin/heel"; do printf '#!/bin/sh\necho "%s $*"\n' "${file#"$T/copy/"}" >"$T/said"; chmod +x "$T/said"; cp "$T/said" "$file.new"; mv "$file.new" "$file"; done
  # What was there in co-herdr 0.3.0, and on main right before the new name.
  for file in cleanup/sweep{,-loop} kickoff/{order,queue,start-{helper,lead,worker}} review/{hook,review,reviewing} settings/settings \
    watch/{answer,handover,hook,may-merge,quiet,topic,wait-{agent,worker},waiting,watch-ci}; do
    case $file in */start-helper) to=kickoff/start-worker ;; */wait-worker) to=watch/wait-agent ;; *) to=$file ;; esac
    equals "$("$T/copy/skills/coh-$file.sh" "a b" c)" "skills/heel-$to.sh a b c"
  done
  for file in start cleanup; do equals "$("$T/copy/skills/coh/$file.sh" x)" "skills/heel/$file.sh x"; done
  # Through the link in the home, and on a macOS whose readlink knows no -f.
  mkdir -p "$HOME/.claude/skills" "$T/older"; ln -s "$T/copy/skills/coh-watch" "$HOME/.claude/skills/coh-watch"
  printf '#!/bin/sh\n[ "$1" != -f ] || exit 1\nexec %s "$@"\n' "$(command -v readlink)" >"$T/older/readlink"; chmod +x "$T/older/readlink"
  equals "$(PATH="$T/older:$PATH" "$HOME/.claude/skills/coh-watch/hook.sh" x)" "skills/heel-watch/hook.sh x"
  for file in coh coordinator; do equals "$("$T/copy/bin/$file" "a b" c)" "bin/heel a b c"; done
  # And the texts that a lead or a worker was told to read.
  for file in brief lead worker-brief helper-brief; do [[ -s $root/skills/coh-kickoff/$file.md ]] || fail "$file.md is gone"; done
}

coh_says_the_new_name_once() {
  had_it; "$clone/install.sh" --main >/dev/null 2>&1
  local coh="$HOME/.local/bin/coh"
  passes "$coh" --version; lacks "is called heel now"   # not in a script
  passes in_terminal "$coh" bar; lacks "is called heel now"   # nor in herdr's bar
  passes in_terminal "$coh" --version; has "coh is called heel now, and coh goes on working."
  passes in_terminal "$coh" --version; lacks "is called heel now"
}

slash_coh_does_what_slash_heel_does() {
  had_it; "$clone/install.sh" --main >/dev/null 2>&1
  local skill="$HOME/.claude/skills/coh" new_text
  new_text=$(awk 'n > 1; /^---$/ { n++ }' "$clone/skills/heel/SKILL.md")
  passes "$skill/heel.sh"; has "/coh is called /heel now, and /coh goes on working."
  lacks 'ARGUMENTS'; lacks 'CLAUDE_SKILL_DIR'; has "/skills/coh/start.sh"
  passes "$skill/heel.sh"; lacks "is called /heel now"
  equals "$(wc -l <<<"$out" | tr -d ' ')" "$(wc -l <<<"$new_text" | tr -d ' ')"
  # What it may run without asking is the same, by its own path, and heel.sh.
  equals "$(sed -n 's/^allowed-tools: //p' "$skill/SKILL.md")" "Bash(\"\${CLAUDE_SKILL_DIR}/heel.sh\"), $(sed -n 's/^allowed-tools: //p' "$clone/skills/heel/SKILL.md")"
}

variables_of_an_open_session_count() {
  exits 1 env COH_WORKER=1 "$root/skills/heel-kickoff/start-lead.sh" feat/x; has "worker"
  exits 1 env HERDR_COORD_HELPER=1 "$root/skills/coh-kickoff/start-worker.sh" more; has "worker"
  # What keeps a trial away from the user's own files.
  exits 1 env -u HEEL_ONLY_IN COH_ONLY_IN="$T/elsewhere" "$root/bin/move.sh"; has "$T/elsewhere"
  # The new one wins.
  passes env HEEL_ONLY_IN="$T" COH_ONLY_IN="$T/elsewhere" "$root/bin/move.sh"
}

a_theme_stays_while_something_uses_it() {
  had_it
  echo 'claude --settings {"theme":"custom:co-herdr-blue"}' >"$FAKE/commands"
  passes "$clone/install.sh" --main
  equals "$(cd "$HOME/.claude/themes" && echo *) $(jq -r .name "$HOME/.claude/themes/co-herdr-blue.json")" "co-herdr-blue.json heel-theme.json Heel, as herdr's theme"
  # A lead has it in a file. One with a new theme, or without any, keeps no old one.
  local file="$T/a repo/feat-x.settings.json"; mkdir "${file%/*}"
  echo "claude --permission-mode auto --settings $file" >"$FAKE/commands"
  echo '{"theme":"custom:co-herdr-blue"}' >"$file"; passes "$clone/install.sh" --main; [[ -e $HOME/.claude/themes/co-herdr-blue.json ]] || fail "an open lead's theme is gone"
  # Some other program's command isn't UTF-8.
  printf 'an app \377\376\nclaude --permission-mode auto --settings %s\n' "$file" >"$FAKE/commands"
  LC_ALL=en_US.UTF-8 passes "$clone/install.sh" --main; [[ -e $HOME/.claude/themes/co-herdr-blue.json ]] || fail "it's gone, as another program's command is no text"
  rm "$file"; passes "$clone/install.sh" --main; [[ -e $HOME/.claude/themes/co-herdr-blue.json ]] || fail "it's gone, and nobody knows whether the lead has it"
  echo '{"theme":"custom:heel-blue"}' >"$file"; passes "$clone/install.sh" --main; equals "$(find "$HOME/.claude/themes" -name 'co-herdr*')" ""
  ln -s "$clone/themes/co-herdr-teal.json" "$HOME/.claude/themes/co-herdr-teal.json"
  rm "$FAKE/commands"; echo '{"theme": "custom:co-herdr-teal"}' >"$HOME/.claude/settings.json"
  passes "$clone/install.sh" --main; [[ -e $HOME/.claude/themes/co-herdr-teal.json ]] || fail "the user's own theme is gone"
  echo '{}' >"$HOME/.claude/settings.json"
  # The one that the panes' program made, too.
  echo '{"name": "co-herdr, as herdr'"'"'s theme"}' >"$HOME/.claude/themes/co-herdr-theme.json"
  passes "$clone/install.sh" --main; equals "$(find "$HOME/.claude/themes" -name 'co-herdr*')" ""
}

# herdr's config with the look and the key, as they were written before the new name.
then_config() {
  export HERDR_CONFIG_PATH="$HOME/.config/herdr/config.toml"; mkdir -p "$(dirname "$HERDR_CONFIG_PATH")"
  printf 'onboarding = false\n' >"$HERDR_CONFIG_PATH"
  "$root/dashboard/sidebar.sh" --write >/dev/null; "$root/bin/heel" key --write >/dev/null
  cp "$HERDR_CONFIG_PATH" "$T/now"
  bash -c 'source "$1/bin/old-names.sh"; old_words "$(cat "$2")"' _ "$root" "$T/now" >"$HERDR_CONFIG_PATH"
  equals "$(grep -c 'co-herdr\|bin/coh bar' "$HERDR_CONFIG_PATH")" 3
  equals "$(grep -c 'Heel\|heel bar' "$HERDR_CONFIG_PATH")" 0
}
the_lines_in_herdrs_config_get_the_new_name() {
  then_config
  passes "$root/dashboard/sidebar.sh" --update; has "updated the lines"; lacks "the project is now behind"
  equals "$(cat "$HERDR_CONFIG_PATH")" "$(cat "$T/now")"
  passes "$root/dashboard/sidebar.sh" --update; equals "$out" ""
  # Also with only the key there. And in a config that can't be written, nothing is said: they work as they are.
  printf "# The coordinator of the project you're in: added by co-herdr.\n[[keys.command]]\ncommand = \"heel.open\"\n" >"$HERDR_CONFIG_PATH"
  passes "$root/dashboard/sidebar.sh" --update; equals "$(head -n 1 "$HERDR_CONFIG_PATH")" "# The coordinator of the project you're in: added by Heel."
  then_config; chmod 444 "$HERDR_CONFIG_PATH"
  passes "$root/dashboard/sidebar.sh" --update; equals "$out" ""; equals "$(grep -c 'co-herdr\|bin/coh bar' "$HERDR_CONFIG_PATH")" 3
  chmod 644 "$HERDR_CONFIG_PATH"
}
lines_by_the_old_name_can_be_taken_out() {
  then_config
  passes "$root/bin/heel" key --remove; passes "$root/dashboard/sidebar.sh" --remove
  equals "$(cat "$HERDR_CONFIG_PATH")" "onboarding = false"
}

uninstall_takes_them_all() {
  had_it; "$clone/install.sh" --main >/dev/null 2>&1; then_config
  git clone -q --bare "$clone" "$T/source.git"
  git -C "$clone" remote add origin "$T/source.git"; git -C "$clone" fetch -q
  ln -s "$clone/bin/coordinator" "$HOME/.local/bin/coordinator"; ln -s "$new" "$HOME/.claude/herdr-coord"
  ln -s "$clone/themes/co-herdr-blue.json" "$HOME/.claude/themes/co-herdr-blue.json"
  ln -s heel-theme.json "$HOME/.claude/themes/heel-teal.json"
  passes "$HOME/.local/bin/coh" uninstall --yes
  equals "$(find "$HOME" \( -name '*coh*' -o -name 'co-herdr*' -o -name herdr-coord -o -name coordinator -o -name 'heel*' \) ! -path "$new" ! -path "$HOME/.local/state/heel")" ""
  equals "$(cat "$HERDR_CONFIG_PATH")" "onboarding = false"
  equals "$(cat "$new/projects/app.md")" $'# app\n\n- Merge: me'
}

# In a chat that is open since before, the user types what they are used to.
coh_yourself_lifts_the_guard_too() {
  export CLAUDE_CODE_SESSION_ID=s1
  local prompt='{"hook_event_name": "UserPromptSubmit", "cwd": "/work/app", "prompt": "/coh yourself fix it"}'
  local edit='{"hook_event_name": "PreToolUse", "tool_name": "Edit", "cwd": "/work/app", "tool_input": {"file_path": "/work/app/a.md"}}'
  equals "$("$root/bin/guard.sh" <<<"$edit" | jq -r .hookSpecificOutput.permissionDecision)" deny
  "$root/bin/guard.sh" <<<"$prompt" >/dev/null
  equals "$("$root/bin/guard.sh" <<<"$edit")" ""
}

release_notes_say_the_new_name() {
  equals "$(bash -c 'source "$1/bin/old-names.sh"; new_words "$2"' _ "$root" "coh help, /coh settings and coh-watch in co-herdr, coherent")" "heel help, /heel settings and heel-watch in Heel, coherent"
}

check an_update_brings_the_new_names_and_the_old_ones_go_on_working
check a_new_install_gets_none_of_them
check one_from_when_it_was_coordinator_keeps_that
check what_is_the_users_own_stays
check from_another_clone_they_go_along
check each_old_script_runs_the_new_one
check coh_says_the_new_name_once
check slash_coh_does_what_slash_heel_does
check variables_of_an_open_session_count
check a_theme_stays_while_something_uses_it
check the_lines_in_herdrs_config_get_the_new_name
check lines_by_the_old_name_can_be_taken_out
check uninstall_takes_them_all
check coh_yourself_lifts_the_guard_too
check release_notes_say_the_new_name
finish
