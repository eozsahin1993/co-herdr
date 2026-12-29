#!/usr/bin/env bash
# bin/move.sh, mostly through install.sh: Heel's files arrive in ~/.config/heel from wherever they
# were, also when they are links into the user's own repos, and nothing of them is lost on the way.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# shellcheck source=tests/moving.sh
source "$(dirname "$0")/moving.sh"

a_plain_install_moves() {
  unset XDG_CONFIG_HOME; places; before "$old"
  passes "$root/install.sh" --dry-run; has "would move $old to $new"; has "would move its state/ to $state"; no_file "$new"
  passes "$root/install.sh"; has "moved    $old to $new"
  in_place; kept_all; again; no_file "$older"
  equals "$(cat "$new/backup/before-move/projects/app.md")" "$(printf '# app\n\n- Merge: me')"
}
one_from_before_the_new_name_moves() {
  places; before "$older"; old=$older older="$HOME/.claude/co-herdr"
  passes "$root/install.sh"; in_place; kept_all; no_file "$older"; again
}
one_that_was_moved_to_the_new_name_moves() {
  places; before "$old"; ln -s "$old" "$older"
  passes "$root/install.sh"; in_place; kept_all; again
  [[ $older -ef $new ]] || fail "the oldest place leads elsewhere"
}
a_new_machine_starts_at_the_new_place() {
  places; passes "$root/install.sh"; in_place new; again
  passes "$root/skills/heel-settings/settings.sh" --shared set Review none
  [[ -f $new/settings.md ]] || fail "the settings went elsewhere"
}

links_into_repos_arrive_as_links() {
  places; own_repos; installed "$old"; their_scripts
  passes "$root/install.sh"; in_place; links_arrived; again
  their_scripts; in_place; links_arrived; again
}
their_scripts_run_before_heel_on_a_new_machine() {
  places; own_repos; their_scripts
  passes "$root/install.sh"; in_place; links_arrived; again; their_scripts; in_place; links_arrived
}
their_scripts_run_after_heel_on_a_new_machine() {
  places; own_repos; passes "$root/install.sh"; late_scripts; in_place; links_arrived; again
}
# As ln does it where a folder is already, such as the empty one that an earlier installer made.
a_link_that_ended_up_inside_projects_takes_its_place() {
  places; own_repos; installed "$old"; mkdir "$old/projects"; their_scripts
  [[ -L $old/projects/projects ]] || fail "the test is wrong"
  passes "$root/install.sh"; in_place; links_arrived; again
  # And one made later, which the dry run tells of.
  another_home; own_repos; ln -s "$new" "$old"; passes "$root/install.sh"; mkdir "$new/projects"; their_scripts
  passes "$root/bin/move.sh" --dry-run; has "would put your link to"
  passes "$root/install.sh"; in_place; links_arrived; again; no_file "$new/projects.before-heel"
  # And one that the version before the name Heel was stopped in.
  mkdir "$new/projects.before-co-herdr"; mv "$new/projects" "$new/projects.before-co-herdr/"
  passes "$root/install.sh"; in_place; links_arrived; again; no_file "$new/projects.before-co-herdr"
}
but_not_over_settings_of_its_own() {
  places; own_repos; installed "$old"; mkdir "$old/projects"; echo "- Merge: you" >"$old/projects/web.md"; their_scripts
  passes "$root/install.sh"; in_place; has "has settings of its own, such as web.md"
  # Only the user can do that, so it's nothing that is left for an install.
  passes "$root/bin/move.sh" --dry-run; has "has settings of its own, such as web.md"; lacks would
  equals "$("$root/skills/heel-settings/settings.sh" --project web get Merge)" you
  equals "$(listing "$HOME/setup"; listing "$HOME/dots")" "$repos"
}
# It clears the old place first, which is only our link by then.
a_script_that_starts_the_old_folder_anew_makes_no_second_set() {
  places; own_repos; their_scripts; passes "$root/install.sh"
  mv "$old" "$T/gone"; their_scripts; [[ ! -L $old ]] || fail "the test is wrong"
  equals "$(setting Review) $(setting Merge)" "thorough me"
  passes "$root/install.sh"; in_place; links_arrived; again
  no_file "$old.before-heel"
}
the_whole_folder_as_a_link_moves_as_one() {
  places; before "$HOME/dots/all"; ln -s ../dots/all "$old"
  local was; was=$(listing "$HOME/dots")
  passes "$root/install.sh"
  leads_to "$new" "$(cd -P "$HOME/dots/all" && pwd)"; leads_to "$old" "$new"
  equals "$(listing "$HOME/dots")" "$was"; equals "$(setting Review) $(setting Merge)" "thorough me"
}
a_relative_link_still_leads_there() {
  places; own_repos; installed "$old"; ln -s ../../setup/my/heel.md "$old/settings.md"
  export XDG_CONFIG_HOME="$HOME/deep/er/config"; new="$XDG_CONFIG_HOME/heel"
  passes "$root/install.sh"; in_place; equals "$(setting Review)" thorough
}

