#!/usr/bin/env bash
# heel --version, heel update, and which version install.sh starts with. In a clone of a copy of this
# checkout, with a fake latest release.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# heel_repo [<folder>]: this checkout as main of an origin of its own, and a clone of that in $clone.
heel_repo() {
  source_repo="$T/source" clone="$T/${1:-heel}"
  mkdir -p "$source_repo" "$HOME/.claude/skills/herdr" "$(dirname "$clone")"
  echo skill >"$HOME/.claude/skills/herdr/SKILL.md"
  (cd "$root" && git ls-files -z --cached --others --exclude-standard | xargs -0 tar cf - 2>/dev/null) | tar xf - -C "$source_repo"
  git init -q "$source_repo"
  git -C "$source_repo" symbolic-ref HEAD refs/heads/main
  git -C "$source_repo" add -A
  git -C "$source_repo" commit -q -m "heel"
  git clone -q "$source_repo" "$clone"
  publish "$clone"
}
# change: a commit more on the origin's main.
change() { echo "# changed" >>"$source_repo/roles/coordinator.md"; git -C "$source_repo" commit -q -am "change"; }
# release <tag>: the origin's main, released.
release() { git -C "$source_repo" tag "$1"; echo "$1" >"$FAKE/latest"; }
heel() { "$clone/bin/heel" "$@"; }
at() { equals "$(heel --version)" "$1"; }
branch() { git -C "$clone" symbolic-ref --quiet --short HEAD; }
head_of() { git -C "$clone" rev-parse --short HEAD; }

the_version_says_what_is_checked_out() {
  heel_repo
  at "Heel, no release yet ($(head_of) on main)"
  git -C "$clone" tag panes-0123456789ab
  git -C "$clone" tag v9.0.0-rc.1
  at "Heel, no release yet ($(head_of) on main)"
  git -C "$clone" tag v0.1.0
  at "Heel 0.1.0"
  git -C "$clone" commit -q --allow-empty -m one
  git -C "$clone" tag panes-1123456789ab
  at "Heel 0.1.0 and 1 commit since ($(head_of) on main)"
  git -C "$clone" commit -q --allow-empty -m two
  git -C "$clone" checkout -q --detach
  at "Heel 0.1.0 and 2 commits since ($(head_of))"
  git -C "$clone" checkout -q v0.1.0
  echo "# mine" >>"$clone/roles/coordinator.md"
  at "Heel 0.1.0, with changes of your own"
  exits 2 "$clone/bin/heel" --version more
  rm -rf "$clone/.git"
  passes "$clone/bin/heel" --version; has "version unknown"
}

a_first_install_takes_the_latest_release() {
  heel_repo; release v0.1.0; change
  git -C "$clone" pull -q
  passes "$clone/install.sh" --dry-run
  has "would check out v0.1.0"; equals "$(branch)" main
  passes "$clone/install.sh"
  has "version  v0.1.0"; has "linked   $HOME/.local/bin/heel"
  at "Heel 0.1.0"
}

# CI publishes main's program some minutes after a change of it. The release that a fresh clone goes to has had its own for long.
a_first_install_doesnt_wait_for_mains_program() {
  heel_repo; release v0.1.0; merged one; export HEEL_FETCH_PAUSE=0
  git -C "$clone" pull -q
  exits 1 "$clone/install.sh" --main; has "isn't published yet"; equals "$(branch)" main
  # Only where nothing of the user's is in the clone, and only if waiting is all that would help.
  stays() { exits 1 "$clone/install.sh"; equals "$(branch)" "$1"; lacks "version  "; [[ ! -e $HOME/.local/bin/heel ]] || fail "it installed something"; }
  git -C "$clone" commit -q --allow-empty -m mine; stays main; git -C "$clone" reset -q --hard origin/main
  echo "# mine" >>"$clone/get.sh"; stays main; equals "$(tail -n 1 "$clone/get.sh")" "# mine"; git -C "$clone" checkout -q get.sh
  git -C "$clone" checkout -q -b mine; stays mine; git -C "$clone" checkout -q main
  mv "$FAKE/latest" "$T/latest"; stays main; mv "$T/latest" "$FAKE/latest"; touch "$FAKE/offline"; stays main; rm "$FAKE/offline"
  HEEL_PANES_URL="http://127.0.0.1:1" stays main
  passes "$clone/install.sh"; has "version  v0.1.0, the latest release (to go to main instead: heel update --main)"
  at "Heel 0.1.0"; equals "$(readlink "$HOME/.local/bin/heel")" "$clone/bin/heel"
  # One that is in use from another home stays.
  git -C "$clone" checkout -q main; new_home "$T/another home"
  exits 1 "$clone/install.sh"; equals "$(branch)" main
  # A machine that never gets a ready-made one has nothing to wait for on main.
  git clone -q "$source_repo" "$T/second"; new_home "$T/home2"; mkdir "$T/plan9"
  printf '#!/bin/sh\necho Plan9\n' >"$T/plan9/uname"; chmod +x "$T/plan9/uname"
  PATH="$T/plan9:$PATH" exits 1 "$T/second/install.sh"; has "version  v0.1.0, the latest release"; has "https://rustup.rs"
  equals "$(git -C "$T/second" describe --tags --exact-match)" v0.1.0
}

