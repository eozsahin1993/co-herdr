#!/usr/bin/env bash
# heel uninstall: takes away what the installer put there, and nothing of the user's.
# shellcheck source=tests/throwaway.sh
source "$(dirname "$0")/throwaway.sh"
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck disable=SC2086  # words
only_tools $system_tools git jq curl

# installed [<folder>]: this checkout as a clone there, linked in, with the plugin, the key and herdr's look.
installed() {
  clone=${1:-$HOME/.local/share/heel}
  export HERDR_CONFIG_PATH="$HOME/.config/herdr/config.toml"
  mkdir -p "$HOME/.config/herdr" "$T/source"; printf 'onboarding = false\n' >"$HERDR_CONFIG_PATH"
  rm "$HOME/.claude/skills/heel-settings"  # lib.sh's, which leads into this checkout
  (cd "$root" && git ls-files -z --cached --others --exclude-standard | xargs -0 tar cf - 2>/dev/null) | tar xf - -C "$T/source"
  (cd "$T/source" && git init -q && git symbolic-ref HEAD refs/heads/main && git add -A && git commit -qm Heel && git tag v0.1.0)
  git clone -q "$T/source" "$clone"
  mkdir -p "$clone/dashboard/bin"; cp "$program" "$clone/dashboard/bin/"
  "$clone/install.sh" --main >/dev/null 2>&1
  heel="$HOME/.local/bin/heel"
  [[ -L $heel && -L $HOME/.claude/skills/heel ]] || fail "it isn't installed"
  echo heel >"$FAKE/plugins"
  mkdir -p "$HOME/.config/heel/projects"; echo "- Review: thorough" >"$HOME/.config/heel/projects/app.md"
}
links_into() { find "$HOME" -type l -lname "$1/*"; }

all_of_it_goes_and_the_settings_stay() {
  installed
  : >"$clone/dashboard/bin/heel-panes-0123456789ab"  # the program's name until December 2026
  : >"$clone/dashboard/bin/failed"; : >"$clone/dashboard/bin/unused"  # notes of dashboard/fetch.sh and install.sh
  mkdir -p "$clone/dashboard/bin/"{new.Ab12Cd,next.123-0/agents}  # and a download and an update that were stopped
  : >"$clone/dashboard/bin/new.Ab12Cd/heel-macos-arm64"; : >"$clone/dashboard/bin/next.123-0/version.tar"; : >"$clone/dashboard/bin/next.123-0/agents/mod.rs"
  "$heel" key --write >/dev/null; "$heel" sidebar --write >/dev/null
  mkdir -p "$HOME/.claude/skills/mine"; echo mine >"$HOME/.claude/skills/mine/SKILL.md"; ln -s "$T/source/skills/heel" "$HOME/.claude/skills/other"
  passes "$heel" uninstall --yes
  has "the plugin in herdr"; has "the key in herdr's config"; has "Heel's look"; has "your settings, rules and lists: ~/.config/heel"
  equals "$(links_into "$clone")" ""
  [[ ! -e $clone ]] || fail "the clone is still there"
  equals "$(cat "$HERDR_CONFIG_PATH")" "onboarding = false"
  equals "$(cat "$FAKE/plugins")" ""
  equals "$(cat "$HOME/.config/heel/projects/app.md")" "- Review: thorough"
  [[ -e $HOME/.claude/skills/mine/SKILL.md && -L $HOME/.claude/skills/other ]] || fail "it took something of the user's"
}

# As one that the user has changed: it's never guessed where that ends. herdr would go on calling a command that is gone.
a_look_that_cant_be_taken_out_is_said_so() {
  installed
  "$heel" key --write >/dev/null; "$heel" sidebar --write >/dev/null
  sed -i.bak '/^# Heel: names only/a\
# mine
' "$HERDR_CONFIG_PATH"
  passes "$heel" uninstall --yes
  has "Heel's look is still in ~/.config/herdr/config.toml"; has 'the lines from "# Heel: names only" to "panel_bg"'; has "Heel is uninstalled"
  grep 'heel bar' "$HERDR_CONFIG_PATH" >/dev/null || fail "it's gone"
  ! grep 'coordinator\|heel.open' "$HERDR_CONFIG_PATH" || fail "the key is still there"
  # What it says to take out is all of it.
  equals "$(sed '/^# Heel: names only/,/^panel_bg/d' "$HERDR_CONFIG_PATH" | grep .)" "onboarding = false"
}

