#!/usr/bin/env bash
# bin/move.sh, killed at every step it takes: nothing is lost, and the next run ends up at the same.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/moving.sh
source "$(dirname "$0")/moving.sh"
setting() { quick_setting "$@"; }

here_before() { before "$old"; }
here_older() { before "$older"; }
here_linked() { own_repos; installed "$old"; their_scripts; }
# Relative links, to a place from where they would lead elsewhere.
here_relative() {
  own_repos; installed "$old"
  mkdir "$HOME/.claude/my"; printf -- '- Review: thorough\n' >"$HOME/.claude/my/co-herdr.md"
  ln -s ../my/co-herdr.md "$old/settings.md"; ln -s ../../dots/co-herdr/projects "$old/projects"
}
leads_there() { in_place; equals "$(setting Review) $(setting Merge)" "thorough me"; }
here_whole() { before "$HOME/dots/all"; ln -s "$HOME/dots/all" "$old"; }
whole_there() {
  [[ -L $old && -L $new && $old -ef $HOME/dots/all && $new -ef $HOME/dots/all ]] || fail "a link leads elsewhere"
  equals "$(setting Review) $(setting Merge)" "thorough me"
}
here_inside() { own_repos; installed "$old"; mkdir "$old/projects"; their_scripts; }
# The link inside doesn't count until it has taken its place, which is what this is about: only the end is looked at.
inside_there() { links_there; no_file "$new/projects.before-co-herdr"; }

stopped_halfway_the_next_one_goes_on() { stopped_anywhere here_before all_there; }
from_the_oldest_place_too() { stopped_anywhere here_older all_there 1 1 change; }
links_arrive_too() { stopped_anywhere here_linked links_there; }
relative_links_lead_there_too() { stopped_anywhere here_relative leads_there; }
the_whole_folder_as_a_link_too() { stopped_anywhere here_whole whole_there; }
without_perl_a_link_inside_projects_too() { without_perl; early=no stopped_anywhere here_inside inside_there; }

checks stopped_halfway_the_next_one_goes_on from_the_oldest_place_too links_arrive_too relative_links_lead_there_too \
  the_whole_folder_as_a_link_too without_perl_a_link_inside_projects_too
finish