# A clone can be in use from a home that this one knows nothing of, as when someone tries Heel in a
# throwaway home: a move would change the version under everything that runs from there.
new_home() { [[ -n $1 ]] || fail "no name for the new home"; export HOME=$1 XDG_CONFIG_HOME="$1/.config"; mkdir -p "$HOME/.claude/skills/herdr"; echo skill >"$HOME/.claude/skills/herdr/SKILL.md"; }
a_clone_in_use_from_another_home_is_not_moved() {
  heel_repo; release v0.1.0; change
  git -C "$clone" pull -q
  passes "$clone/install.sh" --main
  local was; was=$(git -C "$clone" rev-parse HEAD)
  new_home "$T/another home"
  passes "$clone/install.sh" --dry-run; lacks "would check out"
  passes "$clone/install.sh"
  has "was installed from before, so it stays on main"; lacks "version  "
  equals "$(branch) $(git -C "$clone" rev-parse HEAD)" "main $was"
  equals "$(readlink "$HOME/.local/bin/heel")" "$clone/bin/heel"
  # Also once somebody has cleared what git ignores there, and something else than an install got the program again.
  rm -r "$clone/dashboard/bin"; passes "$clone/dashboard/fetch.sh"; new_home "$T/home1"
  passes "$clone/install.sh"; has "was installed from before, so it stays on main"; equals "$(branch)" main
  # And if one from the home that uses it couldn't get the program then.
  new_home "$T/another home"; rm -r "$clone/dashboard/bin"; HEEL_PANES_URL="file://$T/none" HEEL_FETCH_PAUSE=0 exits 1 "$clone/install.sh"
  new_home "$T/home4"; passes "$clone/install.sh"; has "was installed from before, so it stays on main"; equals "$(branch)" main
  # Not from an install that couldn't get the program, as without a network: that has installed nothing.
  git clone -q "$source_repo" "$T/second"; new_home "$T/home2"
  HEEL_PANES_URL="file://$T/none" exits 1 "$T/second/install.sh" --main; has "nothing was installed"
  [[ ! -e $HOME/.local/bin/heel && ! -e $HOME/.config ]] || fail "it installed something"
  new_home "$T/home3"; passes "$T/second/install.sh"; has "version  v0.1.0"
  equals "$(git -C "$T/second" describe --tags --exact-match)" v0.1.0
}

a_clone_that_cant_be_written_to_is_linked_all_the_same() {
  heel_repo; passes "$clone/dashboard/fetch.sh"; chmod a-w "$clone/dashboard" "$clone/dashboard/bin"
  passes "$clone/install.sh" --main; chmod u+w "$clone/dashboard" "$clone/dashboard/bin"
  equals "$(readlink "$HOME/.local/bin/heel")" "$clone/bin/heel"
  # But the program has to be there.
  rm -r "$clone/dashboard/bin"; new_home "$T/home2"; chmod a-w "$clone/dashboard"
  exits 1 "$clone/install.sh" --main; chmod u+w "$clone/dashboard"; has "nothing can be written to $clone/dashboard/bin"; has "nothing was installed"
}

a_first_install_can_stay_on_main() {
  heel_repo; release v0.1.0; change
  git -C "$clone" pull -q
  passes "$clone/install.sh" --main
  equals "$(branch)" main; [[ -x $HOME/.local/bin/heel ]] || fail "nothing was installed"
  exits 2 "$clone/install.sh" --nonsense
}

# nothing_installed: as before the first install, from this clone or at all.
nothing_installed() {
  new_home "$(mktemp -d "$T/home.XXXXXX")"
  if [[ -e $clone/dashboard/bin ]]; then mv "$clone/dashboard/bin" "$(mktemp -d "$T/used.XXXXXX")/bin"; fi
}
without_a_release_the_install_stays_on_main() {
  heel_repo
  passes "$clone/install.sh"; has "there is no release yet"
  equals "$(branch)" main; [[ -x $HOME/.local/bin/heel ]] || fail "nothing was installed"
  nothing_installed
  release v0.1.0; touch "$FAKE/offline"
  passes "$clone/install.sh"; has "couldn't ask GitHub"
  equals "$(branch)" main
  nothing_installed; rm "$FAKE/offline"
  git -C "$clone" commit -q --allow-empty -m "mine"
  passes "$clone/install.sh"; has "work of your own"
  equals "$(branch)" main
}

an_install_on_main_stays_there() {
  heel_repo; passes "$clone/install.sh"
  release v0.1.0; change
  passes "$clone/install.sh"; equals "$(branch)" main
  passes "$HOME/.local/bin/heel" update
  equals "$(branch)" main; has "updated to Heel 0.1.0 and 1 commit since"
  passes "$HOME/.local/bin/heel" update; has "up to date"
}

updating_main_with_nothing_installed_stays_there() {
  heel_repo; release v0.1.0; change
  passes heel update --main
  equals "$(branch)" main; has "1 commit since"
  [[ -x $HOME/.local/bin/heel ]] || fail "nothing was installed"
}

