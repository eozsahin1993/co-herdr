#!/usr/bin/env bash
# install.sh, mostly with --dry-run, and the frontmatter of the skills it links.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# Everything in HOME: each path, with a file's checksum or a link's target.
snapshot() {
  find "$HOME" | sort | while IFS= read -r p; do
    if [[ -L $p ]]; then echo "$p -> $(readlink "$p")"
    elif [[ -f $p ]]; then echo "$p $(cksum <"$p")"
    else echo "$p"; fi
  done
}

dry_run() {
  local before after
  before=$(snapshot)
  passes "$root/install.sh" --dry-run
  after=$(snapshot)
  [[ $before == "$after" ]] || fail "it changed HOME:" "$(diff <(echo "$before") <(echo "$after"))"
}

an_empty_home_is_reported_and_left_empty() {
  rm -rf "$HOME"; mkdir "$HOME"
  dry_run
  has "would link $HOME/.local/bin/heel -> $root/bin/heel"
  lacks "bin/coordinator"; lacks "/coh"; lacks "/co-herdr"
  has "would link $HOME/.config/heel/coordinator.md -> $root/roles/coordinator.md"
  has "would link $HOME/.config/heel/dashboard -> $root/dashboard"
  local skill
  for skill in "$root"/skills/heel*/; do
    skill=$(basename "$skill")
    has "would link $HOME/.claude/skills/$skill -> $root/skills/$skill"
  done
  lacks "/.claude/themes"
  has "would install herdr's skill"
}

files_in_the_way_are_reported_and_left_alone() {
  mkdir -p "$HOME/.local/bin" "$HOME/.claude/skills/herdr" "$HOME/.claude/coordinator/projects"
  echo mine >"$HOME/.local/bin/heel"
  ln -s nowhere "$HOME/.claude/skills/heel-watch"
  echo skill >"$HOME/.claude/skills/herdr/SKILL.md"
  echo old >"$HOME/.claude/coordinator/projects/app.md"
  dry_run
  has "would keep $HOME/.local/bin/heel as $HOME/.local/bin/heel.before-heel"
  has "would keep $HOME/.claude/skills/heel-watch as"
  has "would move $HOME/.claude/coordinator/projects/app.md to $HOME/.config/heel/projects/app.md"
  has "ok       $HOME/.claude/skills/herdr/SKILL.md"
}

links_already_there_are_ok() {
  dry_run
  has "ok       $HOME/.claude/skills/heel-settings"
  lacks "would link $HOME/.claude/skills/heel-settings"
}

remote_control_for_every_session_is_pointed_out() {
  echo '{"remoteControlAtStartup": true}' >"$HOME/.claude/settings.json"
  dry_run
  has "remoteControlAtStartup is true"
}

herdrs_integration_is_pointed_out_when_missing() {
  dry_run; lacks "herdr integration install"
  touch "$FAKE/no-integration"
  dry_run; has "run herdr integration install claude in a terminal"
}

# herdr's front page is another program.
without_herdr_it_says_where_to_get_it() {
  local tool
  mkdir "$T/bin"
  for tool in bash basename dirname readlink git jq sed grep awk cat cut tr uname mktemp rm; do ln -s "$(command -v "$tool")" "$T/bin/$tool"; done
  PATH="$T/bin" passes "$root/install.sh" --dry-run
  has "missing  herdr"; has "(https://herdr.dev/tui/)"
}

# As after /coordinator became /heel. Links to elsewhere aren't ours to remove.
a_link_to_a_skill_that_is_gone_is_removed() {
  local skills="$HOME/.claude/skills"
  mkdir -p "$skills/herdr"; echo skill >"$skills/herdr/SKILL.md"
  ln -s "$root/skills/coordinator" "$skills/coordinator"
  ln -s "$T/gone" "$skills/theirs"
  dry_run
  has "would remove $skills/coordinator,"
  lacks "would remove $skills/theirs"
  passes "$root/install.sh"
  [[ ! -L $skills/coordinator ]] || fail "the old link is still there"
  [[ -L $skills/theirs ]] || fail "it removed a link to elsewhere"
  equals "$(readlink "$skills/heel")" "$root/skills/heel"
}

