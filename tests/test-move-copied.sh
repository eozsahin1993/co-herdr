#!/usr/bin/env bash
# bin/move.sh, killed at every step where it has to copy: to another disk, or into a folder that is there already.
# Slow, and about one script. On a branch, CI runs it only when that has changed (tests/touched.py): bin/move.sh with dashboard/src/setting*.rs dashboard/src/main.rs
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/moving.sh
source "$(dirname "$0")/moving.sh"
setting() { quick_setting "$@"; }

here_before() { before "$old"; }
here_joined() { before "$old"; mkdir -p "$new/projects"; }

# The user's scripts were there first, and so was the new folder. Without a role, only the old folder's own place says
# which of the two is in use.
here_links_joined() { own_repos; their_scripts; mkdir -p "$new/state"; }
links_joined() { links_only; no_file "$new.copied"; no_file "$old.before-co-herdr"; }

# In two halves each, side by side, as they take the most steps.
to_another_disk_stopped_at_an_odd_step() { another_disk; stopped_anywhere here_before all_there 1 2 change; }
to_another_disk_stopped_at_an_even_step() { another_disk; stopped_anywhere here_before all_there 2 2 change; }
joined_stopped_at_an_odd_step() { stopped_anywhere here_joined all_there 1 2 change; }
joined_stopped_at_an_even_step() { stopped_anywhere here_joined all_there 2 2 change; }

links_joined_stopped_at_any_step() { stopped_anywhere here_links_joined links_joined; }

checks to_another_disk_stopped_at_an_odd_step to_another_disk_stopped_at_an_even_step \
  joined_stopped_at_an_odd_step joined_stopped_at_an_even_step links_joined_stopped_at_any_step
finish
