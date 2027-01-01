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
  has "would make $HOME/.config/heel, for your settings, and $HOME/.local/state/heel, for what scripts remember"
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

# As after /coordinator became /heel. What isn't ours stays: a file, a folder, and a link to elsewhere, also one that leads nowhere.
links_to_what_is_gone_are_removed() {
  local claude="$HOME/.claude" bin="$HOME/.local/bin" gone theirs
  herdrs_skill; mkdir -p "$claude/themes" "$bin" "$claude/skills/watch" "$T/mine/skills/review"; echo mine >"$claude/skills/watch/SKILL.md"
  gone=("$claude/skills/coordinator" "$claude/themes/heel-gone.json" "$bin/coordinator")
  theirs=("$claude/skills/theirs" "$claude/skills/review" "$bin/theirs")
  ln -s "$root/skills/coordinator" "${gone[0]}"; ln -s "$root/themes/heel-gone.json" "${gone[1]}"; ln -s "$root/bin/coordinator" "${gone[2]}"
  ln -s "$T/gone" "${theirs[0]}"; ln -s "$T/mine/skills/review" "${theirs[1]}"; ln -s "$T/gone/bin/theirs" "${theirs[2]}"
  mkdir "$claude/skills/coordinator.before-heel"
  dry_run
  for file in "${gone[@]}"; do has "would remove $file,"; done
  lacks "theirs"; lacks "skills/review"; lacks "skills/watch"
  passes "$root/install.sh"
  for file in "${gone[@]}"; do has "removed  $file,"; [[ ! -L $file ]] || fail "$file is still there"; done
  has "a session that has been open since before"
  for file in "${theirs[@]}"; do [[ -L $file ]] || fail "it removed $file, a link to elsewhere"; done
  equals "$(cat "$claude/skills/watch/SKILL.md")" mine
  has "$claude/skills/coordinator.before-heel is yours"
  equals "$(readlink "$claude/skills/heel")" "$root/skills/heel"
  passes "$root/install.sh"; lacks "open since before"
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
  local name; name=heel-$(key_of "$1")
  equals "$(in_bin "$1")" "$name $(cd "$1/dashboard/bin" && echo settings-*)"
  equals "$(readlink "$1"/dashboard/bin/settings-*)" "$name"
  "$1/dashboard/bin/$name" theme >/dev/null || fail "it doesn't run"
}

# in_bin <clone>: what is in the folder of its program, but for the note that nobody has installed from it yet.
in_bin() { (cd "$1/dashboard/bin" && find . -mindepth 1 ! -name unused | sed 's|^\./||' | LC_ALL=C sort | paste -sd ' ' -); }

the_program_is_fetched_and_goes_with_the_clone() {
  local clone="$T/heel" before
  copy "$clone"; publish "$clone"; herdrs_skill; before=$(snapshot)
  passes "$clone/dashboard/fetch.sh" --dry-run; has "would download file://$T/panes/panes-"
  [[ ! -e $clone/dashboard/bin ]] || fail "it fetched something"
  # A dry run needs it too. It's the only thing that it leaves, and only in the clone, which doesn't count as installed from then.
  passes "$clone/install.sh" --dry-run; has "installed $clone/dashboard/bin/heel-"; has "would link $HOME/.local/bin/heel -> $clone/bin/heel"
  equals "$(snapshot)" "$before"; fetched "$clone"; [[ -e $clone/dashboard/bin/unused ]] || fail "it counts as installed"
  rm -r "$clone/dashboard/bin"
  passes "$clone/install.sh"; has "installed $clone/dashboard/bin/heel-"; fetched "$clone"
  [[ ! -e $clone/dashboard/bin/unused ]] || fail "it doesn't count as installed"
  passes "$clone/install.sh"; has "ok       $clone/dashboard/bin/heel-"
  # It still does if someone clears what git ignores, and anything but an install gets the program again.
  rm -r "$clone/dashboard/bin"; passes "$clone/dashboard/show.sh" usage --once; fetched "$clone"
  [[ ! -e $clone/dashboard/bin/unused ]] || fail "it doesn't count as installed any more"
  # A git pull that changes the program: the next pane gets the new one.
  echo "// changed" >>"$clone/agents/claude-logs.rs"; publish "$clone"
  passes "$clone/dashboard/show.sh" usage --once
  has "getting  Heel's program"; has "tokens today"; fetched "$clone"
  # herdr's bar can't wait for it: it's there a moment later.
  echo "// again" >>"$clone/agents/claude-logs.rs"; publish "$clone"
  exits 1 "$clone/bin/heel" bar; has "is being fetched"
  local new; new="$clone/dashboard/bin/heel-$(key_of "$clone")"
  for _ in {1..50}; do [[ ! -x $new ]] || break; sleep 0.1; done
  passes "$clone/bin/heel" bar
  # One that changes something else needs nothing new.
  echo "# changed" >>"$clone/dashboard/open.sh"; rm -r "$T/panes"
  passes "$clone/dashboard/fetch.sh"; has "ok  "
}
herdrs_skill() { mkdir -p "$HOME/.claude/skills/herdr"; echo skill >"$HOME/.claude/skills/herdr/SKILL.md"; }