# As an update from when Message color had fixed colors finds it: links to files that are gone from the clone.
the_fixed_colors_are_taken_away() {
  local clone="$T/heel" themes="$HOME/.claude/themes" color data="$HOME/.config/heel"
  copy "$clone"; mkdir -p "$clone/dashboard/bin" "$themes" "$data/projects"; cp "$program" "$clone/dashboard/bin/"; herdrs_skill
  for color in {blue,teal,purple,amber}{,-light}; do ln -s "$clone/themes/heel-$color.json" "$themes/heel-$color.json"; done
  # The user's own, one of them by such a name.
  rm "$themes/heel-amber.json"; echo '{"name": "mine"}' | tee "$themes/heel-amber.json" "$themes/heel-green.json" >"$T/heel-purple.json"
  ln -sf "$T/heel-purple.json" "$themes/heel-purple.json"
  printf '# All projects\n\n- Message color: teal-light\n- a rule\n' >"$data/settings.md"
  printf '# app\n\n- Merge: me\n- Message color: blue\n  as I like it\n' >"$data/projects/app.md"
  # A lead has one, by the file that it was started with.
  echo "claude --settings $T/fix-x.settings.json" >"$FAKE/commands"; echo '{"theme":"custom:heel-blue-light"}' >"$T/fix-x.settings.json"
  # Two don't run, but herdr starts them again, the second in a session of herdr by a name. The file of a third is gone.
  herdr_has "$HOME/.config/herdr" "$T/fix-y.settings.json" "$T/gone.settings.json"; echo '{"theme":"custom:heel-teal"}' >"$T/fix-y.settings.json"
  herdr_has "$HOME/.config/herdr/sessions/work" "$T/fix-z.settings.json"; echo '{"theme":"custom:heel-teal-light"}' >"$T/fix-z.settings.json"
  local before; before=$(ls -l "$themes" "$data" "$data/projects")
  passes "$clone/install.sh" --dry-run --main; has "would link $themes/heel-blue-light.json -> heel-theme.json"; has "would remove Heel's themes"
  has "it would be theme in $data/settings.md, $data/projects/app.md"
  equals "$(ls -l "$themes" "$data" "$data/projects")" "$before"
  passes "$clone/install.sh" --main
  has "so it's theme in $data/settings.md, $data/projects/app.md. As it was: $data/backup"
  equals "$(LC_ALL=C; cd "$themes" && echo *)" "heel-amber.json heel-blue-light.json heel-green.json heel-purple.json heel-teal-light.json heel-teal.json heel-theme.json"
  for color in blue-light teal teal-light; do equals "$(readlink "$themes/heel-$color.json")" heel-theme.json; done
  equals "$(jq -r .name "$themes"/*)" "$(printf '%s\n' mine "Heel, as herdr's theme" mine mine "Heel, as herdr's theme"{,,})"
  equals "$(cat "$data/settings.md" "$data/projects/app.md")" "$(printf '# All projects\n\n- Message color: theme\n- a rule\n# app\n\n- Merge: me\n- Message color: theme\n  as I like it')"
  equals "$(cat "$data/backup/projects/app.md")" "$(printf '# app\n\n- Merge: me\n- Message color: blue\n  as I like it')"
  # Only once, and the link goes with the lead.
  passes "$clone/install.sh" --main; lacks "Message color"; lacks "heel-blue-light"
  rm "$FAKE/commands"
  passes "$clone/install.sh" --main; has "removed  Heel's themes"
  equals "$(LC_ALL=C; cd "$themes" && echo *)" "heel-amber.json heel-green.json heel-purple.json heel-teal-light.json heel-teal.json heel-theme.json"
  # In doubt they stay.
  echo '{"half' >"$HOME/.config/herdr/session.json"; passes "$clone/install.sh" --main; lacks "themes"
  rm -r "$HOME/.config/herdr"
  passes "$clone/install.sh" --main; has "removed  Heel's themes"
  equals "$(LC_ALL=C; cd "$themes" && echo *)" "heel-amber.json heel-green.json heel-purple.json heel-theme.json"
  passes "$clone/install.sh" --main; lacks "themes"
}
# herdr_has <folder> <settings>...: herdr keeps the command of a lead for each of these files there.
herdr_has() {
  mkdir -p "$1"
  jq -n '{version: 1, workspaces: [{tabs: [{panes: ($ARGS.positional | to_entries | map({(.key | tostring): {agent_resume:
    {agent: "claude", argv: ["claude", "--resume", "1", "--settings", .value]}}}) | add)}]}]}' --args "${@:2}" >"$1/session.json"
}