# This version's own can't be had then, and it isn't needed: any that knows how will do.
without_its_program_it_takes_mains_newest() {
  local key=${program##*-}
  installed; "$heel" sidebar --write >/dev/null
  echo "// changed" >>"$clone/dashboard/src/main.rs"; git -C "$clone" commit -qam change; git -C "$clone" push -q origin HEAD:refs/heads/changed
  mv "$clone/dashboard/bin/heel-$key" "$T/its-program"
  export HEEL_PANES_URL="file://$T/nowhere"
  exits 1 "$heel" uninstall --yes; has "missing  Heel's program, which heel uninstall --yes needs"
  [[ -L $heel && -e $clone && $(cat "$FAKE/plugins") == heel ]] || fail "it took something away"
  grep 'heel bar' "$HERDR_CONFIG_PATH" >/dev/null || fail "it took the look out"
  publish "$root"; mkdir -p "$T/panes/panes-newest"; echo "$key" >"$T/panes/panes-newest/key"
  passes "$heel" uninstall --yes; has "Heel is uninstalled"
  [[ ! -L $heel ]] || fail "it's still there"
  equals "$(cat "$HERDR_CONFIG_PATH")" "onboarding = false"
}

without_a_yes_nothing_changes() {
  installed
  exits 1 "$heel" uninstall </dev/null; has "nothing was changed"; has "heel uninstall --yes"
  exits 1 python3 -I "$root/tests/terminal.py" "Go ahead? [y/N]" '\r' -- "$heel" uninstall; has "Nothing was changed."
  [[ -L $heel && -e $clone && $(cat "$FAKE/plugins") == heel ]] || fail "it took something away"
  exits 2 "$heel" uninstall --nonsense
}

while_a_coordinator_runs_nothing_changes() {
  installed; agent w1 app-coord idle; agent w2 feat-x idle
  exits 1 "$heel" uninstall --yes; has "nothing was changed: app-coord."
  # In another session of herdr too.
  mv "$FAKE/agents" "$FAKE/agents-elsewhere"
  exits 1 "$heel" uninstall --yes; has "nothing was changed: app-coord."
  [[ -L $heel && -e $clone ]] || fail "it took something away"
}

# is_unfinished: the clone is whole, and says with which command it goes on. Once nothing is in its way, that does the rest.
is_unfinished() {
  has "Heel isn't uninstalled yet"; has "  $clone/bin/heel uninstall"; has "  - Heel itself, in ~/.local/share/heel, to finish this with"
  [[ -e $clone/get.sh && -d $clone/.git ]] || fail "the clone isn't whole"
  equals "$(ls "$HOME/.local/share")" heel
  chmod 700 "$1"; passes "$clone/bin/heel" uninstall --yes; has "Heel is uninstalled. Still there:"
  equals "$(links_into "$clone")" ""; [[ ! -e $clone ]] || fail "the clone is still there"
}
a_link_that_cant_go_keeps_the_clone_to_finish_with() {
  [[ $(id -u) != 0 ]] || return 0  # who may do anything
  installed; chmod 500 "$HOME/.claude/skills"
  exits 1 "$heel" uninstall --yes; has "couldn't take away ~/.claude/skills/heel: "; lacks "Heel is uninstalled"
  [[ ! -L $heel && -L $HOME/.claude/skills/heel ]] || fail "it stopped there, or went on with nothing in its way"
  is_unfinished "$HOME/.claude/skills"
}
a_clone_that_cant_go_stays_whole() {
  [[ $(id -u) != 0 ]] || return 0
  installed; chmod 500 "$HOME/.local/share"
  exits 1 "$heel" uninstall --yes; has "couldn't take away ~/.local/share/heel: "; lacks "Heel is uninstalled"
  is_unfinished "$HOME/.local/share"
}
# A new one can go to its place then.
a_rest_of_it_is_named_and_not_in_the_way() {
  [[ $(id -u) != 0 ]] || return 0
  installed; chmod 500 "$clone/docs"
  exits 1 "$heel" uninstall --yes; chmod 700 "$HOME/.local/share/"heel.old.*/docs
  has "Heel is uninstalled, but a rest of it couldn't be taken away"; has "which you can delete: ~/.local/share/heel.old."
  [[ ! -e $clone && ! -L $heel && ! -L $HOME/.claude/skills/heel ]] || fail "it's still there"
}

# wrapped <command> <case>: that does this first.
wrapped() { mkdir -p "$T/wrap"; printf '#!/bin/bash\ncase "$*" in\n%s\nesac\nexec "%s" "$@"\n' "$2" "$(type -P "$1")" >"$T/wrap/$1"; chmod +x "$T/wrap/$1"; PATH="$T/wrap:$PATH"; }
what_comes_while_herdr_works_counts_too() {
  installed; wrapped herdr "'plugin uninstall '*) echo mine >'$clone/notes' ;;"
  passes "$heel" uninstall --yes
  has "  - Heel itself, in ~/.local/share/heel, as it may have files of yours in it, such as notes. Once that has changed, this takes it away: $clone/bin/heel uninstall"
  [[ $(cat "$clone/notes") == mine && ! -L $heel ]] || fail "the note is gone, or Heel is still there"
  rm "$clone/notes"; passes "$clone/bin/heel" uninstall --yes; [[ ! -e $clone ]] || fail "it's still there: $out"
}
# That can take long, with a bad network.
what_comes_while_github_is_asked_counts_too() {
  installed; wrapped git "*ls-remote*) echo mine >'$clone/notes' ;;"
  passes "$heel" uninstall --yes; has "as it may have files of yours in it, such as notes"
  [[ $(cat "$clone/notes") == mine && ! -L $heel ]] || fail "the note is gone, or Heel is still there"
}
stopped_halfway_it_says_how_to_finish() {
  installed; wrapped herdr "'plugin uninstall '*) kill -INT \"\$PPID\"; sleep 5 ;;"
  # The checks run in the background, and bash has Ctrl-C ignored there.
  # shellcheck disable=SC2016  # it's Perl's
  exits 130 perl -e '$SIG{INT} = "DEFAULT"; exec @ARGV' "$heel" uninstall --yes; has "stopped halfway, so a part of Heel may be gone. This finishes it: $clone/bin/heel uninstall"
  [[ -L $heel && -e $clone/get.sh ]] || fail "it went on"
  rm "$T/wrap/herdr"; passes "$clone/bin/heel" uninstall --yes; [[ ! -e $clone ]] || fail "it's still there: $out"
}
# As after an update of macOS, until its tools are there again.
without_a_git_that_works_it_stays() {
  installed; wrapped git "*rev-parse*) echo 'xcrun: error: invalid active developer path' >&2; exit 1 ;;"
  passes "$heel" uninstall --yes
  has "  - Heel itself, in ~/.local/share/heel, as git doesn't say what is in it: xcrun: error: invalid active developer path. Once that has changed, this takes it away: $clone/bin/heel uninstall"
  [[ -e $clone/get.sh ]] || fail "the clone is gone"
  rm "$T/wrap/git"; passes "$clone/bin/heel" uninstall --yes; [[ ! -e $clone ]] || fail "it's still there: $out"
}
from_another_clone_it_names_the_one_in_use() {
  installed; git clone -q "$T/source" "$T/dev"; mkdir -p "$T/dev/dashboard/bin"; cp "$program" "$T/dev/dashboard/bin/"
  exits 1 "$T/dev/bin/heel" uninstall --yes; has "the one in ~/.local/share/heel, not this one in $T/dev, so nothing was changed. To uninstall that one: $clone/bin/heel uninstall"
  [[ -L $heel && -e $clone && $(cat "$FAKE/plugins") == heel ]] || fail "it took something away"
}
# Links that nobody can see, so nobody knows whether all are gone.
a_folder_of_skills_that_cant_be_read_isnt_done_yet() {
  [[ $(id -u) != 0 ]] || return 0
  installed; chmod 300 "$HOME/.claude/skills"
  exits 1 "$heel" uninstall --yes; has "couldn't look into ~/.claude/skills for links to Heel: "; lacks "Heel is uninstalled"
  is_unfinished "$HOME/.claude/skills"
}

# As it can be open for hours.
what_comes_while_it_asks_counts_too() {
  installed
  passes python3 -I "$root/tests/terminal.py" "Go ahead? [y/N]" '' "\$ echo mine >'$clone/notes'" 'y\r' -- "$heel" uninstall
  has "  - Heel itself, in ~/.local/share/heel, as it may have files of yours in it, such as notes"
  [[ $(cat "$clone/notes") == mine && ! -L $heel ]] || fail "the note is gone, or Heel is still there"
  rm "$clone/notes"; "$clone/install.sh" --main >/dev/null 2>&1
  agent w1 app-coord idle; mv "$FAKE/agents" "$T/agents"
  exits 1 python3 -I "$root/tests/terminal.py" "Go ahead? [y/N]" '' "\$ cp '$T/agents' '$FAKE/agents'" 'y\r' -- "$heel" uninstall
  has "nothing was changed: app-coord."; [[ -L $heel && -e $clone ]] || fail "it took something away"
}

in_a_home_with_a_space_it_goes_from_inside_too() {
  mv "$HOME" "$T/my home"; export HOME="$T/my home" XDG_CONFIG_HOME="$T/my home/.config"
  installed; cd "$clone/docs" || fail "there are no docs"
  passes "$heel" uninstall --yes; has "Heel is uninstalled. Still there:"
  [[ ! -L $heel && ! -e $clone && -d $HOME/.config/heel/projects ]] || fail "it's still there, or the settings are gone"
}

a_clone_of_the_users_own_stays() {
  installed "$T/mine/heel"
  passes "$heel" uninstall --yes
  has "Heel itself, in $T/mine/heel, as you made it yourself"
  equals "$(links_into "$clone")" ""; [[ -e $clone/get.sh ]] || fail "the clone is gone"
}

# As where /home is a link to /var/home: what is linked has the one name, and what it's compared with the other.
through_a_home_that_is_a_link_it_finds_them() {
  mv "$HOME" "$T/real-home"; ln -s "$T/real-home" "$HOME"
  installed
  passes "$heel" uninstall --yes
  [[ ! -L $heel && ! -L $HOME/.claude/skills/heel && ! -e $clone ]] || fail "it's still there: $(ls -l "$heel" "$HOME/.claude/skills")"
}

a_name_where_nothing_runs_is_no_coordinator() {
  installed; agent w1 app-general unknown
  passes "$heel" uninstall --yes; [[ ! -L $heel ]] || fail "it's still there"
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
    repository) git init -q "$clone/mine"; git -C "$clone/mine" commit -q --allow-empty -m mine ;;
    # Git in the clone says nothing at all of that one.
    "repository in docs") git init -q "$clone/docs"; git -C "$clone/docs" commit -q --allow-empty -m mine; equals "$(git -C "$clone" status --porcelain --ignored)" "!! dashboard/bin/" ;;
    "unreadable folder") mkdir "$clone/docs/mine"; echo x >"$clone/docs/mine/plan.md"; chmod 000 "$clone/docs/mine" ;;
    # Nobody knows what that was.
    unreadable) local id; id=$(git -C "$clone" commit-tree -m mine 'HEAD^{tree}'); id="$clone/.git/objects/${id:0:2}/${id:2}"; chmod u+w "$id"; : >"$id" ;;
    # HEAD is at an exact version there, which GitHub doesn't have.
    "version of mine") git -C "$clone" switch -q -c topic; git -C "$clone" commit -q --allow-empty -m one; git -C "$clone" commit -q --allow-empty -m two; git -C "$clone" tag v1.0.0 ;;
    # Both on a commit that GitHub has.
    "tag with words") git -C "$clone" tag -a mine -m "long notes" ;;
    "new branch") git -C "$clone" branch idea ;;
    # GitHub had it, on a branch that is gone now there and here.
    "gone branch") git -C "$clone" switch -q -c topic; git -C "$clone" commit -q --allow-empty -m mine; git -C "$clone" push -q origin topic
      git -C "$clone" switch -q main; git -C "$clone" branch -q -D topic; git -C "$T/source" branch -q -D topic ;;
    # The same in a worktree that is gone too: git has no log any more that leads there.
    "gone worktree") git -C "$clone" worktree add -q "$T/tree" -b topic; git -C "$T/tree" commit -q --allow-empty -m mine; git -C "$T/tree" push -q origin topic
      git -C "$clone" worktree remove "$T/tree"; git -C "$clone" branch -q -D topic; git -C "$T/source" branch -q -D topic; git -C "$clone" fetch -q --prune ;;
    # In a pack that git can't look into, and passes over without a word, or with one and a good end.
    "pack without its list") pack_of_mine; mv "$pack.idx" "$T/list" ;;
    "pack with an unreadable list") pack_of_mine; chmod 000 "$pack.idx" ;;
    "pack with a broken list") pack_of_mine; chmod 600 "$pack.idx"; echo x >"$pack.idx" ;;
    "moved version") git -C "$clone" commit -q --allow-empty -m mine; git -C "$clone" tag -f v0.1.0 >/dev/null ;;
    built) echo x >"$clone/dashboard/bin/my-notes.md" ;;
    target) mkdir -p "$clone/dashboard/target/release"; echo x >"$clone/dashboard/target/release/mine" ;;
    hook) echo 'exit 0' >"$clone/.git/hooks/pre-commit" ;;
    # With a commit that is only there.
    submodule) git init -q "$T/part"; git -C "$T/part" commit -q --allow-empty -m one; git -C "$clone" -c protocol.file.allow=always submodule --quiet add "$T/part" part
      git -C "$clone/part" commit -q --allow-empty -m mine; git -C "$clone" rm -q -f part .gitmodules; git -C "$clone" config --remove-section submodule.part; rm -rf "$clone/part" ;;
    # It would count as one that GitHub has.
    graft) git -C "$clone" commit -q --allow-empty -m mine; git -C "$clone" rev-parse HEAD~1 HEAD | paste -d' ' -s - >"$clone/.git/info/grafts"; git -C "$clone" reset -q --hard HEAD~1 ;;
    exclude) echo notes/ >>"$clone/.git/info/exclude" ;;
    remote) git -C "$clone" remote add mine "$T/nowhere" ;;
  esac
  passes "$heel" uninstall --yes
  has "Heel itself stays in ~/.local/share/heel, as $why"; has "  - Heel itself, in ~/.local/share/heel, as $why"
  [[ -e $clone/get.sh ]] || fail "$how: the clone is gone"
}
# pack_of_mine: a commit in a pack of its own, and HEAD at the release, so that git needs neither.
pack_of_mine() {
  git -C "$clone" commit -q --allow-empty -m mine; git -C "$clone" tag mine
  pack="$clone/.git/objects/pack/pack-$(git -C "$clone" rev-list --objects origin/main..mine | git -C "$clone" pack-objects -q "$clone/.git/objects/pack/pack")"
  git -C "$clone" prune-packed; git -C "$clone" checkout -q --detach v0.1.0; git -C "$clone" tag -d mine >/dev/null; git -C "$clone" branch -q -f main origin/main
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
a_commit_whose_worktree_is_gone_too_keeps_it() { so_does_one_with_work_in_it "gone worktree" "$commits"; }
a_version_that_was_moved_keeps_it() { so_does_one_with_work_in_it "moved version" "$commits"; }
a_file_beside_what_we_build_keeps_it() { so_does_one_with_work_in_it built "it may have files of yours in it, such as dashboard/bin/my-notes.md"; }
a_file_where_cargo_builds_keeps_it() { so_does_one_with_work_in_it target; }
a_hook_keeps_it() { so_does_one_with_work_in_it hook "it may have files of yours in it, such as .git/hooks/pre-commit"; }
a_submodule_that_was_taken_out_keeps_it() { so_does_one_with_work_in_it submodule "it may have files of yours in it, such as .git/modules"; }
a_commit_grafted_under_main_keeps_it() { so_does_one_with_work_in_it graft "it may have files of yours in it, such as .git/info/grafts"; }
a_list_of_what_to_ignore_keeps_it() { so_does_one_with_work_in_it exclude "it may have files of yours in it, such as .git/info/exclude"; }
another_remote_keeps_it() { so_does_one_with_work_in_it remote "it may have files of yours in it, such as .git/config"; }
a_file_that_git_is_told_to_ignore_keeps_it() { so_does_one_with_work_in_it excluded; }
one_that_the_user_ignores_everywhere_does_too() { so_does_one_with_work_in_it ignored; }
a_change_that_git_is_told_not_to_show_keeps_it() { so_does_one_with_work_in_it hidden; }
a_tag_that_only_looks_like_a_release_keeps_it() { so_does_one_with_work_in_it version "$commits"; }
a_release_of_the_users_own_keeps_it() { so_does_one_with_work_in_it "release of mine" "$commits"; }
a_commit_that_nothing_leads_to_keeps_it() { so_does_one_with_work_in_it lost "$commits"; }
a_repository_in_it_keeps_it() { so_does_one_with_work_in_it repository "it may have files of yours in it, such as mine/"; }
a_repository_in_a_folder_of_ours_does_too() { so_does_one_with_work_in_it "repository in docs" "it may have files of yours in it, such as docs/.git"; }
a_folder_that_cant_be_read_keeps_it() {
  [[ $(id -u) != 0 ]] || return 0
  so_does_one_with_work_in_it "unreadable folder" "it may have files of yours in it, such as docs/mine"
  chmod 700 "$clone/docs/mine"; equals "$(cat "$clone/docs/mine/plan.md")" x
}
# Git says nothing of those: the user's worktree would be a broken one, and their tag gone.
names_that_cant_be_read_keep_it() {
  [[ $(id -u) != 0 ]] || return 0
  installed
  git -C "$clone" worktree add -q "$T/tree" -b tree; chmod 000 "$clone/.git/worktrees"
  passes "$heel" uninstall --yes; chmod 700 "$clone/.git/worktrees"
  has "it may have files of yours in it, such as .git/worktrees"; passes git -C "$T/tree" status
  git -C "$clone" worktree remove "$T/tree"; git -C "$clone" branch -q -D tree
  git -C "$clone" tag -a mine -m "long notes"; chmod 000 "$clone/.git/refs/tags"
  passes "$clone/bin/heel" uninstall --yes; chmod 700 "$clone/.git/refs/tags"
  has "it may have files of yours in it, such as .git/refs"; equals "$(git -C "$clone" tag -l --format='%(contents:subject)' mine)" "long notes"
}
what_git_cant_read_keeps_it() { so_does_one_with_work_in_it unreadable "$commits"; }
a_pack_without_its_list_keeps_it() { so_does_one_with_work_in_it "pack without its list" "$commits"; }
a_pack_with_an_unreadable_list_keeps_it() { [[ $(id -u) != 0 ]] || return 0; so_does_one_with_work_in_it "pack with an unreadable list" "$commits"; }
a_pack_with_a_broken_list_keeps_it() { so_does_one_with_work_in_it "pack with a broken list" "$commits"; }
where_git_cant_say_it_stays() { so_does_one_with_work_in_it broken "it may have files of yours in it"; }

# As heel update leaves it: that release isn't on the branch main that this clone knows.
a_clone_at_a_later_release_goes() {
  installed
  git -C "$T/source" commit -q --allow-empty -m later; git -C "$T/source" tag v0.2.0
  git -C "$clone" fetch -q --no-tags origin refs/tags/v0.2.0:refs/tags/v0.2.0; git -C "$clone" update-ref refs/remotes/origin/main v0.1.0
  git -C "$clone" checkout -q --detach v0.2.0
  mv "$T/source" "$T/away"
  passes "$heel" uninstall --yes; has "stays in ~/.local/share/heel, as GitHub couldn't be asked now"; has "Once that has changed, this takes it away: $clone/bin/heel uninstall"; [[ -e $clone ]] || fail "it went, though GitHub couldn't be asked"
  # Then it can be.
  mv "$T/away" "$T/source"
  passes "$clone/bin/heel" uninstall --yes; [[ ! -e $clone ]] || fail "it's still there: $out"
}

# In the other format for names, which will be git's usual one, and after git has tidied up, with its memory for conflicts on.
a_clone_in_gits_newer_format_goes_too() {
  git config --global init.defaultRefFormat reftable; git config --global rerere.enabled true
  installed
  [[ -d $clone/.git/reftable ]] || echo "this git doesn't have that format"
  git -C "$clone" gc -q; [[ -d $clone/.git/rr-cache ]] || mkdir "$clone/.git/rr-cache"
  cp -R "$clone" "$T/copy"
  passes "$heel" uninstall --yes; has "Heel is uninstalled. Still there:"; [[ ! -e $clone ]] || fail "it's still there: $out"
  # But not with how the user solved one.
  mv "$T/copy" "$clone"; mkdir "$clone/.git/rr-cache/0123"; echo x >"$clone/.git/rr-cache/0123/postimage"
  passes "$clone/bin/heel" uninstall --yes; has "it may have files of yours in it, such as .git/rr-cache/0123"; [[ -e $clone ]] || fail "it's gone"
}

check all_of_it_goes_and_the_settings_stay
check a_look_that_cant_be_taken_out_is_said_so
check without_its_program_it_takes_mains_newest
check without_a_yes_nothing_changes
check while_a_coordinator_runs_nothing_changes
check through_a_home_that_is_a_link_it_finds_them
check a_name_where_nothing_runs_is_no_coordinator
check a_link_that_cant_go_keeps_the_clone_to_finish_with
check a_clone_that_cant_go_stays_whole
check a_rest_of_it_is_named_and_not_in_the_way
check what_comes_while_it_asks_counts_too
check what_comes_while_herdr_works_counts_too
check what_comes_while_github_is_asked_counts_too
check stopped_halfway_it_says_how_to_finish
check without_a_git_that_works_it_stays
check from_another_clone_it_names_the_one_in_use
check a_folder_of_skills_that_cant_be_read_isnt_done_yet
check in_a_home_with_a_space_it_goes_from_inside_too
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
check a_repository_in_it_keeps_it
check a_repository_in_a_folder_of_ours_does_too
check a_folder_that_cant_be_read_keeps_it
check a_clone_in_gits_newer_format_goes_too
check what_git_cant_read_keeps_it
check names_that_cant_be_read_keep_it
check a_pack_without_its_list_keeps_it
check a_pack_with_an_unreadable_list_keeps_it
check a_pack_with_a_broken_list_keeps_it
check a_clone_at_a_later_release_goes
check two_commits_under_a_version_of_the_users_own_keep_it
check a_tag_with_words_of_the_users_keeps_it
check a_branch_without_commits_of_its_own_keeps_it
check a_commit_whose_branch_is_gone_everywhere_keeps_it
check a_commit_whose_worktree_is_gone_too_keeps_it
check a_version_that_was_moved_keeps_it
check a_file_beside_what_we_build_keeps_it
check a_file_where_cargo_builds_keeps_it
check a_hook_keeps_it
check a_submodule_that_was_taken_out_keeps_it
check a_commit_grafted_under_main_keeps_it
check a_list_of_what_to_ignore_keeps_it
check another_remote_keeps_it
finish