without_the_program_it_says_what_to_do() {
  local clone="$T/heel" before
  copy "$clone"; herdrs_skill; before=$(snapshot)
  # Not published yet, or a change of one's own. Nothing is installed then, and it doesn't count as installed.
  export HEEL_PANES_URL="file://$T/panes" HEEL_FETCH_PAUSE=0
  exits 1 "$clone/install.sh"
  in_words "Heel's program, which $clone/install.sh needs" "isn't published yet" "CI builds it within minutes" "$clone/dashboard/build.sh"
  in_words "then run this again: $clone/install.sh." "nothing was installed, and nothing outside of $clone was changed"
  equals "$(snapshot)" "$before"; [[ -e $clone/dashboard/bin/unused ]] || fail "it counts as installed"
  # The words are looked at before anything is fetched, and are part of what to run again.
  exits 2 "$clone/install.sh" --dryrun; equals "$out" "usage: ./install.sh [--dry-run] [--main]"
  exits 1 "$clone/install.sh" --main; has "then run this again: $clone/install.sh --main."
  exits 1 "$clone/dashboard/show.sh" usage --once; has "isn't published yet"
  passes "$clone/dashboard/sidebar.sh" --update; equals "$out" ""   # install.sh has said it already
  has_no_settings "$clone"
  publish "$clone" 0000
  exits 1 "$clone/install.sh"; has "its checksum is wrong"; equals "$(snapshot)" "$before"
  equals "$(in_bin "$clone")" failed
  HEEL_PANES_URL="http://127.0.0.1:1" exits 1 "$clone/dashboard/fetch.sh"
  in_words "the download failed: curl: (7)" "Are you online?"
  HEEL_PANES_URL="http://127.0.0.1:1" has_no_settings "$clone"
  mkdir "$T/bin"; printf '#!/bin/sh\necho Plan9\n' >"$T/bin/uname"; chmod +x "$T/bin/uname"
  PATH="$T/bin:$PATH" exits 3 "$clone/dashboard/fetch.sh"
  in_words "no ready-made one for Plan9" "https://rustup.rs"
  PATH="$T/bin:$PATH" exits 1 "$clone/install.sh"; in_words "no ready-made one for Plan9" "build.sh. Then run this again: $clone/install.sh"
}

