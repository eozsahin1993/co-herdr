#!/usr/bin/env bash
# coh uninstall: takes away what the installer put there, and nothing of the user's.
# shellcheck source=tests/throwaway.sh
source "$(dirname "$0")/throwaway.sh"
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck disable=SC2086  # words
only_tools $system_tools git jq curl

# installed [<folder>]: this checkout as a clone there, linked in, with the plugin, the key and herdr's look.
installed() {
  clone=${1:-$HOME/.local/share/co-herdr}
  export HERDR_CONFIG_PATH="$HOME/.config/herdr/config.toml"
  mkdir -p "$HOME/.config/herdr" "$T/source"; printf 'onboarding = false\n' >"$HERDR_CONFIG_PATH"
  rm "$HOME/.claude/skills/coh-settings"  # lib.sh's, which leads into this checkout
  (cd "$root" && git ls-files -z --cached --others --exclude-standard | xargs -0 tar cf - 2>/dev/null) | tar xf - -C "$T/source"
  (cd "$T/source" && git init -q && git symbolic-ref HEAD refs/heads/main && git add -A && git commit -qm co-herdr && git tag v0.1.0)
  git clone -q "$T/source" "$clone"
  mkdir -p "$clone/dashboard/bin"; cp "$program" "$clone/dashboard/bin/"
  "$clone/install.sh" --main >/dev/null 2>&1
  coh="$HOME/.local/bin/coh"
  [[ -L $coh && -L $HOME/.claude/skills/coh ]] || fail "it isn't installed"
  echo heel >"$FAKE/plugins"
  mkdir -p "$HOME/.config/heel/projects"; echo "- Review: thorough" >"$HOME/.config/heel/projects/app.md"
}
links_into() { find "$HOME" -type l -lname "$1/*"; }

all_of_it_goes_and_the_settings_stay() {
  installed
  "$coh" key --write >/dev/null; "$coh" sidebar --write >/dev/null
  mkdir -p "$HOME/.claude/skills/mine"; echo mine >"$HOME/.claude/skills/mine/SKILL.md"; ln -s "$T/source/skills/coh" "$HOME/.claude/skills/other"
  # An older place of the settings, and a link of the user's own in the place of another.
  ln -s "$HOME/.config/heel" "$HOME/.claude/co-herdr"; ln -s "$T/source" "$HOME/.claude/herdr-coord"
  passes "$coh" uninstall --yes
  has "the plugin in herdr"; has "the key in herdr's config"; has "co-herdr's look"; has "your settings, rules and lists: ~/.config/heel"
  equals "$(links_into "$clone")" ""
  [[ ! -e $clone ]] || fail "the clone is still there"
  equals "$(cat "$HERDR_CONFIG_PATH")" "onboarding = false"
  equals "$(cat "$FAKE/plugins")" ""
  equals "$(cat "$HOME/.config/heel/projects/app.md")" "- Review: thorough"
  [[ ! -L $HOME/.claude/co-herdr && -L $HOME/.claude/herdr-coord ]] || fail "the wrong one of the two links is gone"
  [[ -e $HOME/.claude/skills/mine/SKILL.md && -L $HOME/.claude/skills/other ]] || fail "it took something of the user's"
}

without_a_yes_nothing_changes() {
  installed
  exits 1 "$coh" uninstall </dev/null; has "nothing was changed"; has "coh uninstall --yes"
  exits 1 python3 -I "$root/tests/terminal.py" "Go ahead? [y/N]" '\r' -- "$coh" uninstall; has "Nothing was changed."
  [[ -L $coh && -e $clone && $(cat "$FAKE/plugins") == heel ]] || fail "it took something away"
  exits 2 "$coh" uninstall --nonsense
}

while_a_coordinator_runs_nothing_changes() {
  installed; agent w1 app-coord idle; agent w2 feat-x idle
  exits 1 "$coh" uninstall --yes; has "nothing was changed: app-coord."
  # In another session of herdr too.
  mv "$FAKE/agents" "$FAKE/agents-elsewhere"
  exits 1 "$coh" uninstall --yes; has "nothing was changed: app-coord."
  [[ -L $coh && -e $clone ]] || fail "it took something away"
}

a_clone_of_the_users_own_stays() {
  installed "$T/mine/co-herdr"
  passes "$coh" uninstall --yes
  has "co-herdr itself, in $T/mine/co-herdr, as you made it yourself"
  equals "$(links_into "$clone")" ""; [[ -e $clone/get.sh ]] || fail "the clone is gone"
}