# fetched <clone>: the only program there is the one that belongs to it.
fetched() {
  local name; name=heel-panes-$(key_of "$1")
  equals "$(cd "$1/dashboard/bin" && echo *)" "$name $(cd "$1/dashboard/bin" && echo settings-*)"
  equals "$(readlink "$1"/dashboard/bin/settings-*)" "$name"
  "$1/dashboard/bin/$name" theme >/dev/null || fail "it doesn't run"
}

the_program_is_fetched_and_goes_with_the_clone() {
  local clone="$T/heel"
  copy "$clone"; publish "$clone"; herdrs_skill
  dry_run_of "$clone"; has "would download file://$T/panes/panes-"
  passes "$clone/install.sh"; has "installed $clone/dashboard/bin/heel-panes-"; fetched "$clone"
  passes "$clone/install.sh"; has "ok       $clone/dashboard/bin/heel-panes-"
  # A git pull that changes the program: the next pane gets the new one.
  echo "// changed" >>"$clone/agents/claude.rs"; publish "$clone"
  passes "$clone/dashboard/pane.sh" usage --once
  has "getting  the program"; has "tokens today"; fetched "$clone"
  # herdr's bar can't wait for it: it's there a moment later.
  echo "// again" >>"$clone/agents/claude.rs"; publish "$clone"
  exits 1 "$clone/bin/heel" bar; has "is being fetched"
  local new; new="$clone/dashboard/bin/heel-panes-$(key_of "$clone")"
  for _ in {1..50}; do [[ ! -x $new ]] || break; sleep 0.1; done
  passes "$clone/bin/heel" bar
  # One that changes something else needs nothing new.
  echo "# changed" >>"$clone/dashboard/show.sh"; rm -r "$T/panes"
  passes "$clone/dashboard/fetch.sh"; has "ok  "
}
herdrs_skill() { mkdir -p "$HOME/.claude/skills/herdr"; echo skill >"$HOME/.claude/skills/herdr/SKILL.md"; }
dry_run_of() { passes "$1/install.sh" --dry-run; [[ ! -e $1/dashboard/bin ]] || fail "it fetched something"; }

without_the_program_it_says_what_to_do() {
  local clone="$T/heel"
  copy "$clone"; herdrs_skill
  # Not published yet, or a change of one's own. The rest is installed all the same.
  export HEEL_PANES_URL="file://$T/panes" HEEL_FETCH_PAUSE=0
  passes "$clone/install.sh"
  in_words "isn't published yet" "CI builds it within minutes" "$clone/dashboard/build.sh"
  [[ -x $HOME/.local/bin/heel ]] || fail "the rest wasn't installed"
  exits 1 "$clone/dashboard/pane.sh" usage --once; has "isn't published yet"
  has_no_settings "$clone"
  publish "$clone" 0000
  passes "$clone/install.sh"; has "its checksum is wrong"
  equals "$(ls "$clone/dashboard/bin")" ""
  HEEL_PANES_URL="http://127.0.0.1:1" exits 1 "$clone/dashboard/fetch.sh"
  in_words "the download failed: curl: (7)" "Are you online?"
  HEEL_PANES_URL="http://127.0.0.1:1" has_no_settings "$clone"
  mkdir "$T/bin"; printf '#!/bin/sh\necho Plan9\n' >"$T/bin/uname"; chmod +x "$T/bin/uname"
  PATH="$T/bin:$PATH" exits 3 "$clone/dashboard/fetch.sh"
  in_words "no ready-made one for Plan9" "https://rustup.rs"
}
# The connection can break for a moment, and a broken file is as good as none.
a_download_that_breaks_is_tried_again() {
  local clone="$T/heel" broken
  copy "$clone"; publish "$clone"; export HEEL_FETCH_PAUSE=0
  for broken in "35 000 TLS connect error" "22 503 The requested URL returned error: 503" "0 200 <html>log in</html>" \
    $'-\n18 200 transfer closed with outstanding read data remaining' $'-\n0 200 half of it' \
    $'28 000 Connection timed out\n-\n56 200 Connection reset by peer'; do
    rm -rf "$clone/dashboard/bin"; curl_says "$broken"
    PATH="$T/bin:$PATH" passes "$clone/dashboard/fetch.sh"; has "installed "; lacks missing; fetched "$clone"
  done
}