both_places_are_joined_and_nothing_is_lost() {
  places; before "$old"; mkdir -p "$new/projects"; printf -- '- Review: none\n' >"$new/settings.md"
  passes "$root/install.sh"; in_place; has "both had settings.md"
  equals "$(setting Review) $(setting Merge)" "none me"
  grep -qx -- '- Review: thorough' "$old.before-heel/settings.md" || fail "the other one is gone"
  again
}

xdg_config_home_counts_once() {
  places; before "$old"
  export XDG_CONFIG_HOME="$HOME/conf" XDG_STATE_HOME="$HOME/st"; new="$HOME/conf/heel" state="$HOME/st/heel"
  passes "$root/install.sh"; in_place; kept_all
  # A program without it, such as a hook, finds the same folder, and an install there moves nothing.
  unset XDG_CONFIG_HOME XDG_STATE_HOME
  kept_all; again; leads_to "$HOME/.config/heel" "$new"
  another_home; export XDG_CONFIG_HOME=conf; equals "$(cd "$T" && "$root/bin/installed.sh")" "$new"
}
# Without a link at an old place that says where it is.
also_on_a_new_machine() {
  places; export XDG_CONFIG_HOME="$HOME/conf"; new="$HOME/conf/heel"
  passes "$root/install.sh"; in_place new; leads_to "$HOME/.config/heel" "$new"; again
  passes "$root/skills/heel-settings/settings.sh" --project app set Merge me
  unset XDG_CONFIG_HOME; equals "$(setting Merge)" me; again; in_place new
  # And the other way round.
  another_home; unset XDG_CONFIG_HOME; passes "$root/install.sh"; in_place new
  passes "$root/skills/heel-settings/settings.sh" --project app set Merge me
  export XDG_CONFIG_HOME="$HOME/conf"; equals "$(setting Merge)" me; again; no_file "$HOME/conf/heel"; in_place new
}

on_another_disk_it_is_copied() {
  places; before "$old"; another_disk
  printf -- '- Merge: me\n' >"$old/projects/shop.new-site.md"  # not something half done
  passes "$root/install.sh"; in_place; kept_all; lacks "both had"; again
  equals "$("$root/skills/heel-settings/settings.sh" --project shop.new-site get Merge)" me
  [[ -f $old.before-heel/settings.md ]] || fail "the old folder wasn't kept"
}
without_perl_it_moves_too() { places; before "$old"; without_perl; passes "$root/install.sh"; in_place; kept_all; again; }

# A link one level up means another folder from the new place, and two of the same words mean two files.
a_link_to_beside_the_old_folder_still_leads_there() {
  places; installed "$old"; mkdir -p "$HOME/.claude/my/projects"
  echo '- Review: thorough' >"$HOME/.claude/my/heel.md"; echo '- Merge: me' >"$HOME/.claude/my/projects/app.md"
  ln -s ../my/heel.md "$old/settings.md"; ln -s ../my/projects "$old/projects"
  passes "$root/install.sh"; in_place; equals "$(setting Review) $(setting Merge)" "thorough me"; again
  another_home; installed "$old"; mkdir -p "$HOME/.claude/my" "$HOME/.config/my" "$new"
  echo '- Review: thorough' >"$HOME/.claude/my/s.md"; echo '- Review: none' >"$HOME/.config/my/s.md"
  ln -s ../my/s.md "$old/settings.md"; ln -s ../my/s.md "$new/settings.md"
  passes "$root/install.sh"; in_place; has "both had settings.md"; equals "$(setting Review)" none
  equals "$(cat "$old.before-heel/settings.md")" "- Review: thorough"
}
a_relative_link_inside_projects_takes_its_place() {
  local link
  for link in ../../../dots/heel/projects ../../dots/heel/projects; do
    another_home; own_repos; installed "$old"; mkdir "$old/projects"; ln -s "$link" "$old/projects/projects"
    passes "$root/install.sh"; in_place; [[ $new/projects -ef $HOME/dots/heel/projects ]] || fail "$link leads elsewhere"
    equals "$(setting Merge)" me; again
  done
}