# As where /home is a link to /var/home: what is linked has the one name, and what it's compared with the other.
through_a_home_that_is_a_link_it_finds_them() {
  mv "$HOME" "$T/real-home"; ln -s "$T/real-home" "$HOME"
  installed
  passes "$coh" uninstall --yes
  [[ ! -L $coh && ! -L $HOME/.claude/skills/coh && ! -e $clone ]] || fail "it's still there: $(ls -l "$coh" "$HOME/.claude/skills")"
}

a_name_where_nothing_runs_is_no_coordinator() {
  installed; agent w1 app-general unknown
  passes "$coh" uninstall --yes; [[ ! -L $coh ]] || fail "it's still there"
}

# Each of these is work that is nowhere else.
so_does_one_with_work_in_it() {
  installed
  local how=$1 why=${2:-"it may have files of yours in it, such as"}
  case $how in
    file) echo x >"$clone/notes"; git -C "$clone" config status.showUntrackedFiles no ;;
    commit) git -C "$clone" commit -q --allow-empty -m mine ;;
    branch) git -C "$clone" switch -q -c topic; git -C "$clone" commit -q --allow-empty -m mine; git -C "$clone" switch -q - ;;
    tag) git -C "$clone" commit -q --allow-empty -m mine; git -C "$clone" tag mine; git -C "$clone" reset -q --hard HEAD~1 ;;
    stash) echo x >>"$clone/README.md"; git -C "$clone" stash -q ;;
    worktree) git -C "$clone" worktree add -q "$T/tree" -b tree ;;
    excluded) mkdir "$clone/notes"; echo x >"$clone/notes/plan.md"; echo notes/ >>"$clone/.git/info/exclude" ;;
    ignored) echo CLAUDE.local.md >"$T/ignore"; git config --global core.excludesFile "$T/ignore"; echo x >"$clone/CLAUDE.local.md" ;;
    hidden) echo x >>"$clone/README.md"; git -C "$clone" update-index --assume-unchanged README.md ;;
    version) git -C "$clone" commit -q --allow-empty -m mine; git -C "$clone" tag v0.4.0-mine; git -C "$clone" checkout -q v0.1.0 ;;
    "release of mine") git -C "$clone" switch -q -c topic; git -C "$clone" commit -q --allow-empty -m mine; git -C "$clone" tag v9.0.0
      git -C "$clone" checkout -q v0.1.0; git -C "$clone" branch -q -D topic ;;
    lost) git -C "$clone" checkout -q --detach; git -C "$clone" commit -q --allow-empty -m mine; git -C "$clone" checkout -q main ;;
    broken) echo x >"$clone/.git/index" ;;
    # HEAD is at an exact version there, which GitHub doesn't have.
    "version of mine") git -C "$clone" switch -q -c topic; git -C "$clone" commit -q --allow-empty -m one; git -C "$clone" commit -q --allow-empty -m two; git -C "$clone" tag v1.0.0 ;;
    # Both on a commit that GitHub has.
    "tag with words") git -C "$clone" tag -a mine -m "long notes" ;;
    "new branch") git -C "$clone" branch idea ;;
    # GitHub had it, on a branch that is gone now there and here.
    "gone branch") git -C "$clone" switch -q -c topic; git -C "$clone" commit -q --allow-empty -m mine; git -C "$clone" push -q origin topic
      git -C "$clone" switch -q main; git -C "$clone" branch -q -D topic; git -C "$T/source" branch -q -D topic ;;
    "moved version") git -C "$clone" commit -q --allow-empty -m mine; git -C "$clone" tag -f v0.1.0 >/dev/null ;;
    built) echo x >"$clone/dashboard/bin/my-notes.md" ;;
    target) mkdir -p "$clone/dashboard/target/release"; echo x >"$clone/dashboard/target/release/mine" ;;
    hook) echo 'exit 0' >"$clone/.git/hooks/pre-commit" ;;
  esac
  passes "$coh" uninstall --yes
  has "co-herdr itself stays in ~/.local/share/co-herdr, as $why"; has "  - co-herdr itself, in ~/.local/share/co-herdr, as $why"
  [[ -e $clone/get.sh ]] || fail "$how: the clone is gone"
}
commits="it may have a commit, a branch or a tag that GitHub doesn't have"
a_file_that_isnt_committed_keeps_it() { so_does_one_with_work_in_it file; }
a_commit_that_isnt_pushed_keeps_it() { so_does_one_with_work_in_it commit "$commits"; }
a_branch_that_isnt_pushed_keeps_it() { so_does_one_with_work_in_it branch "$commits"; }
a_tag_that_isnt_pushed_keeps_it() { so_does_one_with_work_in_it tag "$commits"; }
a_stash_keeps_it() { so_does_one_with_work_in_it stash "$commits"; }
a_worktree_keeps_it() { so_does_one_with_work_in_it worktree "there may be another worktree of it"; }
two_commits_under_a_version_of_the_users_own_keep_it() { so_does_one_with_work_in_it "version of mine" "$commits"; }
a_tag_with_words_of_the_users_keeps_it() { so_does_one_with_work_in_it "tag with words" "$commits"; }
a_branch_without_commits_of_its_own_keeps_it() { so_does_one_with_work_in_it "new branch" "$commits"; }
a_commit_whose_branch_is_gone_everywhere_keeps_it() { so_does_one_with_work_in_it "gone branch" "$commits"; }
a_version_that_was_moved_keeps_it() { so_does_one_with_work_in_it "moved version" "$commits"; }
a_file_beside_what_we_build_keeps_it() { so_does_one_with_work_in_it built "it may have files of yours in it, such as dashboard/bin/my-notes.md"; }
a_file_where_cargo_builds_keeps_it() { so_does_one_with_work_in_it target; }
a_hook_keeps_it() { so_does_one_with_work_in_it hook "it may have files of yours in it, such as .git/hooks/pre-commit"; }
a_file_that_git_is_told_to_ignore_keeps_it() { so_does_one_with_work_in_it excluded; }
one_that_the_user_ignores_everywhere_does_too() { so_does_one_with_work_in_it ignored; }
a_change_that_git_is_told_not_to_show_keeps_it() { so_does_one_with_work_in_it hidden; }
a_tag_that_only_looks_like_a_release_keeps_it() { so_does_one_with_work_in_it version "$commits"; }
a_release_of_the_users_own_keeps_it() { so_does_one_with_work_in_it "release of mine" "$commits"; }
a_commit_that_nothing_leads_to_keeps_it() { so_does_one_with_work_in_it lost "$commits"; }
where_git_cant_say_it_stays() { so_does_one_with_work_in_it broken "it may have files of yours in it"; }