what_went_wrong_with_a_download_is_said() {
  local clone="$T/heel"; copy "$clone"; publish "$clone"; export HEEL_FETCH_PAUSE=0
  # Three times the same, and never that somebody is offline who isn't.
  breaks "56 000 Recv failure: Connection reset by peer" 3 "the download failed: curl: (56) Recv failure: Connection reset by peer" "Run this again"; lacks online
  breaks "22 503 The requested URL returned error: 503" 3 "the server answered with the error 503" "Run this again"; lacks published
  breaks "22 403 The requested URL returned error: 403" 3 "the error 403"; lacks published
  breaks "6 000 Could not resolve host: github.com" 3 "Could not resolve host: github.com" "Are you online?"
  breaks "23 200 Failure writing output to destination" 3 "Failure writing output" "Is there room on the disk?"
  breaks "0 200 <html>log in</html>" 3 "isn't the list of checksums" "want you to log in first?"
  # That it isn't there is an answer: once is enough.
  breaks "22 404 The requested URL returned error: 404" 1 "isn't published yet"
}
# breaks <what curl does> <how often it's asked> <words>...
breaks() {
  local times=$2; curl_says "$1" "$1" "$1" "$1"; shift 2
  PATH="$T/bin:$PATH" exits 1 "$clone/dashboard/fetch.sh"; in_words "$@"
  equals "$(wc -l <"$T/asked" | tr -d ' ')" "$times"; equals "$(ls "$clone/dashboard/bin")" ""
}
# curl_says <what>...: the next calls of the curl in $T/bin: "<exit status> <http status> <words>", with status 0 the words are the
# file, or - for the real one, as all calls after these.
curl_says() {
  local real; real=$(PATH="${PATH//"$root/tests/fakes:"/}" command -v curl)
  mkdir -p "$T/bin"; printf '%s\n' "$@" >"$T/next"; : >"$T/asked"
  cat >"$T/bin/curl" <<END
#!/bin/bash
echo "\${!#}" >>"$T/asked"
next=\$(head -n 1 "$T/next"); sed 1d "$T/next" >"$T/rest"; mv "$T/rest" "$T/next"
[[ -n \$next && \$next != - ]] || exec "$real" "\$@"
read -r status code words <<<"\$next"
while [[ \$1 != -o ]]; do shift; done
if [[ \$status == 0 ]]; then echo "\$words" >"\$2"; else echo "curl: (\$status) \$words" >&2; fi
printf %s "\$code"; exit "\$status"
END
  chmod +x "$T/bin/curl"
}

