#!/usr/bin/env bash
# bin/move.sh, killed at every step where it has to copy: to another disk, or into a folder that is there already.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/moving.sh
source "$(dirname "$0")/moving.sh"
setting() { quick_setting "$@"; }

here_before() { before "$old"; }
here_joined() { before "$old"; mkdir -p "$new/projects"; }

# In two halves each, side by side, as they take the most steps.
to_another_disk_stopped_at_an_odd_step() { another_disk; stopped_anywhere here_before all_there 1 2 change; }
to_another_disk_stopped_at_an_even_step() { another_disk; stopped_anywhere here_before all_there 2 2 change; }
joined_stopped_at_an_odd_step() { stopped_anywhere here_joined all_there 1 2 change; }
joined_stopped_at_an_even_step() { stopped_anywhere here_joined all_there 2 2 change; }

checks to_another_disk_stopped_at_an_odd_step to_another_disk_stopped_at_an_even_step \
  joined_stopped_at_an_odd_step joined_stopped_at_an_even_step
finish
