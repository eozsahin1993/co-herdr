# shellcheck shell=bash
# Sourced as the very first thing by tests of what writes in a home folder: from here on HOME is a new,
# empty folder, and so is everything that goes by it. Stops if that is the real one after all. Cargo
# keeps its folders, in case the panes' program has to be built.
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
HOME=$(mktemp -d) && [[ -n $HOME && -d $HOME ]] || { echo "FAIL  $0: mktemp -d gave no folder"; exit 1; }
HOME=$(cd -P "$HOME" && pwd)
export HOME XDG_CONFIG_HOME="$HOME/.config" HERDR_CONFIG_PATH="$HOME/.config/herdr/config.toml" HEEL_ONLY_IN="$HOME"
unset XDG_STATE_HOME TURN_FILE CLAUDE_PID HEEL_REVIEW_HOOK
real_home=$(python3 -I -c 'import os, pwd; print(os.path.realpath(pwd.getpwuid(os.getuid()).pw_dir))') || exit 1
if [[ -z $real_home || $HOME == "$real_home" ]]; then echo "FAIL  $0: HOME is the real one"; exit 1; fi
throwaway=$HOME
# The links to tools, and the folder only if nothing else is in it, as it should be.
leave_no_trace() { rm -f "$throwaway"/tools/*; rmdir "$throwaway/tools" "$throwaway" 2>/dev/null || true; }
trap leave_no_trace EXIT

# What a machine has before anyone installs something on it.
# shellcheck disable=SC2034
system_tools="bash sh env echo cat cp mv rm mkdir rmdir chmod ln ls find head tail sed awk grep egrep tr cut sort uniq paste wc date sleep
  touch mktemp pwd dirname basename readlink tar gzip gunzip unzip shasum sha256sum cmp diff cksum id uname kill tee xargs printf expr seq
  stat ps df nohup perl setsid python3 python ldd getconf stty sysctl xcrun xcode-select"
# only_tools <tool>...: from here on, PATH has these and nothing else, as links in the throwaway home.
# So nothing that runs can come upon what is installed on this machine, above all its Heel.
only_tools() {
  local tool at
  mkdir -p "$throwaway/tools" || exit 1
  for tool in "$@"; do
    if at=$(type -P "$tool"); then ln -sf "$at" "$throwaway/tools/$tool"; fi
  done
  export PATH="$throwaway/tools"
  hash -r
  no_other_heel
}
# no_other_heel: stops if there is a heel to be found that isn't in a throwaway folder.
no_other_heel() {
  local tool at
  for tool in heel coordinator; do
    if at=$(type -P "$tool") && [[ $at != "$throwaway"/* && $at != "$HOME"/* ]]; then echo "FAIL  $0: found another $tool, at $at"; exit 1; fi
  done
}