updates_follow_the_releases() {
  heel_repo; release v0.1.0
  passes "$clone/install.sh"; at "Heel 0.1.0"
  passes heel update; has "up to date: Heel 0.1.0"
  # A tag whose checks failed has no release, and main isn't one either.
  change; git -C "$source_repo" tag v0.2.0; change
  passes heel update; at "Heel 0.1.0"
  # A new version, which brings a skill.
  mkdir "$source_repo/skills/heel-new"; echo new >"$source_repo/skills/heel-new/SKILL.md"
  git -C "$source_repo" add -A; change; release v0.3.0; change
  passes heel update
  has "updated to Heel 0.3.0, from: Heel 0.1.0"; has "releases/tag/v0.3.0"
  [[ -r $HOME/.claude/skills/heel-new/SKILL.md ]] || fail "its new skill isn't linked"
  touch "$FAKE/offline"
  exits 1 heel update; has "are you online"
}

an_update_puts_our_lines_in_herdrs_config_right_once() {
  local config="$HOME/.config/herdr/config.toml"
  heel_repo; release v0.1.0
  passes "$clone/install.sh"
  mkdir -p "$(dirname "$config")"
  # shellcheck disable=SC2016  # the $names are herdr's
  printf '%s\n' 'onboarding = false' '[ui.sidebar.agents]' 'rows = [' \
    '  [{ token = "$need", fg = "#f38ba8", rules = [{ contains = "review", fg = "#f9e2af" }] }],' '  ["$working"],' ']' >"$config"
  cp "$config" "$T/old"
  change; release v0.2.0
  passes heel update
  has "updated the lines in $config"; has "updated to Heel 0.2.0"
  cmp -s "$config.before-heel" "$T/old" || fail "no backup"
  equals "$(diff "$T/old" "$config" | grep -c '^[<>]')" 3
  change; release v0.3.0
  passes heel update; lacks "$config"
  equals "$(find "$(dirname "$config")" -type f | wc -l | tr -d ' ')" 2
}

switching_between_main_and_the_releases() {
  heel_repo; release v0.1.0; change
  passes "$clone/install.sh" --main; passes heel update; equals "$(branch)" main
  passes heel update --release; at "Heel 0.1.0"
  passes heel update --main; equals "$(branch)" main; has "1 commit since"
  exits 2 heel update --nonsense
  rm "$FAKE/latest"
  exits 1 heel update --release; has "there is no release yet"; equals "$(branch)" main
}

work_of_your_own_is_left_alone() {
  heel_repo; release v0.1.0; passes "$clone/install.sh"; change; release v0.2.0
  echo "# mine" >>"$clone/roles/coordinator.md"
  exits 1 heel update; has "changes of your own"
  git -C "$clone" commit -q -am "mine"
  local mine; mine=$(head_of)
  exits 1 heel update; has "is on a commit that is no release"
  exits 1 heel update --release; has "on no branch"
  git -C "$clone" switch -q -c feat/mine
  exits 1 heel update; has "is on feat/mine"
  equals "$(head_of)" "$mine"
  passes heel update --release; at "Heel 0.2.0"
  equals "$(git -C "$clone" rev-parse --short feat/mine)" "$mine"
}

# Until CI has built it, the settings of the new version couldn't be read.
an_update_waits_for_the_new_versions_program() {
  local settings="$HOME/.claude/skills/heel-settings/settings.sh" was
  heel_repo; release v0.1.0; passes "$clone/install.sh"; passes "$settings" --project app set Merge me
  was=$(head_of)
  echo "// changed" >>"$source_repo/dashboard/src/settings/logic/catalog.rs"; change; release v0.2.0
  exits 1 heel update
  has "isn't published yet"; has "nothing was changed"; equals "$(head_of)" "$was"
  # Following main, it stays where it is, and that is no failure.
  passes heel update --main
  has "still at Heel 0.1.0. There is a newer one, but its program isn't there yet: run heel update again in a few minutes"; lacks missing; equals "$(head_of) $(branch)" "$was main"
  git -C "$clone" checkout -q v0.1.0
  equals "$("$settings" --project app get Merge)" me
  publish "$source_repo"
  passes heel update; at "Heel 0.2.0"; equals "$("$settings" --project app get Merge)" me
  # The new one, a link for the settings, and nothing else left there.
  local bin="$clone/dashboard/bin" new; new=heel-$(key_of "$clone")
  equals "$(readlink "$bin"/settings-*)" "$new"
  equals "$(cd "$bin" && echo *)" "$new $(cd "$bin" && echo settings-*)"
  # One of the panes alone waits too, as scripts need the program.
  echo "// changed" >>"$source_repo/dashboard/src/report/mod.rs"; change; release v0.3.0
  exits 1 heel update; has "nothing was changed"; at "Heel 0.2.0"
  publish "$source_repo"; passes heel update; at "Heel 0.3.0"
}

# builds [<commit> <status> <conclusion>]: the one build of the program at GitHub, or none.
builds() {
  jq -nc '[$ARGS.positional | select(length > 0) | {head_sha: .[0], status: .[1], conclusion: .[2]}] | {workflow_runs: .}' --args "$@" >"$FAKE/builds"
}
# merged <what>: a merge that changes the program, which GitHub begins to build.
merged() { echo "// $1" >>"$source_repo/dashboard/src/report/mod.rs"; change; newest=$(git -C "$source_repo" rev-parse --short HEAD)
  builds "$(git -C "$source_repo" rev-parse HEAD)" in_progress ""; }

