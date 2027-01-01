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
# get <file there> <name here>. It ends with 22 if there is no such file: 37 is what curl says of one in a folder. For any other
# error of the server's, that is in $refused.
get() {
  local status=0
  refused=$(curl -fsSL --retry 2 --connect-timeout 10 --max-time 300 -w '%{http_code}' -o "$temp/$2" "$from/$1" 2>/dev/null) || status=$?
  [[ $status -ne 22 || $refused == 404 ]] || return 1
  refused=""
  [[ $status -ne 37 ]] || status=22
  return "$status"
}
# has_git: a Mac has a stand-in for it, which opens a window of Apple's.
has_git() {
  local git tools; git=$(command -v git) || return 1
  [[ $system != macos || $git != /usr/bin/git ]] || { tools=$(xcode-select -p 2>/dev/null) && [[ -n $tools && -x $tools/usr/bin/git ]]; }
}

# program_of <folder>: which program belongs to the Heel in there, in $program_key and $program. It may not be there.
program_of() {
  has_git && [[ -n $1 && -r $1/dashboard/binary.sh ]] || return 1
  # shellcheck source=dashboard/binary.sh
  source "$1/dashboard/binary.sh" && [[ -n $program_key ]]
}
# download <key>: that program, as CI publishes it (.github/workflows/panes.yml), into $temp.
download() {
  local want got name=heel-$system-$machine
  [[ $1 =~ ^[0-9a-f]{12}$ ]] || return 1  # another page, such as one to log in to this network
  get "panes-$1/SHA256SUMS" sums && get "panes-$1/$name" heel || return
  want=$(awk -v name="$name" '$2 == name { print $1 }' "$temp/sums")
  got=$({ sha256sum "$temp/heel" 2>/dev/null || shasum -a 256 "$temp/heel"; } | awk '{ print $1 }')
  [[ ${#want} -eq 64 && $got == "$want" ]] || stop "What came from GitHub is broken, so nothing was changed." "Run the same command again."
  program=$temp/heel
  chmod 755 "$program"
}
# newest: that of main. panes-newest says which one that is. For a moment it isn't there, while CI puts a new one in its place.
newest() {
  local status=0
  get panes-newest/key key || status=$?
  if [[ $status -eq 22 ]]; then sleep 3; status=0; get panes-newest/key key || status=$?; fi
  [[ $status -eq 0 ]] || return "$status"
  download "$(cat "$temp/key")"
}
# installed: that of the Heel that is here already. With everything there, nothing of this needs a network.
installed() {
  local command
  command=$(readlink "$HOME/.local/bin/heel") && program_of "${command%/bin/heel}" && [[ -x $program ]] && "$program" get >/dev/null 2>&1
}
# finds: the program that does it, in $program. Nothing is put anywhere but in $temp before the user has said yes.
finds() {
  local why
  if program_of "$mine" && [[ -x $program ]]; then return 0; fi
  printf '%s\n' "  getting Heel's installer..."
  if program_of "$mine" && download "$program_key"; then return 0; fi
  newest || { why=$?; installed; } && return
  if [[ $why -eq 22 ]]; then is_renewed; fi
  [[ $why -ne 23 ]] || stop "Heel's installer can't be put into $temp, so nothing was changed. Is there room on the disk?" "Then run the same command again."
  [[ -z $refused ]] || stop "Heel's installer can't be had now, as the server answered with the error $refused. Nothing was changed." "Run the same command again later."
  stop "Can't reach GitHub, so nothing was changed. Are you online?" "Then run the same command again."
}
is_renewed() { stop "Heel's installer is being renewed right now, so nothing was changed." "Run the same command again in ten minutes."; }

main() {
  local mine="" program="" program_key="" refused="" system machine word knows
  temp="" other=""
  system=$(uname -s) machine=$(uname -m)
  case $system in Darwin) system=macos ;; Linux) system=linux ;; *) stop "Heel runs on a Mac or Linux, not on $system. On Windows, use WSL." ;; esac
  case $machine in arm64|aarch64) machine=arm64 ;; x86_64|amd64) machine=x86_64 ;; *) stop "Heel runs on ARM and x86-64, not on $machine." ;; esac
  # bash knows a folder for it even if nobody has set it. That is never used: a test may have forgotten it.
  [[ $(declare -p HOME 2>/dev/null) == "declare -x"* && -d $HOME ]] || { echo "Heel: HOME isn't set to a folder" >&2; exit 1; }
  [[ $(id -u) -ne 0 || -z ${SUDO_USER:-} ]] || stop "Run this without sudo: it installs into your own home folder, and needs no more."
  command -v curl >/dev/null || stop "curl is missing, and everything here is downloaded with it. Nothing was changed." "Install it, then run this again."
  # herdr keeps what a plugin's install prints to itself, unless it fails. Without a terminal, it only does what needs no yes.
  for word in "$@"; do if [[ $word == --plugin ]] && has_terminal; then exec </dev/tty >/dev/tty 2>&1; fi; done
  if [[ -f ${BASH_SOURCE[0]:-} ]]; then mine=$(CDPATH='' cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd); fi
  [[ -r $mine/dashboard/binary.sh ]] || mine=""

  # The program takes that folder away at the end, by this name.
  trap 'rm -rf "$temp" "$other"' EXIT
  trap 'printf "\nStopped. Nothing was changed.\n" >&2; exit 130' INT TERM HUP QUIT
  temp=$(mktemp -d "${TMPDIR:-/tmp}/heel-get.XXXXXX") || stop "Couldn't make a temporary folder, so nothing was changed."
  [[ $temp == /* ]] || temp=$PWD/$temp
  finds
  "$program" get >/dev/null 2>&1; knows=$?
  # Some systems run nothing in the folder for temporary files.
  if [[ $knows -eq 126 && $program == "$temp/heel" ]]; then
    if ! { other=$(mktemp -d "$HOME/.heel-get.XXXXXX") && mv "$program" "$other/" && chmod 755 "$other/heel"; } 2>/dev/null; then
      stop "Heel's program runs in none of the folders for it: not in $temp, and $HOME can't be written to. Nothing was changed."
    fi
    rm -rf "$temp"
    temp=$other program=$other/heel
    "$program" get >/dev/null 2>&1; knows=$?
  fi
  # 126 and 127: it can't be started. More: the system ended it.
  if [[ $knows -ge 126 ]]; then stop "Heel's program doesn't run on this system, so nothing was changed."; fi
  # One from before this file is published for some minutes after it: it doesn't know the word yet.
  if [[ $knows -ne 0 ]]; then is_renewed; fi
  export SHELL  # bash knows it even if nobody has set it, as in a container
  # In place of this one, so that whatever ends this ends that. Its answers come from the terminal, as this file itself comes
  # through the pipe.
  if has_terminal; then exec </dev/tty; else exec </dev/null; fi
  exec "$program" get "$temp" "$mine" "$@"
}

# In braces, as bash runs those only once it has read the last one.
{ main "$@"; }
