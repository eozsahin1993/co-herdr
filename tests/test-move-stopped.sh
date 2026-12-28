#!/usr/bin/env bash
# bin/move.sh, killed at every step it takes: nothing is lost, and the next run ends up at the same.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"
# shellcheck source=tests/moving.sh
source "$(dirname "$0")/moving.sh"

# Straight from the files, as settings.sh would take most of the time here.
setting() { local data; data=$("$root/bin/installed.sh"); sed -n "s/^- $1: //p" "$data/projects/app.md" "$data/settings.md" | head -n 1; }
links_there() {
  leads_to "$new/settings.md" "$HOME/setup/my/co-herdr.md"; leads_to "$new/projects" "$HOME/dots/co-herdr/projects"
  equals "$(listing "$HOME/setup"; listing "$HOME/dots")" "$repos"
}

# Killed right before each step in turn, the next install ends up at the same.
stopped_at() { # <the user's setup> <n>
  another_home; "$1"; echo 0 >"$T/steps"
  { STOP_AT=$2 PATH="$T/stops:$PATH" "$root/bin/move.sh"; } >/dev/null 2>&1
}
stops() {
  local tool
  mkdir "$T/stops"
  for tool in perl mv ln cp rm rmdir mkdir; do
    cat >"$T/stops/$tool" <<TOOL
#!/bin/bash
n=\$((\$(cat "$T/steps") + 1)); echo \$n >"$T/steps"
[[ \$n != "\$STOP_AT" ]] || { kill -9 \$PPID; exit 1; }
exec $(command -v "$tool") "\$@"
TOOL
    chmod +x "$T/stops/$tool"
  done
}
# stopped_anywhere <the user's setup> <what has to be there after it> [<first step> <every how many>]
stopped_anywhere() {
  local n
  stops
  for (( n = ${3:-1}; n < 200; n += ${4:-1} )); do
    if stopped_at "$1" "$n"; then break; fi
    equals "$(setting Review) $(setting Merge)" "thorough me"  # also before the next install
    passes "$root/bin/move.sh"; in_place; "$2"; again "$root/bin/move.sh"
  done
  (( n > 5 && n < 200 )) || fail "it was stopped $n times"
  echo "      stopped up to step $((n - ${4:-1}))"
}
here_before() { before "$old"; }
here_joined() { before "$old"; mkdir -p "$new/projects"; }
here_linked() { own_repos; installed "$old"; their_scripts; }
# A relative link, to a place from where it would lead elsewhere.
here_relative() {
  export XDG_CONFIG_HOME="$HOME/deep/er/config"; new="$XDG_CONFIG_HOME/co-herdr"
  own_repos; installed "$old"
  ln -s ../../setup/my/co-herdr.md "$old/settings.md"; ln -s ../../dots/co-herdr/projects "$old/projects"
}
leads_there() { [[ -L $new/settings.md && $new/settings.md -ef $HOME/setup/my/co-herdr.md && $new/projects -ef $HOME/dots/co-herdr/projects ]] || fail "a link leads elsewhere"; }
stopped_halfway_the_next_one_goes_on() { places; stopped_anywhere here_before kept_all; }
# In two halves, side by side, as it takes the most steps.
stopped_while_joining_at_an_odd_step() { places; stopped_anywhere here_joined kept_all 1 2; }
stopped_while_joining_at_an_even_step() { places; stopped_anywhere here_joined kept_all 2 2; }
stopped_halfway_links_arrive_too() { places; stopped_anywhere here_linked links_there; }
stopped_halfway_relative_links_lead_there_too() { places; stopped_anywhere here_relative leads_there; }

checks stopped_while_joining_at_an_odd_step stopped_while_joining_at_an_even_step stopped_halfway_the_next_one_goes_on \
  stopped_halfway_links_arrive_too stopped_halfway_relative_links_lead_there_too
finish