# Two merges, and only the program of the first is built.
an_update_of_main_takes_the_newest_commit_with_a_program() {
  local newest first
  heel_repo; passes "$clone/install.sh" --main
  merged first; publish "$source_repo"; first=$newest; merged second
  passes heel update; lacks missing; equals "$(head_of) $(branch)" "$first main"
  equals "$(grep -c "^updated to .*$first on main.* A newer one is still being built: run heel update again in a few minutes to get it\$" <<<"$out")" 1
  passes heel update; has "still at Heel"; has "run heel update again in a few minutes"; lacks missing; equals "$(head_of)" "$first"
  publish "$source_repo"
  passes heel update; has "updated to"; lacks "a few minutes"; equals "$(head_of)" "$newest"
  passes heel update; has "up to date"
  # GitHub can't be reached: that says so, and doesn't count as not built yet.
  merged third
  HEEL_FETCH_PAUSE=0 HEEL_PANES_URL="http://127.0.0.1:1" exits 1 heel update; has "the download failed"; has "nothing was changed"
}

# Waiting helps only while GitHub builds it.
an_update_says_if_a_newer_program_wont_come() {
  local newest commit
  heel_repo; passes "$clone/install.sh" --main; merged first; commit=$(git -C "$source_repo" rev-parse HEAD)
  passes heel update; has "still at"; has "A newer one is still being built"
  builds "$commit" completed failure
  passes heel update; has "still at"; has "GitHub couldn't build its program"; lacks "minutes"
  # Also for a merge after that which has nothing to build, and is fine by itself.
  echo "# new" >>"$source_repo/README.md"; git -C "$source_repo" commit -qam docs
  passes heel update; has "GitHub couldn't build its program"
  builds
  passes heel update; has "it has no program, and GitHub isn't building one"; lacks "minutes"
  echo "a page to log in at" >"$FAKE/builds"
  passes heel update; has "run heel update again in a few minutes"
  # And where nothing older will do.
  git -C "$clone" checkout -q -b feat/mine; git -C "$clone" commit -q --allow-empty -m mine
  builds "$commit" completed failure; exits 1 heel update --main; has "nothing was changed"; has "GitHub couldn't build it"; lacks "minutes."
  builds "$commit" queued ""; exits 1 heel update --main; has "Try again in some minutes"
}

# A build can end between the look for its program and the question whether GitHub still builds it.
an_update_takes_a_program_that_comes_during_it() {
  local newest folder commit
  # comes_during: the build of what was merged last ends as GitHub is asked for it.
  comes_during() {
    publish "$source_repo"; folder="$T/panes/panes-$(key_of "$source_repo")"
    mv "$folder" "$folder.later"; echo "$folder" >"$FAKE/built"; builds
  }
  heel_repo; passes "$clone/install.sh" --main
  merged first; comes_during
  passes heel update; has "updated to"; lacks "newer one"; lacks missing; equals "$(head_of)" "$newest"
  # Also if the one before it couldn't be built.
  merged second; commit=$(git -C "$source_repo" rev-parse HEAD); merged third; comes_during; builds "$commit" completed failure
  passes heel update; has "updated to"; lacks "newer one"; equals "$(head_of)" "$newest"
  # It's there, but broken: that is no word on whether it's built.
  merged fourth; comes_during; echo broken >"$folder.later/SHA256SUMS"
  passes heel update; has "still at"; has "run heel update again in a few minutes"; rm -r "$folder"
  # And where nothing older will do.
  git -C "$clone" checkout -q -b feat/mine; git -C "$clone" commit -q --allow-empty -m mine
  merged fifth; comes_during
  passes heel update --main; has "updated to"; lacks "newer one"; lacks missing; equals "$(head_of) $(branch)" "$newest main"
}

# However many came after it that aren't built.
an_update_finds_a_program_from_long_ago() {
  local newest first n
  heel_repo; passes "$clone/install.sh" --main
  merged first; publish "$source_repo"; first=$newest
  for n in {1..12}; do merged "later $n"; done
  passes heel update; has "updated to"; equals "$(head_of)" "$first"
}

# Whoever works on Heel gets a commit with git, and has exactly that, whether its program is built or not.
an_update_never_goes_back() {
  local newest pulled mine
  heel_repo; release v0.1.0; passes "$clone/install.sh" --main
  merged pulled; pulled=$newest; git -C "$clone" pull -q
  # It has no program yet, so there is nothing to install. An update says that too, and where it stands.
  exits 1 "$clone/install.sh" --main; has "isn't published yet"; equals "$(head_of) $(branch)" "$pulled main"
  exits 1 heel update; has "up to date"; has "isn't published yet"; equals "$(head_of) $(branch)" "$pulled main"
  merged newer
  exits 1 heel update; has "still at"; equals "$(head_of) $(branch)" "$pulled main"
  # From a release, main is still where it was left. None of its commits is built, so there is nothing to go to.
  git -C "$clone" checkout -q v0.1.0
  exits 1 heel update --main; has "nothing was changed"; equals "$(branch)" ""
  equals "$(git -C "$clone" rev-parse --short main)" "$pulled"
  # From a branch of one's own, main never gets what is on that.
  git -C "$clone" checkout -q main; git -C "$clone" checkout -q -b feat/mine; git -C "$clone" commit -q --allow-empty -m mine; mine=$(head_of)
  exits 1 heel update --main; has "nothing was changed"; equals "$(head_of) $(branch)" "$mine feat/mine"
  equals "$(git -C "$clone" rev-parse --short main)" "$pulled"
  # Not even if all that is new in main is in that branch already: main waits for the program.
  git -C "$clone" fetch -q; git -C "$clone" merge -q --no-edit origin/main; mine=$(head_of)
  exits 1 heel update --main; has "nothing was changed"; equals "$(head_of) $(branch)" "$mine feat/mine"
  equals "$(git -C "$clone" rev-parse --short main)" "$pulled"
  # A commit by its name.
  git -C "$clone" checkout -q --detach "$pulled"
  exits 1 heel update; has "nothing was changed"; equals "$(head_of)" "$pulled"
}

