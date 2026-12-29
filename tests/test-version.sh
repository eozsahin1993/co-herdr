#!/usr/bin/env bash
# coh --version, coh update, and which version install.sh starts with. In a clone of a copy of this
# checkout, with a fake latest release.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# co_herdr: this checkout as main of an origin of its own, and a clone of that in $clone.
co_herdr() {
  source_repo="$T/source" clone="$T/co-herdr"
  mkdir -p "$source_repo" "$HOME/.claude/skills/herdr"
  echo skill >"$HOME/.claude/skills/herdr/SKILL.md"
  (cd "$root" && git ls-files -z --cached --others --exclude-standard | xargs -0 tar cf - 2>/dev/null) | tar xf - -C "$source_repo"
  git init -q "$source_repo"
  git -C "$source_repo" symbolic-ref HEAD refs/heads/main
  git -C "$source_repo" add -A
  git -C "$source_repo" commit -q -m "co-herdr"
  git clone -q "$source_repo" "$clone"
  publish "$clone"
}
# change: a commit more on the origin's main.
change() { echo "# changed" >>"$source_repo/roles/coordinator.md"; git -C "$source_repo" commit -q -am "change"; }
# release <tag>: the origin's main, released.
release() { git -C "$source_repo" tag "$1"; echo "$1" >"$FAKE/latest"; }
coh() { "$clone/bin/coh" "$@"; }
at() { equals "$(coh --version)" "$1"; }
branch() { git -C "$clone" symbolic-ref --quiet --short HEAD; }
head_of() { git -C "$clone" rev-parse --short HEAD; }

the_version_says_what_is_checked_out() {
  co_herdr
  at "co-herdr, no release yet ($(head_of) on main)"
  git -C "$clone" tag panes-0123456789ab
  git -C "$clone" tag v9.0.0-rc.1
  at "co-herdr, no release yet ($(head_of) on main)"
  git -C "$clone" tag v0.1.0
  at "co-herdr 0.1.0"
  git -C "$clone" commit -q --allow-empty -m one
  git -C "$clone" tag panes-1123456789ab
  at "co-herdr 0.1.0 and 1 commit since ($(head_of) on main)"
  git -C "$clone" commit -q --allow-empty -m two
  git -C "$clone" checkout -q --detach
  at "co-herdr 0.1.0 and 2 commits since ($(head_of))"
  git -C "$clone" checkout -q v0.1.0
  echo "# mine" >>"$clone/roles/coordinator.md"
  at "co-herdr 0.1.0, with changes of your own"
  exits 2 "$clone/bin/coh" --version more
  rm -rf "$clone/.git"
  passes "$clone/bin/coh" --version; has "version unknown"
}

a_first_install_takes_the_latest_release() {
  co_herdr; release v0.1.0; change
  git -C "$clone" pull -q
  passes "$clone/install.sh" --dry-run
  has "would check out v0.1.0"; equals "$(branch)" main
  passes "$clone/install.sh"
  has "version  v0.1.0"; has "linked   $HOME/.local/bin/coh"
  at "co-herdr 0.1.0"
}

# A clone can be in use from a home that this one knows nothing of, as when someone tries co-herdr in a
# throwaway home: a move would change the version under everything that runs from there.
new_home() { [[ -n $1 ]] || fail "no name for the new home"; export HOME=$1 XDG_CONFIG_HOME="$1/.config"; mkdir -p "$HOME/.claude/skills/herdr"; echo skill >"$HOME/.claude/skills/herdr/SKILL.md"; }
a_clone_in_use_from_another_home_is_not_moved() {
  co_herdr; release v0.1.0; change
  git -C "$clone" pull -q
  passes "$clone/install.sh" --main
  local was; was=$(git -C "$clone" rev-parse HEAD)
  new_home "$T/another home"
  passes "$clone/install.sh" --dry-run; lacks "would check out"
  passes "$clone/install.sh"
  has "was installed from before, so it stays on main"; lacks "version  "
  equals "$(branch) $(git -C "$clone" rev-parse HEAD)" "main $was"
  equals "$(readlink "$HOME/.local/bin/coh")" "$clone/bin/coh"
  # Also if that install has no panes' program, as without a network.
  git clone -q "$source_repo" "$T/second"; new_home "$T/home2"
  COH_PANES_URL="file://$T/none" passes "$T/second/install.sh" --main; has "your settings can't be read"
  equals "$(ls "$T/second/dashboard/bin")" ""
  new_home "$T/home3"; passes "$T/second/install.sh"
  equals "$(git -C "$T/second" symbolic-ref --short HEAD)" main
}

a_clone_that_cant_be_written_to_is_linked_all_the_same() {
  co_herdr; rm -rf "$clone/dashboard/bin"; chmod a-w "$clone/dashboard"
  passes "$clone/install.sh" --main; chmod u+w "$clone/dashboard"
  equals "$(readlink "$HOME/.local/bin/coh")" "$clone/bin/coh"
}

a_first_install_can_stay_on_main() {
  co_herdr; release v0.1.0; change
  git -C "$clone" pull -q
  passes "$clone/install.sh" --main
  equals "$(branch)" main; [[ -x $HOME/.local/bin/coh ]] || fail "nothing was installed"
  exits 2 "$clone/install.sh" --nonsense
}

