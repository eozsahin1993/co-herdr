#!/usr/bin/env bash
# Install Heel, from nothing to the command heel:
#
#   curl -fsSL https://raw.githubusercontent.com/eozsahin1993/herdr-heel/main/get.sh | bash
#
# It looks at what is there, says what it's going to do, and asks once, in the terminal, before it
# changes anything. Then, only where it's missing:
#   - Claude Code, with its own installer
#   - herdr, gh, git and jq: with Homebrew, or else from where each is published
#   - Heel itself, its latest release, in ~/.local/share/heel, linked in by its install.sh
#   - herdr's hook in Claude Code's settings, by herdr itself
#   - "onboarding = false" in herdr's config, if it has none: its welcome would cover the coordinator
#   - ~/.local/bin on the PATH, with a line in your shell's own file
#   - Heel as a plugin in herdr, from its own folder. And a key for it, if you say yes to that too
# What is there is used as it is, and never upgraded. So running it again only does what is left, as
# after it was stopped halfway. It never uses sudo, and sends nothing but the requests for the downloads:
# what it runs is told not to report anything either.
#
#   ... | bash -s -- --yes        don't ask: needed where there is no terminal, as in CI
#   ... | bash -s -- --dry-run    only say what it would do
#   ... | bash -s -- --main       Heel's main instead of its latest release, for work on it
#   <folder>/get.sh --here        the Heel this file is in, as it is, instead of getting one: for
#                                 what brings its own, such as a herdr plugin. With --yes too, it asks nothing
#   <folder>/get.sh --plugin      what `herdr plugin install` runs, which has asked the user already. So it
#                                 only asks if it needs more than Heel itself, and gets the latest Heel
#                                 if there is one. Everything ends up where it does without herdr
#
# All of that is done by Heel's program (dashboard/src/get/). This only gets it, into a folder for temporary files, and
# checks its checksum. The same steps by hand are in docs/install.md.
# All of it is in functions, and the last line starts them: a download that breaks off runs nothing.

if [ -z "${BASH_VERSION:-}" ]; then echo "Heel: this needs bash. Pipe it into bash, not sh" >&2; exit 1; fi
set -uo pipefail

from=${HEEL_PANES_URL:-https://github.com/eozsahin1993/herdr-heel/releases/download}  # another one for the tests

# stop <why, and what to do>...: a line each.
stop() { printf '\n' >&2; printf '%s\n' "$@" >&2; exit 1; }
has_terminal() { { : </dev/tty; } 2>/dev/null; }
# get <file there> <name here>
get() { curl -fsSL --retry 2 --connect-timeout 10 --max-time 300 -o "$temp/$2" "$from/$1" 2>/dev/null; }

# that_of <folder>: the program of the Heel in there, in $program.
that_of() {
  [[ -n $1 && -r $1/dashboard/binary.sh ]] || return 1
  # shellcheck source=dashboard/binary.sh
  source "$1/dashboard/binary.sh"
  [[ -x $program ]] || "$1/dashboard/fetch.sh" >/dev/null 2>&1
  [[ -x $program ]]
}
# installed: that of the Heel that is here already. With everything there, nothing of this needs a network.
installed() {
  local command
  command=$(readlink "$HOME/.local/bin/heel") && that_of "${command%/bin/heel}" && "$program" get >/dev/null 2>&1
}
# newest: that of main, as CI publishes it (.github/workflows/panes.yml). panes-newest says which one that is.
newest() {
  local key want got name=heel-$system-$machine
  # For a moment it isn't there, while CI puts a new one in its place.
  get panes-newest/key key || { [[ $? -eq 22 ]] && sleep 3 && get panes-newest/key key; } || return 1
  key=$(cat "$temp/key") && get "panes-$key/SHA256SUMS" sums && get "panes-$key/$name" heel || return 1
  want=$(awk -v name="$name" '$2 == name { print $1 }' "$temp/sums")
  got=$({ sha256sum "$temp/heel" 2>/dev/null || shasum -a 256 "$temp/heel"; } | awk '{ print $1 }')
  [[ ${#want} -eq 64 && $got == "$want" ]] || stop "What came from GitHub is broken, so nothing was changed." "Run the same command again."
  program=$temp/heel
  chmod 755 "$program"
}

main() {
  local mine="" program="" system machine word knows
  temp=""
  system=$(uname -s) machine=$(uname -m)
  case $system in Darwin) system=macos ;; Linux) system=linux ;; *) stop "Heel runs on a Mac or Linux, not on $system. On Windows, use WSL." ;; esac
  case $machine in arm64|aarch64) machine=arm64 ;; x86_64|amd64) machine=x86_64 ;; *) stop "Heel runs on ARM and x86-64, not on $machine." ;; esac
  [[ $(id -u) -ne 0 || -z ${SUDO_USER:-} ]] || stop "Run this without sudo: it installs into your own home folder, and needs no more."
  command -v curl >/dev/null || stop "curl is missing, and everything here is downloaded with it. Nothing was changed." "Install it, then run this again."
  # herdr keeps what a plugin's install prints to itself, unless it fails. Without a terminal, it only does what needs no yes.
  for word in "$@"; do if [[ $word == --plugin ]] && has_terminal; then exec </dev/tty >/dev/tty 2>&1; fi; done
  if [[ -f ${BASH_SOURCE[0]:-} ]]; then mine=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd); fi
  [[ -r $mine/dashboard/binary.sh ]] || mine=""

  temp=$(mktemp -d) || stop "Couldn't make a temporary folder, so nothing was changed."
  trap 'rm -rf "$temp"' EXIT
  trap 'printf "\nStopped. Nothing was changed.\n" >&2; exit 130' INT TERM HUP
  that_of "$mine" || newest || installed || stop "Can't reach GitHub, so nothing was changed. Are you online?" "Then run the same command again."
  "$program" get >/dev/null 2>&1; knows=$?
  # Some systems run nothing in the folder for temporary files.
  if [[ $knows -eq 126 && $program == "$temp/heel" ]]; then
    word=$(mktemp -d "$HOME/.heel-get.XXXXXX") || stop "Couldn't make a temporary folder in $HOME, so nothing was changed."
    mv "$program" "$word/" && chmod 755 "$word/heel" && rm -rf "$temp"
    temp=$word program=$word/heel
    "$program" get >/dev/null 2>&1; knows=$?
  fi
  # One from before this file is published for some minutes after it: it doesn't know the word yet.
  case $knows in
    0) ;;
    126 | 127) stop "Heel's program doesn't run on this system, so nothing was changed." ;;
    *) stop "Heel's installer is being renewed right now, so nothing was changed." "Run the same command again in ten minutes." ;;
  esac
  trap : INT TERM HUP  # from here on it says itself how it was stopped
  # Its answers come from the terminal, as this file itself comes through the pipe.
  if has_terminal; then "$program" get "$temp" "$mine" "$@" </dev/tty; else "$program" get "$temp" "$mine" "$@" </dev/null; fi
  exit
}

# In braces, as bash runs those only once it has read the last one.
{ main "$@"; }