# Such as on a disk that isn't connected, or in a repo that isn't cloned yet.
nothing_takes_the_place_of_a_folder_that_is_not_there_now() {
  places; ln -s "$HOME/disk/all" "$old"
  exits 1 "$root/install.sh"; has "is a link to $HOME/disk/all, and that isn't there"
  exits 1 "$root/bin/move.sh" --dry-run; exits 1 "$root/skills/heel-settings/settings.sh" --project app set Merge me
  leads_to "$old" "$HOME/disk/all"; no_file "$new"; no_file "$HOME/disk"
  before "$HOME/disk/all"; passes "$root/install.sh"; leads_to "$new" "$HOME/disk/all"; equals "$(setting Merge)" me
  mv "$HOME/disk" "$T/unplugged"
  exits 1 "$root/install.sh"; has "and that isn't there"; leads_to "$new" "$HOME/disk/all"; no_file "$HOME/disk"
  # In a repo that looks like a home, too.
  local there
  for there in "$HOME/dotfiles/.claude/co-herdr" "$T/disk/dotfiles/.claude/co-herdr" "$T/disk/me/.config/heel"; do
    another_home; ln -s "$there" "$old"
    exits 1 "$root/install.sh"; has "and that isn't there"; leads_to "$old" "$there"; no_file "$new"
    equals "$("$root/bin/installed.sh")" "$old"
  done
}
a_new_place_that_leads_to_the_old_one_stays() {
  places; before "$old"; mkdir "$HOME/.config"; ln -s "$old" "$new"
  passes "$root/install.sh"; leads_to "$new" "$old"; [[ -f $old/settings.md && ! -L $old ]] || fail "the old folder is gone"
  equals "$(setting Review) $(setting Merge)" "thorough me"; again
}
the_state_never_goes_into_its_own_folder() {
  places; before "$old"; export XDG_STATE_HOME="$HOME/.config"
  passes "$root/install.sh"; leads_to "$old" "$new"; [[ -f $new/state/limits.json && ! -L $new/state ]] || fail "the state is elsewhere"
  equals "$(setting Review) $(setting Merge)" "thorough me"; again
}
a_home_with_a_slash_at_its_end_works() { unset XDG_CONFIG_HOME; places; before "$old"; HOME="$HOME/" passes "$root/install.sh"; in_place; kept_all; again; }

# People clear ~/.local/state.
a_state_folder_that_was_deleted_is_made_again() {
  places; before "$old"; passes "$root/install.sh"; mv "$state" "$T/deleted"
  passes "$root/skills/heel-settings/settings.sh" --project app set Review none; equals "$(setting Review)" none
  mv "$state" "$T/again"
  "$new/dashboard/status-line.sh" <<<'{"rate_limits": {"five_hour": {"used_percentage": 5, "resets_at": 9999999999}}}' || fail "the status line failed"
  grep -q 9999999999 "$state/limits.json" || fail "the limits weren't saved"
}
state_written_at_an_old_place_made_anew_is_kept() {
  places; before "$old"; passes "$root/install.sh"
  mv "$old" "$T/gone"; mkdir -p "$old/state"; echo late >"$old/state/app.sweep.log"
  passes "$root/install.sh"; in_place; has "$old.before-heel now"; equals "$(cat "$old.before-heel/state/app.sweep.log")" late
}

# Who reads meanwhile always finds the settings: they lead nowhere empty. Also in the moment when the folder is renamed, for
# whoever goes on by the old path: that reader is fast.
readers_always_find_the_settings() {
  local from round i reader data
  for round in 1 2 3 4 5 6 7 8; do
    another_home; before "$old"
    perl -e 'until (-e "$ARGV[0].stop") { for (1 .. 100) { open(my $file, "<", "$ARGV[0]/projects/app.md") or die } }' "$old" & reader=$!
    passes "$root/bin/move.sh"; : >"$old.stop"
    wait "$reader" || fail "round $round: by the old path the settings were gone for a moment"
  done
  for from in co-herdr herdr-coord; do for round in 1 2 3; do
    another_home; before "$HOME/.claude/$from"
    ( for (( i = 0; i < 40; i++ )); do data=$("$root/bin/installed.sh"); grep -qx -- '- Merge: me' "$data/projects/app.md" || exit 1; done ) & reader=$!
    passes "$root/bin/move.sh"
    wait "$reader" || fail "from $from, round $round: the settings were gone for a moment"
  done; done
}

