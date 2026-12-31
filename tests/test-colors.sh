#!/usr/bin/env bash
# Every color comes from herdr's theme, through dashboard/src/ui/theme.rs, so that one change in herdr's
# config changes them all. A color written anywhere else wouldn't follow it. Only herdr's own config needs one that is fixed.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# colors_in <file>...: the lines with a color of their own: #1a2b3c, (1, 2, 3), a terminal's code for one, or a
# character that brings its own. Without comments, and without the tests of a Rust file.
colors_in() {
  local file
  for file in "$@"; do
    without_tests "$file" | sed -E '/^[[:space:]]*(#|\/\/)/d' |
      grep -nE '#[0-9a-fA-F]{6}([^0-9a-zA-Z]|$)|[(][0-9]+, ?[0-9]+, ?[0-9]+[)]|\\(033|e|x1b)\[([0-9]+;)*([349][0-7]|10[0-7]|[34]8;[25];[0-9]+)[;m]|setaf|setab|🟢|🟡|🔴|🔵' |
      sed "s|^|${file#"$root/"}:|" || true
  done
}

only_the_theme_has_colors() {
  local files
  # Not in the folders tests/ in dashboard/src/, which have only tests.
  mapfile_of files git -C "$root" ls-files -- 'dashboard/*.sh' 'dashboard/src/*.rs' ':!dashboard/src/*tests/*' 'agents/*' 'bin/*' 'skills/*.sh' install.sh
  # But for one line of herdr's own config, which takes no color of its theme there.
  # shellcheck disable=SC2016  # it's herdr's token
  equals "$(colors_in "${files[@]}" | sed -E 's/:[0-9]+:/: /')" \
    'dashboard/src/herdr_config/logic/sidebar.rs: pub const STUCK: &str = r##"  [{ token = "$stuck", fg = "#e64553" }],"##;'
}

# mapfile_of <array> <command>...: its lines as paths, for bash 3.2. Without theme.rs, and what isn't a program.
mapfile_of() {
  local line; shift
  files=()
  while IFS= read -r line; do
    [[ $line == *.md || $line == dashboard/src/ui/theme.rs ]] || files+=("$root/$line")
  done < <("$@")
  [[ ${#files[@]} -gt 30 ]] || fail "found only ${#files[@]} files"
}

a_color_of_its_own_is_found() {
  local line
  for line in 'let red = (243, 139, 168);' 'fg = "#f38ba8"' "printf '\\033[31mno'" "printf '\\e[1;38;5;9mno'" 'echo -e "\x1b[1;92mno"' 'tput setaf 1' 'echo 🔴'; do
    printf '%s\n' "$line" >"$T/one"
    [[ -n $(colors_in "$T/one") ]] || fail "missed: $line"
  done
  printf '%s\n' '# like #f38ba8' '  // (1, 2, 3)' "printf '\\033[1mbold\\033[0m'" 'see #123456789' '#[cfg(test)]' 'mod tests {' 'let red = (243, 139, 168);' '}' >"$T/none"
  equals "$(colors_in "$T/none")" ""
  # What stands behind the tests, or behind another line that is only for them, is part of the program.
  printf '%s\n' '#[cfg(test)]' 'pub use pane::dots;' 'let red = (243, 139, 168);' >"$T/one"; [[ -n $(colors_in "$T/one") ]] || fail "missed behind a use"
  printf '%s\n' '#[cfg(test)]' 'mod tests {' '}' 'let red = (243, 139, 168);' >"$T/one"; [[ -n $(colors_in "$T/one") ]] || fail "missed behind the tests"
}

check only_the_theme_has_colors
check a_color_of_its_own_is_found
finish