a_file_with_a_wrong_checksum_is_never_kept_or_run() {
  local clone="$T/heel" file; copy "$clone"; publish "$clone" 0000; export HEEL_FETCH_PAUSE=0
  for file in "$T"/panes/*/heel-panes-*; do printf '#!/bin/sh\ntouch "%s"\n' "$T/ran" >"$file"; done
  exits 1 "$clone/dashboard/fetch.sh"; has "its checksum is wrong"
  [[ ! -e $T/ran ]] || fail "it ran"
  equals "$(ls -A "$clone/dashboard/bin")" ""
}

# has_no_settings <clone>: nothing is said that could be taken for a value, and nobody goes on without.
has_no_settings() {
  local settings="$1/skills/heel-settings/settings.sh" command
  for command in "get Merge" "get Permissions" show line "set Merge me"; do
    # shellcheck disable=SC2086  # its words
    equals "$("$settings" --project app $command 2>/dev/null || echo "failed")" failed
  done
  exits 1 "$settings" --project app get Merge; has "no setting can be read or changed"
}
# What only changes the panes leaves the settings with the program from before.
the_settings_outlive_a_change_of_the_panes() {
  local clone="$T/heel"; local settings="$clone/skills/heel-settings/settings.sh"
  copy "$clone"; publish "$clone"
  # Nobody ran install.sh yet: it gets the program itself.
  passes "$settings" --project app set Merge me; equals "$("$settings" --project app get Merge)" me; fetched "$clone"
  local one; for one in report/mod.rs settings/view/table.rs settings/tests/mod.rs; do echo "// changed" >>"$clone/dashboard/src/$one"; done; rm -r "$T/panes"
  equals "$("$settings" --project app get Merge)" me
  # Nor does a fetch take away the link that another one is just making. One that was stopped halfway goes.
  local key; key=$(basename "$clone"/dashboard/bin/settings-*)
  publish "$clone"; ln -s x "$clone/dashboard/bin/$key.$$"; ln -s x "$clone/dashboard/bin/$key.999999"
  passes "$clone/dashboard/fetch.sh"
  [[ -L $clone/dashboard/bin/$key.$$ && ! -L $clone/dashboard/bin/$key.999999 ]] || fail "$(ls "$clone/dashboard/bin")"
  rm "$clone/dashboard/bin/$key.$$"; rm -r "$T/panes"
  # But never one that may have other rules.
  echo "// changed" >>"$clone/dashboard/src/settings/logic/catalog.rs"
  has_no_settings "$clone"
  publish "$clone"
  equals "$("$settings" --project app get Merge 2>/dev/null)" me; fetched "$clone"
}
# As deep as it is: else a clone would keep the program from before, without a word.
a_change_in_any_folder_needs_a_new_program() {
  local clone="$T/heel" src="$T/heel/dashboard/src" was now
  copy "$clone"; was=$(keys_of "$clone"); equals "$(wc -w <<<"$was" | tr -d ' ')" 2
  mkdir -p "$src"/report/a/b/tests "$src"/settings/a/b/tests
  # Those of the tests change neither.
  echo "// new" | tee "$src/report/a/b/tests/c.rs" >"$src/settings/a/b/tests/c.rs"; equals "$(keys_of "$clone")" "$was"
  local folder; for folder in a a/b; do
    echo "// new" >"$src/report/$folder/c.rs"; now=$(keys_of "$clone")
    [[ ${now% *} != "${was% *}" && ${now#* } == "${was#* }" ]] || fail "report/$folder: from $was to $now"; was=$now
    echo "// new" >"$src/settings/$folder/c.rs"; now=$(keys_of "$clone")
    [[ ${now% *} != "${was% *}" && ${now#* } != "${was#* }" ]] || fail "settings/$folder: from $was to $now"; was=$now
  done
}
# keys_of <clone>: the checksum of its program, and the one for the settings.
keys_of() { bash -c 'source "$1/dashboard/binary.sh"; source "$1/dashboard/settings-program.sh"; echo "$program_key $settings_key"' _ "$1"; }
in_words() { local text; for text in "$@"; do has "$text"; done; }

# In double quotes, a description is YAML when it's a JSON string: no YAML parser needed.
every_skills_description_is_whole() {
  local file line
  for file in "$root"/skills/*/SKILL.md; do
    line=$(sed -n 's/^description: //p' "$file")
    jq -e 'type == "string"' <<<"$line" >/dev/null 2>&1 || fail "$file: its description breaks off, or isn't in double quotes"
  done
}