# What the user typed is what they can run again, not a script that they have never heard of.
what_the_user_ran_is_named() {
  local clone="$T/heel" command; copy "$clone"; publish "$clone"; herdrs_skill; passes "$clone/install.sh" --main
  rm -r "$T/panes" "$clone/dashboard/bin"; export HEEL_FETCH_PAUSE=0
  for command in report usage "settings --once" sidebar "resume app" open help "init --no-repo" key app; do
    # shellcheck disable=SC2086  # its words
    exits 1 "$clone/bin/heel" $command
    has "missing  Heel's program, which heel $command needs: it isn't published yet"; has "then run this again: heel $command."
  done
  exits 1 "$clone/bin/heel" web "$T/my web"; has "then run this again: heel web $(printf %q "$T/my web")."
  HERDR_ENV=1 exits 1 "$clone/bin/heel" layout report; has "then run this again: heel layout report."
  # Without heel it's the script itself.
  exits 1 "$clone/skills/heel-watch/quiet.sh"; has "which $clone/skills/heel-watch/quiet.sh needs"
  exits 1 "$clone/skills/heel-settings/settings.sh" show; has "which $clone/skills/heel-settings/settings.sh needs"
  # The program and all that it starts know nothing of it.
  command="$clone/dashboard/bin/heel-$(key_of "$clone")"
  # shellcheck disable=SC2016  # it's for that script
  printf '#!/bin/sh\necho "ran: ${HEEL_RAN-nothing}"\n' >"$command"; chmod +x "$command"
  for command in "report" "help" "settings --once"; do
    # shellcheck disable=SC2086  # its words
    passes "$clone/bin/heel" $command; equals "$out" "ran: nothing"
  done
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
  ends=4 breaks "22 404 The requested URL returned error: 404" 1 "isn't published yet"
}
# breaks <what curl does> <how often it's asked> <words>...
breaks() {
  local times=$2; curl_says "$1" "$1" "$1" "$1"; shift 2
  PATH="$T/bin:$PATH" exits "${ends:-1}" "$clone/dashboard/fetch.sh"; in_words "$@"
  equals "$(wc -l <"$T/asked" | tr -d ' ')" "$times"; equals "$(in_bin "$clone")" failed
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
  for file in "$T"/panes/*/heel-*; do printf '#!/bin/sh\ntouch "%s"\n' "$T/ran" >"$file"; done
  exits 1 "$clone/dashboard/fetch.sh"; has "its checksum is wrong"
  [[ ! -e $T/ran ]] || fail "it ran"
  equals "$(in_bin "$clone")" failed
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
  local one; for one in report/mod.rs settings/view/pane.rs settings/tests/mod.rs ../../agents/claude-logs.rs; do
    echo "// changed" >>"$clone/dashboard/src/$one"
  done; rm -r "$T/panes"
  equals "$("$settings" --project app get Merge)" me
  # Nor does a fetch take away the link that another one is just making. One that was stopped halfway goes.
  local key; key=$(basename "$clone"/dashboard/bin/settings-*)
  publish "$clone"; ln -s x "$clone/dashboard/bin/$key.$$"; ln -s x "$clone/dashboard/bin/$key.999999"
  passes "$clone/dashboard/fetch.sh"
  [[ -L $clone/dashboard/bin/$key.$$ && ! -L $clone/dashboard/bin/$key.999999 ]] || fail "$(ls "$clone/dashboard/bin")"
  rm "$clone/dashboard/bin/$key.$$"; rm -r "$T/panes"
  # But never one that may have other rules, or know an agent's models otherwise.
  cp "$clone/agents/claude.rs" "$T/claude.rs"; echo "// changed" >>"$clone/agents/claude.rs"
  has_no_settings "$clone"
  cp "$T/claude.rs" "$clone/agents/claude.rs"; equals "$("$settings" --project app get Merge)" me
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
# settings_are_there <path of settings.sh>...: each reads the project's settings.
settings_are_there() { local s; for s in "$@"; do equals "$("$s" --project app get Merge)" me; done; }
has_line() { grep -qxF -- "$2" "$1" || fail "$1 lacks: $2"; }
lacks_kept() { local kept; kept=$(find "$HOME" -name '*.before-*'); [[ -z $kept ]] || fail "it took its own links for someone else's: $kept"; }
no_dead_links() { local dead; dead=$(find "$HOME" -type l ! -exec test -e {} \; -print); [[ -z $dead ]] || fail "dead links: $dead"; }
# nothing_left <install.sh>: once more, and it changes nothing.
nothing_left() {
  local before; before=$(snapshot)
  passes "$1"; lacks "linked "; lacks "tidied"; lacks "removed "
  equals "$(snapshot)" "$before"
}

# --- The folder with the settings ---

a_first_install_makes_the_folders() {
  local data="$HOME/.config/heel" state="$HOME/.local/state/heel"
  herdrs_skill
  passes "$root/install.sh"
  equals "$(readlink "$data/state")" "$state"; [[ -d $state && -r $data/coordinator.md && -x $data/dashboard/status-line.sh ]] || fail "$(ls -lR "$data")"
  # Not made here: a script of the user's that links a folder of theirs there would make the link inside it.
  [[ ! -e $data/projects ]] || fail "projects/ is there already"
  no_dead_links; lacks_kept; nothing_left "$root/install.sh"
  # What scripts remember can be deleted.
  rmdir "$state"; "$HOME/.claude/skills/heel-settings/settings.sh" --shared set Review none; [[ -d $state ]] || fail "the state's folder isn't made again"
}

# Not each program that asks for the folder has the same XDG_CONFIG_HOME.
xdg_config_home_counts_and_is_found_without_it() {
  herdrs_skill; export XDG_CONFIG_HOME="$HOME/xdg" XDG_STATE_HOME="$HOME/xdg-state"
  passes "$root/install.sh"
  equals "$(readlink "$HOME/xdg/heel/state")" "$HOME/xdg-state/heel"; equals "$(readlink "$HOME/.config/heel")" "$HOME/xdg/heel"
  passes "$HOME/.claude/skills/heel-settings/settings.sh" --shared set Review none
  unset XDG_CONFIG_HOME XDG_STATE_HOME
  equals "$("$HOME/.claude/skills/heel-settings/settings.sh" --shared get Review)" none
  nothing_left "$root/install.sh"
}

# And the other way round: a later program has one.
installed_without_xdg_config_home_it_is_found_with_one() {
  herdrs_skill; unset XDG_CONFIG_HOME
  passes "$root/install.sh"; passes "$HOME/.claude/skills/heel-settings/settings.sh" --shared set Review none
  export XDG_CONFIG_HOME="$HOME/xdg"
  equals "$("$root/bin/installed.sh")" "$HOME/.config/heel"
  equals "$("$HOME/.claude/skills/heel-settings/settings.sh" --shared get Review)" none
  nothing_left "$root/install.sh"; [[ ! -e $HOME/xdg/heel ]] || fail "there are two now"
}

# It would be another folder wherever a program runs.
an_empty_or_relative_xdg_folder_doesnt_count() {
  local place
  mkdir "$T/here"; cd "$T/here" || exit 1
  for place in "" conf ./conf; do
    # A new home each time: over an install, that one is found in any case.
    HOME=$(mktemp -d "$T/home.XXXXXX"); export XDG_CONFIG_HOME=$place XDG_STATE_HOME=$place; herdrs_skill
    equals "$("$root/bin/installed.sh")" "$HOME/.config/heel"
    passes "$root/install.sh"; equals "$(readlink "$HOME/.config/heel/state")" "$HOME/.local/state/heel"
  done
  equals "$(ls -A "$T/here")" ""
}

a_home_with_a_slash_at_its_end_works() {
  herdrs_skill; unset XDG_CONFIG_HOME
  equals "$(HOME="$HOME/" "$root/bin/installed.sh")" "$HOME/.config/heel"
  HOME="$HOME/" passes "$root/install.sh"
  equals "$(readlink "$HOME/.config/heel/state")" "$HOME/.local/state/heel"
  no_dead_links; lacks_kept; nothing_left "$root/install.sh"
}

# As the tests set it, so that none of them gets at the user's own.
nothing_is_installed_outside_of_heel_only_in() {
  local before script; herdrs_skill; mkdir "$T/only"; before=$(snapshot)
  for script in bin/installed.sh install.sh; do HEEL_ONLY_IN="$T/only" exits 1 "$root/$script"; has "$HOME/.config/heel is outside $T/only"; done
  HEEL_ONLY_IN="$HOME" XDG_STATE_HOME="$T/real" exits 1 "$root/install.sh"; has "$T/real/heel is outside $HOME"
  equals "$(snapshot)" "$before"; [[ ! -e $T/real ]] || fail "it made $T/real"
}

# The scripts are held to it by the tests of dashboard/src/installed.rs. Here it's the program with what is set around it.
nor_does_the_program_leave_it() {
  local real="$T/real" only="$T/only"
  mkdir -p "$real/.config/heel/state" "$only/.config/heel"
  HOME=$real XDG_CONFIG_HOME='' HEEL_ONLY_IN=$only exits 1 "$program" theme; has "$real/.config/heel is outside $only"
  HOME=$only XDG_CONFIG_HOME="$real/.config" HEEL_ONLY_IN=$only exits 1 "$program" theme; has "is outside $only"
  ln -s "$real/.config/heel/state" "$only/.config/heel/state"
  HOME=$only XDG_CONFIG_HOME='' HEEL_ONLY_IN=$only exits 1 "$program" status-line <<<'{"rate_limits":{"five_hour":{"used_percentage":5}}}'
  has "heel/state is outside $only"
  equals "$(ls "$real/.config/heel/state")" ""
  rm "$only/.config/heel/state"
  HOME=$only XDG_CONFIG_HOME='' HEEL_ONLY_IN=$only passes "$program" theme
  HOME='' exits 1 "$program" theme; has "HOME isn't set"
}

# As in a repo with all of ~/.config, where that link should have been left out.
a_state_from_another_machine_becomes_this_ones() {
  local data="$HOME/.config/heel"
  herdrs_skill; mkdir -p "$data/projects"; ln -s /home/of/another/.local/state/heel "$data/state"; ln -s "$T" "$data/projects/projects"
  passes "$root/install.sh"; equals "$(readlink "$data/state")" "$HOME/.local/state/heel"; [[ -d $data/state ]] || fail "it leads nowhere"
  has "note     your link $data/projects/projects is inside of projects/"
}

one_folder_for_both_is_no_link_into_itself() {
  herdrs_skill; export XDG_CONFIG_HOME="$HOME/xdg" XDG_STATE_HOME="$HOME/xdg"
  passes "$root/install.sh"; [[ -d $HOME/xdg/heel/state && ! -L $HOME/xdg/heel/state ]] || fail "$(ls -l "$HOME/xdg/heel")"
  nothing_left "$root/install.sh"
}

# The user's own links, as into a repo with their dotfiles.
their_links_stay_and_a_dead_one_is_said() {
  local data="$HOME/.config/heel" before
  herdrs_skill; mkdir -p "$HOME/.config" "$T/dotfiles/heel"; ln -s "$T/dotfiles/heel" "$data"
  passes "$root/install.sh"; equals "$(readlink "$data")" "$T/dotfiles/heel"; [[ -L $T/dotfiles/heel/coordinator.md ]] || fail "$(ls -l "$T/dotfiles/heel")"
  nothing_left "$root/install.sh"
  mv "$T/dotfiles" "$T/elsewhere"; before=$(snapshot)
  exits 1 "$root/install.sh"; has "missing  $data is a link to $T/dotfiles/heel, and that isn't there"
  # Nor does a setting make a folder there, in the place of the real one.
  exits 1 "$root/skills/heel-settings/settings.sh" --shared set Review none
  equals "$(snapshot)" "$before"; [[ ! -e $T/dotfiles ]] || fail "it made $T/dotfiles"
  mv "$T/elsewhere" "$T/dotfiles"; nothing_left "$root/install.sh"
}

# On a new machine, a script of the user's own that links their settings from a repo can run first, or Heel's install.
their_own_script_can_run_before_the_install_or_after_it() {
  local order kept data settings="$root/skills/heel-settings/settings.sh"
  mkdir -p "$T/dotfiles/projects"
  printf '# All projects\n\n- Review: thorough\n' >"$T/dotfiles/settings.md"; printf '# app\n\n- Merge: me\n' >"$T/dotfiles/projects/app.md"
  kept=$(cat "$T/dotfiles/settings.md" "$T/dotfiles/projects/app.md")
  theirs() { mkdir -p "$data" && ln -sfn "$T/dotfiles/settings.md" "$data/settings.md" && ln -sfn "$T/dotfiles/projects" "$data/projects"; }
  for order in before after; do
    HOME=$(mktemp -d "$T/home.XXXXXX"); export XDG_CONFIG_HOME="$HOME/.config"; data="$HOME/.config/heel"; herdrs_skill
    [[ $order == after ]] || theirs
    passes "$root/install.sh"; theirs; nothing_left "$root/install.sh"
    equals "$(readlink "$data/settings.md") $(readlink "$data/projects")" "$T/dotfiles/settings.md $T/dotfiles/projects"
    equals "$("$settings" --project app get Review) $("$settings" --project app get Merge)" "thorough me"
  done
  equals "$(cat "$T/dotfiles/settings.md" "$T/dotfiles/projects/app.md")" "$kept"; equals "$(ls -A "$T/dotfiles/projects")" app.md
}

# --- From before 0.4.0 ---

# had_before <folder in ~/.claude>: a home as an install from before 0.4.0 left it, from a clone in $clone, and this checkout is
# checked out there now. Its v0.4.0 is a stand-in, which says that it ran, and whose program has the name that it had then.
had_before() {
  local command=coh; [[ $1 != herdr-coord ]] || command=coordinator
  clone="$T/heel"
  copy "$T/origin"
  (cd "$T/origin" && git init -q && git symbolic-ref HEAD refs/heads/main \
    && mkdir "$T/new" && mv install.sh dashboard/binary.sh "$T/new/" && printf '#!/bin/bash\necho "0.4.0 was here: $*"\n' >install.sh && chmod +x install.sh \
    && echo "program=dashboard/bin/heel-panes-0123456789ab" >dashboard/binary.sh \
    && git add -A && git commit -qm "Heel 0.4.0" && git tag v0.4.0 \
    && mv "$T/new/install.sh" . && mv "$T/new/binary.sh" dashboard/ && git commit -qam "Heel 0.5.0" && git tag v0.5.0)
  git clone -q "$T/origin" "$clone"; git -C "$clone" -c advice.detachedHead=false checkout -q v0.5.0; git -C "$clone" tag -d v0.4.0 >/dev/null
  herdrs_skill; mkdir -p "$HOME/.claude/$1/projects" "$HOME/.local/bin"
  ln -s "$clone/roles/coordinator.md" "$HOME/.claude/$1/coordinator.md"; ln -s "$clone/bin/$command" "$HOME/.local/bin/$command"
  printf '# app\n\n- Merge: me\n' >"$HOME/.claude/$1/projects/app.md"
  publish "$clone"
}
at() { git -C "$clone" describe --tags --exact-match; }

an_install_from_before_0_4_0_goes_there_first() {
  local folder before
  for folder in co-herdr herdr-coord; do
    HOME=$(mktemp -d "$T/home.XXXXXX"); export XDG_CONFIG_HOME="$HOME/.config"
    [[ ! -e $T/heel ]] || mkdir "$T/$folder"; [[ ! -e $T/heel ]] || mv "$T/heel" "$T/origin" "$T/new" "$T/$folder/"
    had_before "$folder"; before=$(snapshot)
    passes "$clone/install.sh" --dry-run; has "would check out v0.4.0 first"; equals "$(at)" v0.5.0
    passes "$clone/install.sh"
    has "version  v0.4.0 for now"; has "then run: heel update"; lacks "--main"; has "0.4.0 was here: "
    equals "$(at)" v0.4.0; equals "$(snapshot)" "$before"
    # Its `heel uninstall` would take another version's program for a file of the user's.
    equals "$(in_bin "$clone" | tr ' ' '\n' | grep '^heel-')" ""
  done
}

# The command of before is gone with the version that its update has just got, so this can't wait for a program.
from_before_0_4_0_it_needs_no_program() {
  local before; had_before co-herdr; before=$(snapshot); rm -r "$T/panes"; export HEEL_FETCH_PAUSE=0
  exits 1 "$clone/install.sh" --dry-run; has "isn't published yet"; equals "$(at)" v0.5.0
  passes "$clone/install.sh"
  has "version  v0.4.0 for now"; has "then run: heel update"; lacks "--main"; has "0.4.0 was here: "; lacks "nothing was installed"
  equals "$(at)" v0.4.0; equals "$(snapshot)" "$before"; equals "$(in_bin "$clone")" ""
  git -C "$clone" checkout -q main; passes "$clone/install.sh" --main; has "then run: heel update --main"; equals "$(at)" v0.4.0
  # Nor on a machine that never gets a ready-made one.
  git -C "$clone" checkout -q --detach v0.5.0; mkdir "$T/bin"; printf '#!/bin/sh\necho Plan9\n' >"$T/bin/uname"; chmod +x "$T/bin/uname"
  PATH="$T/bin:$PATH" passes "$clone/install.sh"; has "0.4.0 was here: "; equals "$(at)" v0.4.0
  git -C "$clone" checkout -q --detach v0.5.0; echo "# mine" >>"$clone/get.sh"
  exits 1 "$clone/install.sh"; has "missing  0.4.0"; has "git -C $clone checkout v0.4.0 && $clone/install.sh && heel update"; has "nothing was installed"
  equals "$(at)" v0.5.0; equals "$(snapshot)" "$before"
  git -C "$clone" checkout -q get.sh; on_no_branch
  mkdir "$T/other"; git -C "$T/other" init -q; copy "$T/other/heel"
  exits 1 "$T/other/heel/install.sh"; has "missing  0.4.0"; has "Get Heel with git clone"; lacks "checkout v0.4.0"; equals "$(snapshot)" "$before"
}
# on_no_branch: a commit of the user's that would only be in the reflog once the clone is at 0.4.0.
on_no_branch() {
  local mine before; before=$(snapshot)
  git -C "$clone" checkout -q --detach v0.5.0; commit "$clone" mine; mine=$(git -C "$clone" rev-parse HEAD)
  exits 1 "$clone/install.sh"; has "missing  0.4.0"; has "has commits that are on no branch. Give them one first: git -C $clone branch <name>"
  equals "$(git -C "$clone" rev-parse HEAD)" "$mine"; equals "$(snapshot)" "$before"
  git -C "$clone" branch mine; passes "$clone/install.sh"; has "0.4.0 was here: "; equals "$(at)" v0.4.0; equals "$(git -C "$clone" rev-parse mine)" "$mine"
}

# Shortly before 0.4.0 main had the settings where they are now, and the old command.
so_does_one_with_the_settings_in_the_new_place() {
  local before
  had_before co-herdr; mkdir -p "$HOME/.config"; mv "$HOME/.claude/co-herdr" "$HOME/.config/heel"; before=$(snapshot)
  passes "$clone/install.sh"
  has "version  v0.4.0 for now"; has "0.4.0 was here: "; equals "$(at)" v0.4.0; equals "$(snapshot)" "$before"
  # With the new command 0.4.0 was here already, also while the old one is still there.
  ln -s "$clone/bin/heel" "$HOME/.local/bin/heel"; git -C "$clone" -c advice.detachedHead=false checkout -q v0.5.0
  passes "$clone/install.sh" --dry-run; lacks "v0.4.0"; equals "$(at)" v0.5.0
  # Another program of that name is no Heel.
  rm "$HOME/.local/bin/heel"; mkdir -p "$T/another/bin"; touch "$T/another/bin/coh"; ln -sf "$T/another/bin/coh" "$HOME/.local/bin/coh"
  passes "$clone/install.sh" --dry-run; lacks "v0.4.0"; equals "$(at)" v0.5.0
}

on_main_it_says_how_to_get_back_there() {
  had_before co-herdr; git -C "$clone" checkout -q main
  passes "$clone/install.sh" --main; has "heel update --main"; equals "$(at)" v0.4.0
}

# Such as one that was unpacked in another project: git there would be that project's.
a_copy_that_is_no_clone_says_so() {
  had_before co-herdr; local before
  mkdir "$T/other"; git -C "$T/other" init -q; copy "$T/other/heel"; before=$(snapshot)
  exits 1 "$T/other/heel/install.sh"; has "missing  0.4.0"; has "Get Heel with git clone"; equals "$(snapshot)" "$before"
}

where_that_cant_be_it_says_what_to_do() {
  had_before co-herdr; local before; before=$(snapshot)
  echo "# mine" >>"$clone/get.sh"
  exits 1 "$clone/install.sh"; has "missing  0.4.0"; has "git -C $clone checkout v0.4.0 && $clone/install.sh && heel update"
  equals "$(at)" v0.5.0; equals "$(snapshot)" "$before"
  git -C "$clone" checkout -q get.sh; mv "$T/origin" "$T/offline"
  exits 1 "$clone/install.sh"; has "missing  0.4.0"; equals "$(at)" v0.5.0; equals "$(snapshot)" "$before"
  mv "$T/offline" "$T/origin"; on_no_branch
}

# --- Settings files of an older Heel ---

older_settings_files_are_tidied_up_once() {
  local data="$HOME/.config/heel"
  mkdir -p "$data/projects" "$HOME/.claude/skills/herdr"; echo skill >"$HOME/.claude/skills/herdr/SKILL.md"
  printf '# app\n\n- Review: skim\n- Merge: me\n- Setup: npm ci\n\n## Next up\n\n- Dark mode?\n' >"$data/projects/app.md"
  printf '# my web.site\n\n- PRs: stacked\n- a rule\n' >"$data/projects/my web.site.md"
  cp -R "$data/projects" "$T/old"
  dry_run
  has "would tidy up $data/projects/app.md"
  passes "$root/install.sh"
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
  local data="$HOME/.config/heel"
  mkdir -p "$data" "$HOME/.claude/skills/herdr"; echo skill >"$HOME/.claude/skills/herdr/SKILL.md"
  printf '# All projects\n\n- Worker model: opus\n' >"$data/settings.md"
  dry_run
  has "would set Lead model in $data/settings.md"
  passes "$root/install.sh"
  has "$data/settings.md has a line for leads too: - Lead model: opus"
  has_line "$data/settings.md" "- Lead model: opus"; has_line "$data/settings.md" "- Worker model: opus"
  passes "$root/install.sh"
  lacks "Lead model"
}

a_renamed_clone_takes_its_links_along() {
  rm "$HOME/.claude/skills/heel-settings"  # lib.sh's, which leads into this checkout
  copy "$T/heel"; publish "$T/heel"; herdrs_skill; mkdir "$T/heel/skills/old"; echo old >"$T/heel/skills/old/SKILL.md"
  passes "$T/heel/install.sh"; [[ -e $HOME/.claude/skills/old/SKILL.md ]] || fail "not linked"
  mv "$T/heel" "$T/herdr-heel"; mv "$T/herdr-heel/skills/old" "$T/gone"  # and a new version, without that one
  passes "$T/herdr-heel/install.sh"
  equals "$(readlink "$HOME/.claude/skills/heel-watch")" "$T/herdr-heel/skills/heel-watch"
  equals "$(readlink "$HOME/.config/heel/dashboard")" "$T/herdr-heel/dashboard"
  no_dead_links; lacks_kept; nothing_left "$T/herdr-heel/install.sh"
}

check an_empty_home_is_reported_and_left_empty
check files_in_the_way_are_reported_and_left_alone
check links_already_there_are_ok
check remote_control_for_every_session_is_pointed_out
check herdrs_integration_is_pointed_out_when_missing
check without_herdr_it_says_where_to_get_it
check links_to_what_is_gone_are_removed
check every_skills_description_is_whole
check a_first_install_makes_the_folders
check xdg_config_home_counts_and_is_found_without_it
check installed_without_xdg_config_home_it_is_found_with_one
check an_empty_or_relative_xdg_folder_doesnt_count
check a_home_with_a_slash_at_its_end_works
check nothing_is_installed_outside_of_heel_only_in
check nor_does_the_program_leave_it
check a_state_from_another_machine_becomes_this_ones
check one_folder_for_both_is_no_link_into_itself
check their_links_stay_and_a_dead_one_is_said
check their_own_script_can_run_before_the_install_or_after_it
check an_install_from_before_0_4_0_goes_there_first
check from_before_0_4_0_it_needs_no_program
check so_does_one_with_the_settings_in_the_new_place
check on_main_it_says_how_to_get_back_there
check a_copy_that_is_no_clone_says_so
check where_that_cant_be_it_says_what_to_do
check older_settings_files_are_tidied_up_once
check leads_keep_the_worker_model_after_an_update
check the_fixed_colors_are_taken_away
check a_renamed_clone_takes_its_links_along
check the_program_is_fetched_and_goes_with_the_clone
check without_the_program_it_says_what_to_do
check what_the_user_ran_is_named
check a_download_that_breaks_is_tried_again
check what_went_wrong_with_a_download_is_said
check a_file_with_a_wrong_checksum_is_never_kept_or_run
check the_settings_outlive_a_change_of_the_panes
check a_change_in_any_folder_needs_a_new_program
check only_heel_is_in_the_menu
check gh_stack_is_found_in_a_long_list
finish
