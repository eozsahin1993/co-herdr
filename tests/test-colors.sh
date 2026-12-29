#!/usr/bin/env bash
# Every color comes from herdr's theme, through dashboard/src/theme.rs, so that one change in herdr's
# config changes them all. A color written anywhere else wouldn't follow it.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# colors_in <file>...: the lines with a color of their own: #1a2b3c, (1, 2, 3), a terminal's code for one, or a
# character that brings its own. Without comments, and without the tests at the end of a Rust file.
colors_in() {
  local file
  for file in "$@"; do
    sed -E -e '/^#\[cfg\(test\)\]/,$d' -e '/^[[:space:]]*(#|\/\/)/d' "$file" |
      grep -nE '#[0-9a-fA-F]{6}([^0-9a-zA-Z]|$)|[(][0-9]+, ?[0-9]+, ?[0-9]+[)]|\\(033|e|x1b)\[([0-9]+;)*([349][0-7]|10[0-7]|[34]8;[25];[0-9]+)[;m]|setaf|setab|🟢|🟡|🔴|🔵' |
      sed "s|^|${file#"$root/"}:|" || true
  done
}

only_the_theme_has_colors() {
  local files
  # themes/ has the fixed values of Message color, which the user picks by name to not follow the theme. Not in
  # dashboard/src/tests/ and dashboard/src/settings/tests/, which have only tests.
  mapfile_of files git -C "$root" ls-files -- 'dashboard/*.sh' 'dashboard/src/*.rs' ':!dashboard/src/tests' ':!dashboard/src/settings/tests' 'agents/*' 'bin/*' 'skills/*.sh' install.sh
  equals "$(colors_in "${files[@]}")" ""
}

# mapfile_of <array> <command>...: its lines as paths, for bash 3.2. Without theme.rs, and what isn't a program.
mapfile_of() {
  local line; shift
  files=()
  while IFS= read -r line; do
    [[ $line == *.md || $line == dashboard/src/theme.rs ]] || files+=("$root/$line")
  done < <("$@")
  [[ ${#files[@]} -gt 30 ]] || fail "found only ${#files[@]} files"
}

a_color_of_its_own_is_found() {
  local line
  for line in 'let red = (243, 139, 168);' 'fg = "#f38ba8"' "printf '\\033[31mno'" "printf '\\e[1;38;5;9mno'" 'echo -e "\x1b[1;92mno"' 'tput setaf 1' 'echo 🔴'; do
    printf '%s\n' "$line" >"$T/one"
    [[ -n $(colors_in "$T/one") ]] || fail "missed: $line"
  done
  printf '%s\n' '# like #f38ba8' '  // (1, 2, 3)' "printf '\\033[1mbold\\033[0m'" 'see #123456789' '#[cfg(test)]' 'let red = (243, 139, 168);' >"$T/none"
  equals "$(colors_in "$T/none")" ""
}

check only_the_theme_has_colors
check a_color_of_its_own_is_found
finish