# As after a `git pull` of what CI hasn't built yet, once the program from before is gone too.
an_update_leads_out_of_a_version_without_a_program() {
  local newest
  heel_repo; release v0.1.0; passes "$clone/install.sh" --main
  merged pulled; git -C "$clone" pull -q; rm -r "$clone/dashboard/bin"
  exits 1 heel update; has "missing  Heel's program, which heel update needs: it isn't published yet"; equals "$(head_of) $(branch)" "$newest main"
  exits 1 heel --version; has "which heel --version needs"
  # main's newest one knows how, and says where it stands. It goes by its own name, so it's nobody's program.
  mkdir -p "$T/panes/panes-newest"; key_of "$root" >"$T/panes/panes-newest/key"
  passes heel --version; has "($newest on main)"; lacks missing
  [[ ! -e $clone/dashboard/bin/heel-$(key_of "$clone") && -x $clone/dashboard/bin/heel-$(key_of "$root") ]] || fail "it isn't under its own name"
  publish "$source_repo"; merged fixed; publish "$source_repo"
  passes heel update; has "updated to"; equals "$(head_of) $(branch)" "$newest main"
  equals "$(find "$clone/dashboard/bin" -name 'heel-*')" "$clone/dashboard/bin/heel-$(key_of "$clone")"
  # A broken one is no way out.
  merged again; git -C "$clone" pull -q; rm -r "$clone/dashboard/bin"; echo "../../etc" >"$T/panes/panes-newest/key"
  exits 1 heel update; has "isn't published yet"
}

# main here can be from long ago. It's never gone to like that, as that version's program may be nowhere any more.
an_update_to_main_goes_there_at_once_or_not_at_all() {
  local was first
  heel_repo; passes "$clone/install.sh" --main; first=$(head_of); change; release v0.1.0; change; passes heel update --release; was=$(head_of)
  # A file of the user's in the way, which git doesn't know, and which it ignores.
  echo new >"$source_repo/NOTES.md"; git -C "$source_repo" add -A; change; echo mine >"$clone/NOTES.md"
  exits 1 heel update --main; has "NOTES.md"; has "couldn't switch $clone to main: see above"; equals "$(head_of) $(branch)" "$was "; equals "$(cat "$clone/NOTES.md")" mine
  echo NOTES.md >>"$clone/.git/info/exclude"
  exits 1 heel update --main; equals "$(head_of) $(branch)" "$was "; equals "$(cat "$clone/NOTES.md")" mine
  git -C "$clone" checkout -q --detach "$first"; git -C "$clone" branch -q -f main "$first"; git -C "$clone" checkout -q main
  exits 1 heel update; equals "$(head_of) $(branch)" "$first main"; equals "$(cat "$clone/NOTES.md")" mine
  mv "$clone/NOTES.md" "$T/mine"; passes heel update; has "updated to"; equals "$(cat "$clone/NOTES.md")" new
  # A main with commits of the user's own.
  passes heel update --release; git -C "$clone" checkout -q main; git -C "$clone" commit -q --allow-empty -m mine; first=$(head_of); git -C "$clone" checkout -q v0.1.0
  exits 1 heel update --main; has "main in $clone has commits that GitHub's main hasn't, so nothing was changed"
  equals "$(head_of) $(branch) $(git -C "$clone" rev-parse --short main)" "$was  $first"
}

an_update_to_a_release_loses_nothing_of_the_users() {
  local was mine
  heel_repo; release v0.1.0; passes "$clone/install.sh"; was=$(head_of)
  echo new >"$source_repo/NOTES.md"; git -C "$source_repo" add -A; change; release v0.2.0
  echo mine >"$clone/NOTES.md"; echo NOTES.md >>"$clone/.git/info/exclude"
  exits 1 heel update; has "NOTES.md"; has "couldn't switch $clone to v0.2.0: see above"; equals "$(head_of)" "$was"; equals "$(cat "$clone/NOTES.md")" mine
  rm "$clone/NOTES.md"
  # A commit that only a tag keeps, and GitHub has that tag for another one.
  git -C "$clone" commit -q --allow-empty -m mine; mine=$(head_of); git -C "$clone" tag -f v0.2.0 >/dev/null
  exits 1 heel update; has "has commits that are on no branch, so nothing was changed"; equals "$(head_of) $(git -C "$clone" rev-parse --short v0.2.0)" "$mine $mine"
  git -C "$clone" tag mine; passes heel update; at "Heel 0.2.0"; equals "$(git -C "$clone" rev-parse --short mine)" "$mine"
  # The release itself can be on no branch, as one of an older line. That isn't the user's.
  git -C "$source_repo" checkout -q -b older; change; release v0.2.1; git -C "$source_repo" checkout -q main; git -C "$source_repo" branch -q -D older
  passes heel update; at "Heel 0.2.1"; passes heel update; has "up to date: Heel 0.2.1"
}