# Before Heel looks at it again, too: a coordinator may start right after the script.
a_script_with_a_relative_link_can_run_again() {
  places; installed "$old"; mkdir -p "$HOME/.claude/my/projects"
  echo '- Review: thorough' >"$HOME/.claude/my/heel.md"; echo '- Merge: me' >"$HOME/.claude/my/projects/app.md"
  their() { ln -sfn ../my/heel.md "$old/settings.md"; ln -sfn ../my/projects "$old/projects"; }
  their; passes "$root/install.sh"; their
  equals "$(setting Review) $(setting Merge)" "thorough me"; in_place; again
  passes "$root/skills/heel-settings/settings.sh" --project app set Workers 4
  grep -qx -- '- Workers: 4' "$HOME/.claude/my/projects/app.md" || fail "it was written elsewhere"
  # On a new machine, after the install.
  another_home; passes "$root/install.sh"; mkdir -p "$HOME/.claude/my/projects" "$old"; echo '- Review: thorough' >"$HOME/.claude/my/heel.md"
  their; passes "$root/bin/heel" --version; equals "$(setting Review)" thorough; in_place
}
# By a repo that has all of ~/.claude.
a_link_from_another_home_is_ours() {
  places; before "$old"; passes "$root/install.sh"
  mv "$old" "$T/ours"; ln -s /home/nobody-here/.config/heel "$old"
  equals "$(setting Review) $(setting Merge)" "thorough me"
  passes "$root/install.sh"; in_place; kept_all
  another_home; ln -s /home/nobody-here/.config/heel "$old"; passes "$root/install.sh"; in_place
}

