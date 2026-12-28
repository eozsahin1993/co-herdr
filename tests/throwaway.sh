# shellcheck shell=bash
# Sourced as the very first thing by tests of what writes in a home folder: from here on HOME is a new,
# empty folder, and so is everything that goes by it. Stops if that is the real one after all. Cargo
# keeps its folders, in case the panes' program has to be built.
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
HOME=$(mktemp -d) && [[ -n $HOME && -d $HOME ]] || { echo "FAIL  $0: mktemp -d gave no folder"; exit 1; }
HOME=$(cd -P "$HOME" && pwd)
export HOME XDG_CONFIG_HOME="$HOME/.config" HERDR_CONFIG_PATH="$HOME/.config/herdr/config.toml" COH_ONLY_IN="$HOME"
real_home=$(python3 -I -c 'import os, pwd; print(os.path.realpath(pwd.getpwuid(os.getuid()).pw_dir))') || exit 1
if [[ -z $real_home || $HOME == "$real_home" ]]; then echo "FAIL  $0: HOME is the real one"; exit 1; fi
throwaway=$HOME
trap 'rmdir "$throwaway" 2>/dev/null || true' EXIT  # only if it's empty, as it should be
