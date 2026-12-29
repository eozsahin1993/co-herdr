#!/usr/bin/env bash
# bin/move.sh, killed at every step it takes: nothing is lost, and the next run ends up at the same.
# Slow, and about one script. On a branch, CI runs it only when that has changed (tests/touched.py): bin/move.sh with dashboard/src/settings/*.rs dashboard/src/main.rs
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/moving.sh
source "$(dirname "$0")/moving.sh"
setting() { quick_setting "$@"; }

here_before() { before "$old"; }
here_older() { old=$older older="$HOME/.claude/co-herdr"; before "$old"; }
here_linked() { own_repos; installed "$old"; their_scripts; }
# Relative links, to a place from where they would lead elsewhere.
here_relative() {
  own_repos; installed "$old"
  mkdir "$HOME/.claude/my"; printf -- '- Review: thorough\n' >"$HOME/.claude/my/heel.md"
  ln -s ../my/heel.md "$old/settings.md"; ln -s ../../dots/heel/projects "$old/projects"
}
leads_there() { in_place; equals "$(setting Review) $(setting Merge)" "thorough me"; }
here_whole() { before "$HOME/dots/all"; ln -s "$HOME/dots/all" "$old"; }
whole_there() {
  [[ -L $old && -L $new && $old -ef $HOME/dots/all && $new -ef $HOME/dots/all ]] || fail "a link leads elsewhere"
  equals "$(setting Review) $(setting Merge)" "thorough me"
}
here_inside() { own_repos; installed "$old"; mkdir "$old/projects"; their_scripts; }
# The link inside doesn't count until it has taken its place, which is what this is about: only the end is looked at.
inside_there() { links_there; no_file "$new/projects.before-heel"; }

here_leftover() {
  before "$new"; mkdir -p "$old/projects" "$HOME/mine"; echo "- Merge: me" >"$old/projects/zed.md"
  echo "- Review: none" >"$HOME/mine/web.md"; ln -s "$HOME/mine/web.md" "$old/projects/web.md"
}
leftover_there() {
  leads_there; leads_to "$new/projects/web.md" "$HOME/mine/web.md"
  equals "$("$root/skills/heel-settings/settings.sh" --project zed get Merge)" you
  [[ -f $old.before-heel/projects/zed.md ]] || fail "what was put aside is gone"
}

stopped_halfway_the_next_one_goes_on() { stopped_anywhere here_before all_there; }
from_the_oldest_place_too() { stopped_anywhere here_older all_there 1 1 change; }
links_arrive_too() { stopped_anywhere here_linked links_there; }
relative_links_lead_there_too() { stopped_anywhere here_relative leads_there; }
# The one with the fewest steps, so it's this one that waits as in real use.
the_whole_folder_as_a_link_too() { pause=real stopped_anywhere here_whole whole_there; }
without_perl_a_link_inside_projects_too() { without_perl; early=no stopped_anywhere here_inside inside_there; }
# shellcheck disable=SC2016  # perl's
where_the_two_cant_trade_places_too() { in_trouble 'kill "KILL", $$; sleep 1'; stopped_anywhere here_before all_there; }
a_leftover_folder_too() { stopped_anywhere here_leftover leftover_there; }

checks stopped_halfway_the_next_one_goes_on from_the_oldest_place_too links_arrive_too relative_links_lead_there_too \
  the_whole_folder_as_a_link_too without_perl_a_link_inside_projects_too \
  where_the_two_cant_trade_places_too a_leftover_folder_too
finish