# Until now only the newer of the two counted.
what_no_longer_counted_does_not_count_again() {
  places; before "$old"; before "$older"; echo '- Merge: me' >"$older/projects/web.md"
  passes "$root/install.sh" --dry-run; has "would put $older aside"
  passes "$root/install.sh"; in_place; kept_all; has "wasn't in use any more"; again
  equals "$("$root/skills/heel-settings/settings.sh" --project web get Merge)" you
  leads_to "$older" "$new"; [[ -f $older.before-heel/projects/web.md ]] || fail "it's gone"
  # Beside a link to the whole folder.
  another_home; before "$HOME/dots/all"; ln -s "$HOME/dots/all" "$old"; before "$older"; echo '- Merge: me' >"$older/projects/web.md"
  passes "$root/install.sh"; leads_to "$new" "$HOME/dots/all"; leads_to "$older" "$new"; again
  equals "$("$root/skills/heel-settings/settings.sh" --project web get Merge)" you
  # A link of the user's to something else.
  another_home; before "$old"; mkdir "$HOME/else"; ln -s "$HOME/else" "$older"
  passes "$root/install.sh"; in_place; kept_all; leads_to "$older" "$HOME/else"; again
}
# Whoever waits for the lock looks again after it: what it saw before is done by then.
also_with_several_at_once() {
  local round i pids
  for round in 1 2 3; do
    another_home; own_repos; installed "$old"; their_scripts; before "$older"
    pids=()
    for i in 1 2 3; do "$root/bin/move.sh" >"$T/at-once-$i" 2>&1 & pids+=($!); done
    for i in "${pids[@]}"; do wait "$i" || fail "one failed: $(cat "$T"/at-once-*)"; done
    in_place; links_arrived; no_file "$older.before-heel.2"
  done
}
# From before the new name, on a new machine: no install was ever there.
a_script_that_still_says_herdr_coord_arrives() {
  places; own_repos; passes "$root/install.sh"
  mkdir "$older"; ln -s "$HOME/setup/my/heel.md" "$older/settings.md"; ln -s "$HOME/dots/heel/projects" "$older/projects"
  old=$older older="$HOME/.claude/co-herdr"
  passes "$root/install.sh"; in_place; links_arrived; no_file "$older"; again
}
# Beside the one in use: only links of the user's come out of it, whether it was an install or not.
a_leftover_folder_brings_no_settings_back() {
  local name place role settings="$root/skills/heel-settings/settings.sh"
  for name in co-herdr herdr-coord; do for role in with without; do
    another_home; before "$old"; mv "$old/settings.md" "$HOME/set-aside.md"; passes "$root/install.sh"
    place="$HOME/.claude/$name"
    if [[ -L $place ]]; then mv "$place" "$HOME/link-of-before"; fi
    if [[ $role == with ]]; then installed "$place"; fi
    mkdir -p "$place/projects" "$HOME/mine"; echo "- Merge: me" >"$place/projects/zed.md"
    echo "- Review: none" >"$HOME/mine/s.md"; ln -s "$HOME/mine/s.md" "$place/settings.md"
    equals "$("$settings" --project zed get Merge)" you
    passes "$root/install.sh"; in_place
    has "doesn't count: projects/zed.md. It's $place.before-heel now"; has "moved    your link $place/settings.md"
    equals "$("$settings" --project zed get Merge) $(setting Merge) $(setting Review)" "you me none"
    equals "$(cat "$place.before-heel/projects/zed.md")" "- Merge: me"; no_file "$new/projects/zed.md"; leads_to "$place" "$new"
    again
  done; done
  # With the whole folder in a repo of the user's, nothing is written there.
  another_home; before "$HOME/dots/all"; ln -s "$HOME/dots/all" "$old"; passes "$root/install.sh"
  local repo; repo=$(listing "$HOME/dots")
  mkdir -p "$older/projects"; ln -s "$HOME/mine" "$older/projects/notes"; echo "- Merge: me" >"$older/projects/zed.md"
  passes "$root/install.sh"; has "projects/zed.md"; equals "$(listing "$HOME/dots")" "$repo"
}
a_claude_folder_that_cant_be_written_is_named_at_once() {
  places; before "$old"; chmod 555 "$HOME/.claude"
  if [[ -w $HOME/.claude ]]; then chmod 755 "$HOME/.claude"; return; fi  # root writes anywhere
  local from=$SECONDS
  exits 1 "$root/bin/move.sh"; chmod 755 "$HOME/.claude"
  has "can't write in $HOME/.claude"; lacks "another install"; (( SECONDS - from < 20 )) || fail "it took $((SECONDS - from)) s"
  passes "$root/install.sh"; in_place; kept_all
}
a_working_link_wins_over_a_dead_one() {
  places; own_repos; installed "$old"; their_scripts; passes "$root/install.sh"
  ln -sfn "$HOME/moved-away/heel.md" "$new/settings.md"; ln -sfn "$HOME/moved-away/projects" "$new/projects"
  mv "$old" "$T/gone"; their_scripts
  passes "$root/install.sh"; has "which isn't there"; in_place; links_arrived; again
}
files_of_finder_keep_no_link_from_its_place() {
  places; own_repos; installed "$old"; mkdir "$old/projects"; echo x >"$old/projects/.DS_Store"; their_scripts
  passes "$root/install.sh"; in_place; links_arrived; again
}
# The copy that is made first, of a run that was stopped: projects/ became a link since, or is none any more.
a_stopped_copy_never_leads_into_a_repo() {
  local half
  places; own_repos; before "$old"; half="$old/backup/before-move.new-copy"
  mkdir -p "$half"; ln -s "$HOME/dots/heel/projects" "$half/projects"; echo '- Merge: me' >"$old/projects/new.md"
  passes "$root/install.sh"; in_place; kept_all; equals "$(listing "$HOME/setup"; listing "$HOME/dots")" "$repos"
  another_home; own_repos; installed "$old"; mkdir -p "$old/backup/before-move.new-copy/projects"; their_scripts
  passes "$root/install.sh"; in_place; links_arrived
}
# As when it's a volume of its own, in a container.
an_old_folder_that_cant_be_renamed_stays_in_use() {
  places; before "$old"; mkdir -p "$new"; echo x >"$new/x"
  # shellcheck disable=SC2016  # for the scripts it writes
  stand_in "$T/fixed" perl '[[ $* != *.before-heel* ]] || exit 1'
  PATH="$T/fixed:$PATH" passes "$root/install.sh"; has "couldn't be renamed"
  equals "$("$root/bin/installed.sh")" "$old"; equals "$(setting Review) $(setting Merge)" "thorough me"
  passes "$root/skills/heel-settings/settings.sh" --project app set Workers 7
  passes "$root/install.sh"; in_place; kept_all; equals "$(setting Workers)" 7; again
}