an_update_never_moves_where_the_program_cant_be_put() {
  local was; heel_repo; release v0.1.0; passes "$clone/install.sh"; was=$(head_of); change; release v0.2.0
  chmod a-w "$clone/dashboard/bin"
  if [[ -w $clone/dashboard/bin ]]; then chmod u+w "$clone/dashboard/bin"; return 0; fi  # root can always
  exits 1 heel update; chmod u+w "$clone/dashboard/bin"
  has "nothing can be written to $clone/dashboard/bin"; has "nothing was changed"; equals "$(head_of)" "$was"
}

# As a `=`, which a command can take for a variable.
an_update_works_in_any_folder() {
  heel_repo "a=b/my 'heel' \$1"; release v0.1.0; passes "$clone/install.sh"
  echo "// changed" >>"$source_repo/dashboard/src/report/mod.rs"; change; release v0.2.0; publish "$source_repo"
  passes heel update; has "updated to Heel 0.2.0"; at "Heel 0.2.0"; [[ -x $clone/dashboard/bin/heel-$(key_of "$clone") ]] || fail "its program isn't there"
}

# What is there now is that version, and the next update brings it to its end.
a_version_that_cant_link_itself_in_says_so() {
  heel_repo; release v0.1.0; passes "$clone/install.sh"; change; release v0.2.0
  mv "$HOME/.local/bin/heel" "$T/old"; chmod a-w "$HOME/.local/bin"
  if [[ -w $HOME/.local/bin ]]; then chmod u+w "$HOME/.local/bin"; return 0; fi
  exits 1 heel update; chmod u+w "$HOME/.local/bin"
  has "updated to Heel 0.2.0"; has "linking it in didn't work: see above. Once that's sorted out, run heel update again"; at "Heel 0.2.0"
  passes heel update; has "up to date"; equals "$(readlink "$HOME/.local/bin/heel")" "$clone/bin/heel"
}

# Whichever moment it is: nothing has moved, nothing is left, and the same command goes on.
a_stopped_update_has_changed_nothing() {
  local was pid n signal; heel_repo; release v0.1.0; passes "$clone/install.sh"; was=$(head_of)
  echo "// changed" >>"$source_repo/dashboard/src/report/mod.rs"; change; release v0.2.0; publish "$source_repo"
  mkdir "$T/bin"
  # shellcheck disable=SC2016  # they are the stand-in's
  printf '#!/bin/sh\nn=0; : >"%s/unpacks"; while [ ! -e "%s/goes-on" ] && [ $n -lt 300 ]; do n=$((n + 1)); sleep 0.1; done\nexec "%s" "$@"\n' "$T" "$T" "$(type -P tar)" >"$T/bin/tar"; chmod +x "$T/bin/tar"
  for signal in INT TERM; do
    PATH="$T/bin:$PATH" in_its_own_group "$clone/bin/heel" update </dev/null >"$T/log" 2>&1 & pid=$!
    for ((n = 0; n < 300; n++)); do [[ ! -e $T/unpacks ]] || break; sleep 0.1; done
    [[ -e $T/unpacks ]] || fail "it never unpacked: $(cat "$T/log")"
    # As Ctrl-C, to all of them, and only to heel, as from another window.
    if [[ $signal == INT ]]; then kill -INT -- "-$pid"; else kill -TERM "$pid"; fi
    : >"$T/goes-on"; wait "$pid"; equals "$?" 130; equals "$(head_of)" "$was"; rm "$T/unpacks" "$T/goes-on"
    equals "$(cd "$clone/dashboard/bin" && echo *)" "heel-$(key_of "$clone") $(cd "$clone/dashboard/bin" && echo settings-*)"
  done
  passes heel update; at "Heel 0.2.0"
}
# Once it moves the clone, that goes on to its end: a clone halfway would look like one with changes of the user's.
stopped_while_it_moves_the_clone_that_is_whole() {
  local pid n signal signals follows words new version=0; heel_repo; release v0.0.0
  # Once git moves it, the first file waits for the word to go on, and says something, as git does by itself when that takes a while.
  mkdir "$T/bin"; printf '#!/bin/sh\ncase " $* " in *" checkout "*|*" merge "*) : >"%s/slow" ;; esac\nexec "%s" "$@"\n' "$T" "$(type -P git)" >"$T/bin/git"; chmod +x "$T/bin/git"
  # shellcheck disable=SC2016  # they are the stand-in's
  printf '#!/bin/sh\nif mv "%s/slow" "%s/moves" 2>/dev/null; then\n  n=0; while [ ! -e "%s/goes-on" ] && [ $n -lt 300 ]; do n=$((n + 1)); sleep 0.1; done\n  echo "half of it" >&2 || exit 1\nfi\nexec cat\n' "$T" "$T" "$T" >"$T/writes"; chmod +x "$T/writes"
  for follows in main release; do
    if [[ $follows == main ]]; then words="--main" signals="INT HUP KILL"; else words="" signals="TERM KILL"; fi
    passes "$clone/install.sh" --main; passes heel update "--$follows"
    git -C "$clone" config filter.slow.smudge "'$T/writes'"; git -C "$clone" config filter.slow.clean cat; echo '* filter=slow' >"$clone/.git/info/attributes"
    for signal in $signals; do
      new="$follows-$signal"; echo "# $new" >>"$source_repo/bin/heel"; echo "$new" >>"$source_repo/README.md"; echo new >"$source_repo/bin/new-$new"
      git -C "$source_repo" add -A; change; release "v0.$((++version)).0"
      # shellcheck disable=SC2086  # one word or none
      PATH="$T/bin:$PATH" in_its_own_group "$clone/bin/heel" update $words </dev/null >"$T/log" 2>&1 & pid=$!
      for ((n = 0; n < 300; n++)); do [[ ! -e $T/moves ]] || break; sleep 0.1; done
      [[ -e $T/moves ]] || fail "$new: it never moved: $(cat "$T/log")"
      # As Ctrl-C, to all of them, and only to heel, as from another window. A kill doesn't wait for git, which goes on by itself then.
      if [[ $signal == INT ]]; then kill -INT -- "-$pid"; else kill "-$signal" "$pid"; fi
      if [[ $signal == KILL ]]; then wait "$pid" 2>/dev/null && fail "$new: it went on"; : >"$T/goes-on"
      else : >"$T/goes-on"; wait "$pid" 2>/dev/null && fail "$new: it went on"; fi
      if [[ $signal == KILL ]]; then for ((n = 0; n < 300; n++)); do [[ $(head_of) != "$(new_head)" ]] || break; sleep 0.1; done; fi
      equals "$new $(head_of)" "$new $(new_head)"; equals "$(git -C "$clone" status --porcelain)" ""; equals "$(cat "$T/log")" ""
      rm "$T/moves" "$T/goes-on"; passes heel update; has "up to date: Heel 0.$version.0"
    done
  done
}
new_head() { git -C "$source_repo" rev-parse --short main; }
in_its_own_group() { exec perl -e '$SIG{HUP} = $SIG{INT} = "DEFAULT"; setpgrp; exec @ARGV' "$@"; }