# /heel is the user's alone. The rest is the agents', and stays out of the / menu. Claude must be
# able to invoke those: the coordinator starts leads and changes settings on its own.
only_heel_is_in_the_menu() {
  local file name
  for file in "$root"/skills/heel*/SKILL.md; do
    name=$(basename "$(dirname "$file")")
    grep -qx "name: $name" "$file" || fail "$name has another name inside"
    if [[ $name == heel ]]; then
      grep -qx 'disable-model-invocation: true' "$file" || fail "Claude could start /heel"
      ! grep -q '^user-invocable:' "$file" || fail "/heel isn't in the menu"
    else
      grep -qx 'user-invocable: false' "$file" || fail "$name is in the menu"
      ! grep -q '^disable-model-invocation:' "$file" || fail "agents can't use $name"
    fi
  done
}

# It comes first in a list larger than a pipe holds.
gh_stack_is_found_in_a_long_list() {
  mkdir "$T/bin"
  cat >"$T/bin/gh" <<'GH'
#!/bin/sh
[ "$1" = extension ] || exit 0
exec awk 'BEGIN { print "gh stack\tgithub/gh-stack\tv1"; for (i = 0; i < 50000; i++) print "gh other\texample/gh-other\tv1" }'
GH
  chmod +x "$T/bin/gh"
  PATH="$T/bin:$PATH" dry_run
  lacks "gh stack isn't installed"
}

# copy <folder>: this checkout there, as a clone would be.
copy() { mkdir -p "$1"; (cd "$root" && git ls-files -z --cached --others --exclude-standard | xargs -0 tar cf - 2>/dev/null) | tar xf - -C "$1"; }
# herdr_coord_installed <clone>: HOME as the last install.sh of herdr-coord left it.
old_names=(cleanup coord coord-settings kickoff review watch)
herdr_coord_installed() {
  rm -rf "$HOME"; mkdir -p "$HOME/.local/bin" "$HOME/.claude/skills/herdr" "$HOME/.claude/herdr-coord/projects" "$HOME/.claude/herdr-coord/state"
  echo skill >"$HOME/.claude/skills/herdr/SKILL.md"
  ln -s "$1/bin/coordinator" "$HOME/.local/bin/coordinator"
  ln -s "$1/roles/coordinator.md" "$HOME/.claude/herdr-coord/coordinator.md"
  ln -s "$1/dashboard" "$HOME/.claude/herdr-coord/dashboard"
  local skill
  for skill in "${old_names[@]}"; do ln -s "$1/skills/$skill" "$HOME/.claude/skills/$skill"; done
  printf '# app\n\n- Merge: me\n' >"$HOME/.claude/herdr-coord/projects/app.md"
  echo '{"at": 1}' >"$HOME/.claude/herdr-coord/state/limits.json"
}
# settings_are_there <path of settings.sh>...: each reads the project's settings.
settings_are_there() { local s; for s in "$@"; do equals "$("$s" --project app get Merge)" me; done; }