# What only a kill right between two calls of the system leaves: test-move-stopped.sh can't stop it there.
one_stopped_while_the_two_trade_places_goes_on() {
  places; before "$old"; mkdir -p "${new%/*}" "${state%/*}"; ln -s "$new" "$new"; ln -s "$new" "$old.probe"
  equals "$("$root/bin/installed.sh")" "$old"; passes "$root/install.sh"; in_place; kept_all; again
  another_home; before "$old"; passes "$root/install.sh"; rm "$new/state"; mv "$state" "$new/state"; ln -s "$state" "$state"
  passes "$root/install.sh"; in_place; kept_all; again
  # The same without it: the link isn't there yet.
  another_home; before "$old"; passes "$root/install.sh"; rm "$old"; ln -s "$new" "$old.probe"
  passes "$root/install.sh"; in_place; kept_all; again
  # One that was put aside: the link is there by the name that it was to get.
  another_home; before "$old"; before "$older"; ln -s "$new" "$older.before-heel"; ln -s "$new" "$older.probe"
  passes "$root/install.sh"; in_place; kept_all; again
  [[ -f $older.before-heel/settings.md && ! -L $older.before-heel ]] || fail "the link kept its name"; no_file "$older.before-heel.2"
}
# A system can refuse the call by which the two trade places, kill who asks for it, before it or after, or say yes and do
# nothing. Then it goes another way at once, and the user sees nothing of it.
it_moves_where_the_two_cant_trade_places() {
  local what
  # shellcheck disable=SC2016  # perl's
  for what in 'return -1' 'kill "KILL", $$; sleep 1' 'kill "SYS", $$; sleep 1' 'return 0' 'syscall($_[0], $_[1], $_[2], $_[3], $_[4], $_[5]); kill "KILL", $$; sleep 1'; do
    in_trouble "$what"; rm -f "$T/troubled"
    another_home; before "$old"; before "$older"
    passes "$root/bin/move.sh"; equals "$out" "moved    $old to $new
note     $older wasn't in use any more, so what is in it doesn't count. It's $older.before-heel now
moved    $new/state to $state"
    [[ -e $T/troubled ]] || fail "it never came to that call"
    in_place; kept_all; leads_to "$older" "$new"; [[ -f $older.before-heel/settings.md ]] || fail "what was put aside is gone"; again "$root/bin/move.sh"
    # What such a run of an older version left: it believed the answer.
    another_home; before "$old"; mkdir -p "${new%/*}"; ln -s "$new" "$new"
    passes "$root/bin/move.sh"; lacks "couldn't"; in_place; kept_all; again "$root/bin/move.sh"
  done
  # Someone makes a new folder at the old place in the same moment.
  # shellcheck disable=SC2016  # perl's
  in_trouble 'syscall($_[0], $_[1], $_[2], $_[3], $_[4], $_[5]); if (!-e "$ENV{MADE}") { unlink($_[2]); mkdir($_[2]); mkdir($ENV{MADE}); } return -1'
  another_home; before "$old"; MADE="$T/made" passes "$root/bin/move.sh"; [[ -d $T/made ]] || fail "nobody made one"
  lacks "couldn't"; in_place; kept_all; no_file "$old.before-heel"; again "$root/bin/move.sh"
}
# The same for all that perl is asked for: it says yes and does nothing, or does it and is killed.
no_answer_of_perl_counts() {
  local from=$PATH how
  places
  # shellcheck disable=SC2016  # for the script it writes
  for how in 'exit 0' '"$real" "$@"; kill -9 $$'; do
    PATH=$from; stand_in "$T/answers" perl "$how"; PATH="$T/answers:$from"
    another_home; before "$old"; rm "$old/settings.md"; printf -- '- Review: thorough\n' >"$HOME/.claude/heel.md"; ln -s ../heel.md "$old/settings.md"
    passes "$root/bin/move.sh"; lacks "couldn't"; lacks Killed; in_place; kept_all; again "$root/bin/move.sh"
    another_home; before "$HOME/dots/all"; ln -s ../dots/all "$old"
    passes "$root/bin/move.sh"; lacks "couldn't"; leads_to "$new" "$HOME/dots/all"; leads_to "$old" "$new"
    equals "$(setting Review) $(setting Merge)" "thorough me"; again "$root/bin/move.sh"
  done
}
several_at_once_move_it_once() {
  places; before "$old"; ln -s 999999 "$old.moving"; ln -s 999999 "$old/state/settings.lock"  # of one that was killed
  local i pids=()
  for i in 1 2 3 4; do "$root/bin/move.sh" >"$T/out-$i" 2>&1 & pids+=($!); done
  for i in "${pids[@]}"; do wait "$i" || fail "one failed: $(cat "$T"/out-*)"; done
  equals "$(cat "$T"/out-* | grep -c "^moved    $old to $new")" 1
  passes "$root/install.sh"; in_place; kept_all; again
}