a_tag_called_main_is_in_nobodys_way() {
  heel_repo; release v0.1.0; passes "$clone/install.sh" --main; git -C "$clone" tag main
  change; passes heel update; has "updated to Heel 0.1.0 and 1 commit since"
  change; passes heel update --main; has "updated to Heel 0.1.0 and 2 commits since"
  equals "$(git -C "$clone" symbolic-ref HEAD)" refs/heads/main
}
# At a release that only has its tag here, where GitHub answers curl and not git, as without one's ssh key.
what_git_cant_ask_is_no_commit_of_the_users() {
  heel_repo; release v0.1.0; passes "$clone/install.sh"; git -C "$source_repo" checkout -q -b older; change; release v0.2.0
  git -C "$source_repo" checkout -q main; git -C "$source_repo" branch -q -D older; passes heel update; at "Heel 0.2.0"
  git -C "$clone" remote set-url origin "$T/gone"
  exits 1 heel update; has "does not appear to be a git repository"; has "couldn't switch $clone to v0.2.0: see above"; lacks "on no branch"
}
a_git_that_fails_without_a_word_is_named() {
  heel_repo; release v0.1.0; passes "$clone/install.sh" --main; change
  mkdir "$T/bin"; printf '#!/bin/sh\ncase " $* " in *" merge "*) exit 7 ;; esac\nexec "%s" "$@"\n' "$(type -P git)" >"$T/bin/git"; chmod +x "$T/bin/git"
  PATH="$T/bin:$PATH" exits 1 heel update; has "it ended with status 7, without a word"; has "couldn't update main in $clone: see above"
}
main_at_a_version_without_a_program_is_no_work_of_the_users() {
  heel_repo; passes "$clone/install.sh" --main; release v0.1.0; passes heel update --release; local was; was=$(head_of)
  # A merge brought that one to GitHub's main.
  git -C "$source_repo" checkout -q -b topic; echo "// topic" >>"$source_repo/dashboard/src/report/mod.rs"; change; git -C "$source_repo" checkout -q main
  echo x >"$source_repo/other"; git -C "$source_repo" add -A; change; git -C "$source_repo" merge -q --no-ff -m merge topic
  git -C "$clone" fetch -q origin; git -C "$clone" branch -q -f main "$(git -C "$source_repo" rev-parse topic)"
  exits 1 heel update --main; has "main in $clone is at a version whose program isn't there yet, so nothing was changed. Run heel update --main again in a few minutes"; lacks "GitHub's main hasn't"; equals "$(head_of)" "$was"
  publish "$source_repo"; passes heel update --main; equals "$(head_of)" "$(git -C "$source_repo" rev-parse --short main)"
}