# As coh update leaves it: that release isn't on the branch main that this clone knows.
a_clone_at_a_later_release_goes() {
  installed
  git -C "$T/source" commit -q --allow-empty -m later; git -C "$T/source" tag v0.2.0
  git -C "$clone" fetch -q --no-tags origin refs/tags/v0.2.0:refs/tags/v0.2.0; git -C "$clone" update-ref refs/remotes/origin/main v0.1.0
  git -C "$clone" checkout -q --detach v0.2.0
  mv "$T/source" "$T/away"
  passes "$coh" uninstall --yes; has "stays in ~/.local/share/co-herdr, as GitHub couldn't be asked now"; [[ -e $clone ]] || fail "it went, though GitHub couldn't be asked"
  # Then it can be.
  mv "$T/away" "$T/source"; "$clone/install.sh" --main >/dev/null 2>&1
  passes "$coh" uninstall --yes; [[ ! -e $clone ]] || fail "it's still there: $out"
}

check all_of_it_goes_and_the_settings_stay
check without_a_yes_nothing_changes
check while_a_coordinator_runs_nothing_changes
check through_a_home_that_is_a_link_it_finds_them
check a_name_where_nothing_runs_is_no_coordinator
check a_clone_of_the_users_own_stays
check a_file_that_isnt_committed_keeps_it
check a_commit_that_isnt_pushed_keeps_it
check a_branch_that_isnt_pushed_keeps_it
check a_tag_that_isnt_pushed_keeps_it
check a_stash_keeps_it
check a_worktree_keeps_it
check a_file_that_git_is_told_to_ignore_keeps_it
check one_that_the_user_ignores_everywhere_does_too
check a_change_that_git_is_told_not_to_show_keeps_it
check a_tag_that_only_looks_like_a_release_keeps_it
check a_release_of_the_users_own_keeps_it
check a_commit_that_nothing_leads_to_keeps_it
check where_git_cant_say_it_stays
check a_clone_at_a_later_release_goes
check two_commits_under_a_version_of_the_users_own_keep_it
check a_tag_with_words_of_the_users_keeps_it
check a_branch_without_commits_of_its_own_keeps_it
check a_commit_whose_branch_is_gone_everywhere_keeps_it
check a_version_that_was_moved_keeps_it
check a_file_beside_what_we_build_keeps_it
check a_file_where_cargo_builds_keeps_it
check a_hook_keeps_it
finish