# What an older version does at the old path all the while: a log that stays open, one made anew, and settings.
sessions_that_write_meanwhile_lose_nothing() {
  local i round open made
  for round in 1 2 3 4 5; do
    another_home; before "$old"
    ( exec >>"$old/state/open.log"; for (( i = 0; i < 300; i++ )); do echo "$i"; sleep 0.002; done ) & open=$!
    # It can find the folder gone for a moment, right before the link is there.
    ( for (( i = 0; i < 150; i++ )); do until { mkdir -p "$old/state" && echo "$i" >"$old/state/made-$i"; } 2>/dev/null; do :; done; done ) & made=$!
    for i in 1 2 3; do
      "$root/skills/heel-settings/settings.sh" --project "p$i" set Merge me >/dev/null || fail "settings.sh failed"
      "$root/skills/heel-settings/settings.sh" --project app set Workers "$i" >/dev/null || fail "settings.sh failed"
    done &
    local set=$!
    passes "$root/bin/move.sh"
    wait "$open" "$made"; wait "$set" || fail "the settings weren't written"
    passes "$root/bin/move.sh"; in_place; kept_all; equals "$(setting Workers)" 3
    equals "$(wc -l <"$state/open.log" | tr -d ' ')" 300
    for (( i = 0; i < 150; i++ )); do [[ $(cat "$state/made-$i" 2>/dev/null) == "$i" ]] || fail "round $round: made-$i is gone"; done
    for i in 1 2 3; do grep -qx -- '- Merge: me' "$new/projects/p$i.md" || fail "round $round: p$i is gone"; done
  done
}

also_when_it_is_copied_to_another_disk() {
  places; before "$old"; another_disk
  local i made
  ( for (( i = 0; i < 300; i++ )); do until { mkdir -p "$old/state" && echo "$i" >"$old/state/made-$i"; } 2>/dev/null; do :; done; done ) & made=$!
  passes "$root/bin/move.sh"; wait "$made"; passes "$root/bin/move.sh"; in_place; kept_all
  for (( i = 0; i < 300; i++ )); do [[ $(cat "$state/made-$i" 2>/dev/null) == "$i" ]] || fail "made-$i is gone"; done
}

one_that_cant_be_moved_works_where_it_is() {
  places; before "$old"; mkdir "$HOME/.config"; chmod 555 "$HOME/.config"
  if [[ -w $HOME/.config ]]; then return; fi  # root writes anywhere
  passes "$root/install.sh"; chmod 755 "$HOME/.config"
  has "so your settings stay where they are for now"; no_file "$new"; equals "$(setting Review) $(setting Merge)" "thorough me"
  passes "$root/install.sh"; in_place; kept_all
}

never_a_folder_outside_the_one_of_the_tests() {
  places; mkdir -p "$T/real" "$T/only"
  export HEEL_ONLY_IN="$T/only"
  exits 1 "$root/bin/installed.sh"; has "is outside $T/only"
  exits 1 "$root/install.sh"; exits 1 "$root/bin/move.sh"; no_file "$new"; no_file "$old"
  export HOME="$T/only" XDG_CONFIG_HOME="$T/real"
  exits 1 "$root/install.sh"; equals "$(ls -A "$T/real")" ""
}