# What they have can't be changed any more: how 0.4.0 updates is in tests/update-of-0.4.0.sh, as it was released.
an_update_by_0_4_0_gets_here() {
  heel_repo; release v0.4.0; passes "$clone/install.sh"; rm "$FAKE/calls"
  # It only waits for the part that reads the settings.
  echo "// changed" >>"$source_repo/dashboard/src/settings/logic/catalog.rs"; change; release v0.5.0
  by_0_4_0() { bash -c 'die() { echo "heel: $*" >&2; exit 1; }; wrong() { die "$2"; }; set -euo pipefail; source "$1"; update "${@:2}"' _ "$root/tests/update-of-0.4.0.sh" "$clone" "$@"; }
  exits 1 by_0_4_0; has "isn't published yet"; has "nothing was changed"; at "Heel 0.4.0"
  publish "$source_repo"; passes by_0_4_0; has "updated to Heel 0.5.0, from: Heel 0.4.0"; at "Heel 0.5.0"
  equals "$(cd "$clone/dashboard/bin" && echo heel-*)" "heel-$(key_of "$clone")"
  # And those who followed main.
  echo "// again" >>"$source_repo/dashboard/src/report/mod.rs"; change; publish "$source_repo"
  passes by_0_4_0 --main; has "updated to Heel 0.5.0 and 1 commit since"; equals "$(branch)" main
  change; passes heel update; has "updated to"; passes heel update --release; at "Heel 0.5.0"
}

the_newest_program_from_before_helps_out() {
  heel_repo; release v0.1.0; passes "$clone/install.sh"
  local bin="$clone/dashboard/bin" own one; own="$bin/heel-$(key_of "$clone")"
  for one in 000000000000 ffffffffffff; do printf '#!/bin/sh\n[ $# -eq 1 ] || echo "%s did it"\n' "$one" >"$bin/heel-$one"; chmod +x "$bin/heel-$one"; done
  touch -t 202001010000 "$bin/heel-000000000000"; passes heel update; lacks "did it"
  passes "$clone/dashboard/fetch.sh"; for one in 000000000000 ffffffffffff; do [[ ! -e $bin/heel-$one ]] || fail "$one is still there"; done
  for one in 000000000000 ffffffffffff; do printf '#!/bin/sh\n[ $# -eq 1 ] || echo "%s did it"\n' "$one" >"$bin/heel-$one"; chmod +x "$bin/heel-$one"; done
  touch -t 202001010000 "$bin/heel-000000000000"; mv "$own" "$T/own"; passes heel update; has "ffffffffffff did it"
  CLICOLOR=1 CLICOLOR_FORCE=1 QUOTING_STYLE=shell-always passes heel update; has "ffffffffffff did it"  # some have those set
  touch -t 201901010000 "$bin/heel-ffffffffffff"; passes heel update; has "000000000000 did it"
  # One that doesn't start, as in a home that has moved to another kind of computer.
  rm "$bin"/heel-*; printf 'no program' >"$own"; chmod +x "$own"
  exits 1 heel update; has "Heel's program doesn't run on this computer. To get it anew: rm $own, then run this again: heel update"; lacks "ok  "
  rm "$own"; passes heel update; has "up to date"
}

# The Mac's tar ends once it has every file. On a busy machine git is still writing the padding behind them then, and into a pipe
# that nobody reads any more it fails.
an_update_doesnt_fail_by_the_end_of_an_archive() {
  heel_repo; release v0.1.0; passes "$clone/install.sh"; change; release v0.2.0
  mkdir -p "$T/bin"
  # shellcheck disable=SC2016  # they are the stand-in's
  printf '#!/usr/bin/env bash\n"%s" "$@" || exit\n[[ " $* " != *" archive "* || " $* " == *" -o "* || ! -p /dev/stdout ]] || exit 141\n' "$(command -v git)" >"$T/bin/git"
  chmod +x "$T/bin/git"
  PATH="$T/bin:$PATH" passes heel update; at "Heel 0.2.0"
}

if [[ $# -gt 0 ]]; then for name in "$@"; do check "$name"; done; finish; fi
check an_update_to_main_goes_there_at_once_or_not_at_all
check an_update_to_a_release_loses_nothing_of_the_users
check an_update_never_moves_where_the_program_cant_be_put
check an_update_works_in_any_folder
check a_version_that_cant_link_itself_in_says_so
check a_stopped_update_has_changed_nothing
check stopped_while_it_moves_the_clone_that_is_whole
check a_tag_called_main_is_in_nobodys_way
check what_git_cant_ask_is_no_commit_of_the_users
check a_git_that_fails_without_a_word_is_named
check main_at_a_version_without_a_program_is_no_work_of_the_users
check an_update_by_0_4_0_gets_here
check the_newest_program_from_before_helps_out
check the_version_says_what_is_checked_out
check an_update_waits_for_the_new_versions_program
check an_update_of_main_takes_the_newest_commit_with_a_program
check an_update_says_if_a_newer_program_wont_come
check an_update_takes_a_program_that_comes_during_it
check an_update_finds_a_program_from_long_ago
check an_update_never_goes_back
check an_update_leads_out_of_a_version_without_a_program
check an_update_doesnt_fail_by_the_end_of_an_archive
check a_first_install_takes_the_latest_release
check a_first_install_doesnt_wait_for_mains_program
check a_clone_in_use_from_another_home_is_not_moved
check a_clone_that_cant_be_written_to_is_linked_all_the_same
check a_first_install_can_stay_on_main
check without_a_release_the_install_stays_on_main
check an_install_on_main_stays_there
check updating_main_with_nothing_installed_stays_there
check updates_follow_the_releases
check an_update_puts_our_lines_in_herdrs_config_right_once
check switching_between_main_and_the_releases
check work_of_your_own_is_left_alone
finish