# nothing_installed: as before the first install, from this clone or at all.
nothing_installed() {
  new_home "$(mktemp -d "$T/home.XXXXXX")"
  if [[ -e $clone/dashboard/bin ]]; then mv "$clone/dashboard/bin" "$(mktemp -d "$T/used.XXXXXX")/bin"; fi
}
without_a_release_the_install_stays_on_main() {
  co_herdr
  passes "$clone/install.sh"; has "there is no release yet"
  equals "$(branch)" main; [[ -x $HOME/.local/bin/coh ]] || fail "nothing was installed"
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
  co_herdr; passes "$clone/install.sh"
  release v0.1.0; change
  passes "$clone/install.sh"; equals "$(branch)" main
  passes "$HOME/.local/bin/coh" update
  equals "$(branch)" main; has "updated to co-herdr 0.1.0 and 1 commit since"
  passes "$HOME/.local/bin/coh" update; has "up to date"
}

updating_main_with_nothing_installed_stays_there() {
  co_herdr; release v0.1.0; change
  passes coh update --main
  equals "$(branch)" main; has "1 commit since"
  [[ -x $HOME/.local/bin/coh ]] || fail "nothing was installed"
}

updates_follow_the_releases() {
  co_herdr; release v0.1.0
  passes "$clone/install.sh"; at "co-herdr 0.1.0"
  passes coh update; has "up to date: co-herdr 0.1.0"
  # A tag whose checks failed has no release, and main isn't one either.
  change; git -C "$source_repo" tag v0.2.0; change
  passes coh update; at "co-herdr 0.1.0"
  # A new version, which brings a skill.
  mkdir "$source_repo/skills/coh-new"; echo new >"$source_repo/skills/coh-new/SKILL.md"
  git -C "$source_repo" add -A; change; release v0.3.0; change
  passes coh update
  has "updated to co-herdr 0.3.0, from: co-herdr 0.1.0"; has "releases/tag/v0.3.0"
  [[ -r $HOME/.claude/skills/coh-new/SKILL.md ]] || fail "its new skill isn't linked"
  touch "$FAKE/offline"
  exits 1 coh update; has "are you online"
}

an_update_puts_our_lines_in_herdrs_config_right_once() {
  local config="$HOME/.config/herdr/config.toml"
  co_herdr; release v0.1.0
  passes "$clone/install.sh"
  mkdir -p "$(dirname "$config")"
  # shellcheck disable=SC2016  # the $names are herdr's
  printf '%s\n' 'onboarding = false' '[ui.sidebar.agents]' 'rows = [' \
    '  [{ token = "$need", fg = "#f38ba8", rules = [{ contains = "review", fg = "#f9e2af" }] }],' '  ["$working"],' ']' >"$config"
  cp "$config" "$T/old"
  change; release v0.2.0
  passes coh update
  has "updated the lines in $config"; has "updated to co-herdr 0.2.0"
  cmp -s "$config.before-co-herdr" "$T/old" || fail "no backup"
  equals "$(diff "$T/old" "$config" | grep -c '^[<>]')" 2
  change; release v0.3.0
  passes coh update; lacks "$config"
  equals "$(find "$(dirname "$config")" -type f | wc -l | tr -d ' ')" 2
}

switching_between_main_and_the_releases() {
  co_herdr; release v0.1.0; change
  passes "$clone/install.sh" --main; passes coh update; equals "$(branch)" main
  passes coh update --release; at "co-herdr 0.1.0"
  passes coh update --main; equals "$(branch)" main; has "1 commit since"
  exits 2 coh update --nonsense
  rm "$FAKE/latest"
  exits 1 coh update --release; has "there is no release yet"; equals "$(branch)" main
}

work_of_your_own_is_left_alone() {
  co_herdr; release v0.1.0; passes "$clone/install.sh"; change; release v0.2.0
  echo "# mine" >>"$clone/roles/coordinator.md"
  exits 1 coh update; has "changes of your own"
  git -C "$clone" commit -q -am "mine"
  local mine; mine=$(head_of)
  exits 1 coh update; has "is on a commit that is no release"
  exits 1 coh update --release; has "on no branch"
  git -C "$clone" switch -q -c feat/mine
  exits 1 coh update; has "is on feat/mine"
  equals "$(head_of)" "$mine"
  passes coh update --release; at "co-herdr 0.2.0"
  equals "$(git -C "$clone" rev-parse --short feat/mine)" "$mine"
}

# Until CI has built it, the settings of the new version couldn't be read.
an_update_waits_for_the_new_versions_program() {
  local settings="$HOME/.claude/skills/coh-settings/settings.sh" was
  co_herdr; release v0.1.0; passes "$clone/install.sh"; passes "$settings" --project app set Merge me
  was=$(head_of)
  echo "// changed" >>"$source_repo/dashboard/src/setting.rs"; change; release v0.2.0
  exits 1 coh update
  has "isn't published yet"; has "nothing was changed"; equals "$(head_of)" "$was"
  exits 1 coh update --main
  has "nothing was changed"; equals "$(head_of) $(branch)" "$was "
  equals "$("$settings" --project app get Merge)" me
  publish "$source_repo"
  passes coh update; at "co-herdr 0.2.0"; equals "$("$settings" --project app get Merge)" me
  # The new one, a link for the settings, and nothing else left there.
  local bin="$clone/dashboard/bin" new; new=coh-panes-$(key_of "$clone")
  equals "$(readlink "$bin"/settings-*)" "$new"
  equals "$(cd "$bin" && echo *)" "$new $(cd "$bin" && echo settings-*)"
  # One of the panes alone doesn't wait.
  echo "// changed" >>"$source_repo/dashboard/src/report.rs"; change; release v0.3.0
  passes coh update; at "co-herdr 0.3.0"; equals "$("$settings" --project app get Merge)" me
}

check the_version_says_what_is_checked_out
check an_update_waits_for_the_new_versions_program
check a_first_install_takes_the_latest_release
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