an_install_of_herdr_coord_is_upgraded() {
  local clone name file skills="$HOME/.claude/skills"
  for name in herdr-coord co-herdr; do
    clone="$T/$name"; copy "$clone"; publish "$clone"; herdr_coord_installed "$clone"
    dry_run
    has "would move $HOME/.claude/herdr-coord to $HOME/.config/heel"
    passes "$clone/install.sh"
    # The new names.
    equals "$(readlink "$HOME/.local/bin/heel")" "$clone/bin/heel"
    local skill
    for skill in heel heel-settings heel-kickoff heel-watch heel-review heel-cleanup; do equals "$(readlink "$skills/$skill")" "$clone/skills/$skill"; done
    equals "$(cat "$HOME/.config/heel/state/limits.json")" '{"at": 1}'
    settings_are_there "$skills/heel-settings/settings.sh"
    # The old ones, as sessions that still run use them.
    [[ -L $HOME/.claude/herdr-coord && $HOME/.claude/herdr-coord -ef $HOME/.config/heel ]] || fail "the old folder leads nowhere"
    [[ -r $HOME/.claude/herdr-coord/coordinator.md && -x $HOME/.claude/herdr-coord/dashboard/status-line.sh ]] || fail "the role or the status line is gone"
    exits 2 "$HOME/.local/bin/coordinator" layout nonsense
    has "See: heel help layout"
    # Not the skills'.
    no_old_names
    lacks_kept
    # And once more changes nothing.
    local before; before=$(snapshot)
    passes "$clone/install.sh"
    lacks "linked "; lacks "moved "; lacks "both "
    equals "$(snapshot)" "$before"
  done
}
no_old_names() {
  local name dead
  for name in "${old_names[@]}"; do [[ ! -L $HOME/.claude/skills/$name ]] || fail "the old name $name is still there"; done
  dead=$(find "$HOME" -type l ! -exec test -e {} \; -print); [[ -z $dead ]] || fail "dead links: $dead"
}

# Of the same name, but not from here: a folder, a link to one, and a link of theirs that leads nowhere.
a_users_own_skills_of_the_old_names_stay() {
  local clone="$T/heel" skills="$HOME/.claude/skills" before
  copy "$clone"; publish "$clone"; herdr_coord_installed "$clone"
  rm "$skills/review" "$skills/watch" "$skills/cleanup"
  mkdir -p "$skills/review" "$T/mine/skills/watch"; echo mine >"$skills/review/SKILL.md"
  ln -s "$T/mine/skills/watch" "$skills/watch"; ln -s "$T/gone/skills/cleanup" "$skills/cleanup"
  mkdir "$skills/kickoff.before-heel"
  passes "$clone/install.sh"
  equals "$(cat "$skills/review/SKILL.md")" mine
  equals "$(readlink "$skills/watch") $(readlink "$skills/cleanup")" "$T/mine/skills/watch $T/gone/skills/cleanup"
  [[ ! -L $skills/kickoff && ! -L $skills/coord ]] || fail "ours are still there"
  has "$skills/kickoff.before-heel is yours"
}

lacks_kept() { local kept; kept=$(find "$HOME" -name '*.before-*'); [[ -z $kept ]] || fail "it took its own links for someone else's: $kept"; }

# A git pull brings the new scripts at once, through the links.
between_the_pull_and_the_install_the_old_folder_counts() {
  local clone="$T/herdr-coord" old="$HOME/.claude/herdr-coord"
  copy "$clone"; publish "$clone"; herdr_coord_installed "$clone"
  settings_are_there "$clone/skills/heel-settings/settings.sh"
  passes "$clone/skills/heel-settings/settings.sh" --project app set Review none
  has_line "$old/projects/app.md" "- Review: none"
  # shellcheck disable=SC2088  # it prints a ~, for the shell Claude Code runs it in
  equals "$("$old/dashboard/status-line.sh" --settings "$T" | jq -r .statusLine.command)" "~/.claude/herdr-coord/dashboard/status-line.sh"
  local limits='{"rate_limits": {"five_hour": {"used_percentage": 5, "resets_at": 9999999999}}}'
  "$old/dashboard/status-line.sh" <<<"$limits" || fail "the status line failed"
  grep -q 9999999999 "$old/state/limits.json" || fail "the limits went elsewhere"
  passes "$HOME/.local/bin/coordinator" usage --once
  has "5%"
  [[ ! -e $HOME/.claude/co-herdr && ! -e $HOME/.config/heel ]] || fail "it started a second folder"
}
has_line() { grep -qxF -- "$2" "$1" || fail "$1 lacks: $2"; }

two_folders_with_settings_become_one() {
  herdr_coord_installed "$root"
  mkdir -p "$HOME/.claude/co-herdr/projects"; echo "- Merge: you" >"$HOME/.claude/co-herdr/projects/app.md"
  passes "$root/install.sh"
  has "note     both had projects/app.md"
  has_line "$HOME/.config/heel/projects/app.md" "- Merge: you"
  has_line "$HOME/.claude/herdr-coord.before-heel/projects/app.md" "- Merge: me"
}

