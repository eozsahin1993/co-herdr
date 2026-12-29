# shellcheck shell=bash
# Sourced by binary.sh and settings-program.sh, so that both have the same idea of what the program is made of.

# rust_in <folder>: sets $rust to the Rust files in it and in all folders below, however deep, the nearest first. Not those in a
# folder called tests, as a change of those alone needs no new program. With bash alone, as it runs every few seconds for
# herdr's bar.
rust_in() {
  local below=$1 one
  rust=()
  while compgen -G "$below/*" >/dev/null; do
    # shellcheck disable=SC2231  # not in quotes: $below has a * for each folder
    for one in $below/*.rs; do
      [[ ! -e $one || $one == */tests/* ]] || rust+=("$one")
    done
    below+="/*"
  done
}