it_renames_and_removes_nothing_but_its_own() {
  places; before "$old"
  local path code; code=$(sed -n '/^# ours </,/^# --- Locks/p' "$root/bin/move.sh")
  mkdir -p "$new"; echo mine >"$HOME/mine"
  # try <command>: with the functions of move.sh, and the places as they are here.
  try() { bash -c 'set -euo pipefail; source "$1/bin/installed.sh"; stay() { echo "$*" >&2; exit 1; }; there() { [[ -e $1 || -L $1 ]]; }; is_folder() { [[ -d $1 && ! -L $1 ]]; }
    eval "$2"; "${@:3}"' _ "$root" "$code" "$@"; }
  for path in "" / "$HOME" "$HOME/" "$HOME/mine" "$HOME/.claude" "$HOME/.config" "$old/../../mine" "$old/" .claude/co-herdr "$old-mine"; do
    exits 1 try remove "$path"; exits 1 try remove_empty "$path"; exits 1 try rename "$path" "$old/new"; exits 1 try rename "$old/settings.md" "$path"
    exits 1 try swap "$path" "$old/new" "$new"; exits 1 try swap "$old/projects" "$path" "$new"
  done
  exits 1 try remove "$old/projects"; exits 1 try remove_empty "$old/projects"; exits 1 try rename "$old/settings.md" "$old/projects"
  equals "$(cat "$HOME/mine")" mine; kept_before
  ! grep -nE '(^|[^a-z_])(rm|rmdir|mv) ' "$root/bin/move.sh" | grep -vE '^[0-9]+:(#|(remove|remove_empty|rename)\(\) )' || fail "one goes round the check"
  HOME="" exits 1 "$root/bin/move.sh"; has "HOME is no full path"
}
kept_before() { [[ -f $old/settings.md && -f $old/projects/app.md && -f $old/projects/notes/app.md ]] || fail "something is gone"; }

the_panes_and_the_status_line_use_the_new_place() {
  places; before "$old"; passes "$root/install.sh"
  local limits='{"rate_limits": {"five_hour": {"used_percentage": 5, "resets_at": 9999999999}}}'
  # shellcheck disable=SC2088  # it prints a ~, for the shell Claude Code runs it in
  equals "$("$new/dashboard/status-line.sh" --settings "$T" | jq -r .statusLine.command)" "~/.config/heel/dashboard/status-line.sh"
  "$old/dashboard/status-line.sh" <<<"$limits" || fail "the status line of an open session failed"
  grep -q 9999999999 "$state/limits.json" || fail "the limits went elsewhere"
  passes "$root/bin/heel" usage --once; has "5%"
}

checks a_plain_install_moves \
  one_from_before_the_new_name_moves \
  one_that_was_moved_to_the_new_name_moves \
  a_new_machine_starts_at_the_new_place \
  links_into_repos_arrive_as_links \
  their_scripts_run_before_heel_on_a_new_machine \
  their_scripts_run_after_heel_on_a_new_machine \
  a_link_that_ended_up_inside_projects_takes_its_place \
  but_not_over_settings_of_its_own \
  a_script_that_starts_the_old_folder_anew_makes_no_second_set \
  the_whole_folder_as_a_link_moves_as_one \
  a_relative_link_still_leads_there \
  both_places_are_joined_and_nothing_is_lost \
  xdg_config_home_counts_once \
  also_on_a_new_machine \
  on_another_disk_it_is_copied \
  without_perl_it_moves_too \
  a_link_to_beside_the_old_folder_still_leads_there \
  a_relative_link_inside_projects_takes_its_place \
  nothing_takes_the_place_of_a_folder_that_is_not_there_now \
  a_new_place_that_leads_to_the_old_one_stays \
  the_state_never_goes_into_its_own_folder \
  a_home_with_a_slash_at_its_end_works \
  a_state_folder_that_was_deleted_is_made_again \
  state_written_at_an_old_place_made_anew_is_kept \
  a_leftover_folder_brings_no_settings_back \
  a_claude_folder_that_cant_be_written_is_named_at_once \
  readers_always_find_the_settings \
  a_script_with_a_relative_link_can_run_again \
  a_link_from_another_home_is_ours \
  what_no_longer_counted_does_not_count_again \
  also_with_several_at_once \
  a_script_that_still_says_herdr_coord_arrives \
  a_working_link_wins_over_a_dead_one \
  files_of_finder_keep_no_link_from_its_place \
  a_stopped_copy_never_leads_into_a_repo \
  an_old_folder_that_cant_be_renamed_stays_in_use \
  one_stopped_while_the_two_trade_places_goes_on \
  it_moves_where_the_two_cant_trade_places \
  no_answer_of_perl_counts \
  several_at_once_move_it_once \
  sessions_that_write_meanwhile_lose_nothing \
  also_when_it_is_copied_to_another_disk \
  one_that_cant_be_moved_works_where_it_is \
  never_a_folder_outside_the_one_of_the_tests \
  it_renames_and_removes_nothing_but_its_own \
  the_panes_and_the_status_line_use_the_new_place
finish