older_settings_files_are_tidied_up_once() {
  local data="$HOME/.claude/co-herdr"
  mkdir -p "$data/projects" "$HOME/.claude/skills/herdr"; echo skill >"$HOME/.claude/skills/herdr/SKILL.md"
  printf '# app\n\n- Review: skim\n- Merge: me\n- Setup: npm ci\n\n## Next up\n\n- Dark mode?\n' >"$data/projects/app.md"
  printf '# my web.site\n\n- PRs: stacked\n- a rule\n' >"$data/projects/my web.site.md"
  cp -R "$data/projects" "$T/old"
  dry_run
  has "would tidy up $data/projects/app.md"
  passes "$root/install.sh"
  data="$HOME/.config/heel"
  has "tidied up $data/projects/app.md"; has "tidied up $data/projects/my web.site.md"
  settings_are_there "$HOME/.claude/skills/heel-settings/settings.sh"
  has_line "$data/projects/notes/app.md" "- Dark mode?"
  has_line "$data/projects/notes/my web.site.md" "- a rule"
  has_line "$data/projects/my web.site.md" "- PRs: stacked"
  diff -r "$T/old" "$data/backup/projects" || fail "the copies aren't what it was"
  local before; before=$(snapshot)
  passes "$root/install.sh"
  lacks "tidied"
  equals "$(snapshot)" "$before"
}

leads_keep_the_worker_model_after_an_update() {
  local data="$HOME/.claude/co-herdr"
  mkdir -p "$data" "$HOME/.claude/skills/herdr"; echo skill >"$HOME/.claude/skills/herdr/SKILL.md"
  printf '# All projects\n\n- Worker model: opus\n' >"$data/settings.md"
  dry_run
  has "would set Lead model in $data/settings.md"
  passes "$root/install.sh"
  data="$HOME/.config/heel"
  has "$data/settings.md has a line for leads too: - Lead model: opus"
  has_line "$data/settings.md" "- Lead model: opus"; has_line "$data/settings.md" "- Worker model: opus"
  passes "$root/install.sh"
  lacks "Lead model"
}

a_renamed_clone_takes_its_links_along() {
  copy "$T/herdr-coord"; publish "$T/herdr-coord"; herdr_coord_installed "$T/herdr-coord"
  mv "$T/herdr-coord" "$T/heel"
  passes "$T/heel/install.sh"
  equals "$(readlink "$HOME/.claude/skills/heel-watch")" "$T/heel/skills/heel-watch"
  equals "$(readlink "$HOME/.claude/herdr-coord/dashboard")" "$T/heel/dashboard"
  no_old_names
  lacks_kept
}

check an_empty_home_is_reported_and_left_empty
check files_in_the_way_are_reported_and_left_alone
check links_already_there_are_ok
check remote_control_for_every_session_is_pointed_out
check herdrs_integration_is_pointed_out_when_missing
check without_herdr_it_says_where_to_get_it
check a_link_to_a_skill_that_is_gone_is_removed
check every_skills_description_is_whole
check an_install_of_herdr_coord_is_upgraded
check a_users_own_skills_of_the_old_names_stay
check between_the_pull_and_the_install_the_old_folder_counts
check two_folders_with_settings_become_one
check older_settings_files_are_tidied_up_once
check leads_keep_the_worker_model_after_an_update
check the_fixed_colors_are_taken_away
check a_renamed_clone_takes_its_links_along
check the_program_is_fetched_and_goes_with_the_clone
check without_the_program_it_says_what_to_do
check a_download_that_breaks_is_tried_again
check what_went_wrong_with_a_download_is_said
check a_file_with_a_wrong_checksum_is_never_kept_or_run
check the_settings_outlive_a_change_of_the_panes
check a_change_in_any_folder_needs_a_new_program
check only_heel_is_in_the_menu
check gh_stack_is_found_in_a_long_list
finish
