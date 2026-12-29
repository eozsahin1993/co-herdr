#!/usr/bin/env bash
# Each window of the panes' program, a folder in dashboard/src/, has data, which asks and saves, logic, which decides what is
# so, and view, which draws it. So a change of how something looks touches only a view, and a change of what is true none.
# That holds by the names, so a new window is covered by itself. And ui/, which they are all drawn with, knows only the terminal.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# paths_in <file below src>: all that it names, one a line and in full: `use super::{data, logic}` in usage/view.rs is
# crate::usage::data and crate::usage::logic. Without comments, and without its tests.
paths_in() {
  # shellcheck disable=SC2016  # it's Perl's
  without_tests "$1" | file=$1 perl -0777 -ne '
    BEGIN { @here = split m{/}, $ENV{file} =~ s{(/mod)?\.rs$}{}r }
    s{(^|\s)//.*$}{$1}mg;
    1 while s{([\w:]+)::\{([^{}]*)\}}{my $of = $1; join ",", map { s/^\s+|\s+$//gr =~ s/^/${of}::/r } split /,/, $2}e;
    for (/\b[a-z_]\w*(?:::\w+)+/g) {
      my @path = split /::/;
      if ($path[0] eq "super" || $path[0] eq "self") {
        my @from = @here; shift @path if $path[0] eq "self";
        while (@path && $path[0] eq "super") { shift @path; pop @from }
        @path = ("crate", @from, @path);
      }
      print join("::", @path), "\n";
    }'
}

# mixed_in <file below src>...: what each names that its part may not know.
mixed_in() {
  local file wrong others terminal
  # A view may have only what is named here, of the program and of Rust: so nothing that asks, not even for herdr's theme.
  others=$(sed -n '/^\[dependencies\]/,/^$/s/^\([a-z0-9_-]*\) =.*/\1/p' "$root/dashboard/Cargo.toml" | tr '\n-' '|_')
  # What there is of libc for a terminal, the signals and the waiting. With another function of it, a file can be written, too.
  terminal='[A-Z]\w*|c_int|pollfd|sigaction|sighandler_t|sigemptyset|termios|winsize|ioctl|isatty|tcgetattr|tcsetattr|poll|read|write|pipe|fcntl|fork|setsid|close|_exit|__error|__errno_location|_POSIX_VDISABLE'
  for file in "$@"; do
    case $file in
      ui/*)
        wrong=$(paths_in "$file" | grep -E "^crate::|^std::|^(${others%|})::" |
          grep -vE "^crate::(ui|press|text|bell)(::|$)|^serde_json::|^libc::($terminal)$|^std::(borrow|cmp|collections|fmt|iter|mem|ops|panic|ptr|str|sync|time)(::|$)|^std::io::Error(Kind)?(::|$)|^std::thread::Result$") ;;
      */view.rs | */view/*)
        wrong=$(paths_in "$file" | grep -E "^crate::|^std::|^(${others%|})::|^(Instant|SystemTime)::" |
          grep -vE '^crate::(ui::(draw|live::Beat|mouse::(page|Target)|theme::(light|Palette|OWN|WHITE))|press|text|[a-z_]+::(logic|view))(::|$)|^std::(borrow|cmp|collections|fmt|iter|mem|ops|time::Duration)(::|$)') ;;
      */logic.rs | */logic/*)
        wrong=$(paths_in "$file" | grep -E '^crate::(ui|herdr|claude|claude_theme|colors|go|system|bell|state|data|clone)(::|$)|^crate::[a-z_]+::view(::|$)|^std::(env|fs|io|net|os|process|thread)(::|$)|^libc::') ;;
      */data.rs | */data/*) wrong=$(paths_in "$file" | grep -E '^crate::ui(::|$)|^crate::[a-z_]+::view(::|$)') ;;
      *) continue ;;
    esac
    [[ -z $wrong ]] || sort -u <<<"$wrong" | sed "s|^|$file: |"
  done
}

each_part_knows_only_what_it_may() {
  cd "$root/dashboard/src" || fail "no sources"
  local files=() file
  while IFS= read -r file; do files+=("${file#./}"); done < <(find . -name '*.rs' ! -path '*/tests/*')
  [[ ${#files[@]} -gt 40 ]] || fail "found only ${#files[@]} files"
  equals "$(mixed_in "${files[@]}")" ""
}

# ui/ is what the views draw with, and tests/ is for all of them. Every other folder is a window.
each_window_has_the_same_three() {
  cd "$root/dashboard/src" || fail "no sources"
  local window part windows=0
  for window in */; do
    window=${window%/}; case $window in ui | tests) continue ;; esac
    windows=$((windows + 1))
    for part in data logic view; do
      [[ -f $window/$part.rs || -f $window/$part/mod.rs ]] || fail "$window has no $part"
    done
    equals "$(cd "$window" && printf '%s\n' * | grep -vxE '(data|logic|view)(\.rs)?|mod\.rs|tests')" ""
  done
  (( windows >= 3 )) || fail "found only $windows windows"
}

# in_shop <part>: that file of a made-up window, or of ui/.
in_shop() { case $1 in ui/*) echo "$1" ;; *) echo "shop/$1" ;; esac; }

what_is_mixed_is_found() {
  local part line
  mkdir -p "$T/src/shop/view" "$T/src/ui"; cd "$T/src" || fail "no folder"
  while IFS='|' read -r part line; do
    printf '%s\n' "// use nothing::here" "#[cfg(test)]" "pub use pane::dots;" "#[cfg(test)]" "mod tests {" "}" "$line" >"$(in_shop "$part")"
    [[ -n $(mixed_in "$(in_shop "$part")") ]] || fail "missed in $part: $line"
  done <<'LINES'
view.rs|use super::data::Limits;
view.rs|use super::{data, logic};
view.rs|use crate::{herdr, text::clean};
view.rs|use crate::report::{logic::facts, data::{project, topics::Known}};
view/pane.rs|use super::super::data;
view/pane.rs|let now = crate::time::now();
view/pane.rs|let text = std::fs::read_to_string("a");
view/pane.rs|use std::time::{Duration, Instant};
view/pane.rs|use serde_json::Value;
view/pane.rs|use crate::ui::theme::{self, Palette};
view/pane.rs|let p = crate::ui::theme::palette();
logic.rs|use crate::ui::draw::Rgb;
logic.rs|use super::view::color;
logic.rs|use crate::{herdr, text};
logic.rs|use std::process::Command;
data.rs|use crate::ui::theme::Palette;
data.rs|use super::view;
ui/mouse.rs|use crate::herdr;
ui/mouse.rs|use crate::{go, press::Press};
ui/mouse.rs|use std::process::{Command, Stdio};
ui/theme.rs|let config = crate::herdr::config();
ui/theme.rs|use std::{collections::HashMap, fs};
ui/theme.rs|let home = std::env::home_dir();
ui/theme.rs|use crate::report::logic::facts::Row;
ui/terminal.rs|use crate::system::{load, save};
ui/terminal.rs|let file = crate::state().join("terminal.json");
ui/live.rs|use std::thread;
ui/live.rs|let file = libc::open(path, 0);
ui/live.rs|use std::io::{self, Write};
LINES
  while IFS='|' read -r part line; do
    printf '%s\n' "// use super::data, std::fs::read or crate::ui::draw" "$line" "#[cfg(test)]" "mod tests {" "use super::super::data; use super::super::view; use crate::ui::draw;" "}" >"$(in_shop "$part")"
    equals "$(mixed_in "$(in_shop "$part")")" ""
  done <<'LINES'
view.rs|use super::logic::{Facts, Window};
view/pane.rs|use super::super::logic; use super::{color, dot}; use crate::{press::Press, text::clean, ui::draw::{fit, span}};
view/pane.rs|use std::{collections::HashMap, fmt::{self, Display}, time::Duration};
logic.rs|use super::data::{Files, In}; use std::time::Instant; let now = crate::time::now();
data.rs|use super::logic::facts; use crate::{herdr, state}; use std::fs;
mod.rs|use crate::ui::draw::Line; use crate::herdr;
ui/live.rs|use crate::{bell, ui::draw::Line}; use std::sync::{Mutex, PoisonError}; fn live() -> std::thread::Result<()> { libc::write(libc::STDOUT_FILENO, a, 1); }
LINES
}

check each_part_knows_only_what_it_may
check each_window_has_the_same_three
check what_is_mixed_is_found
finish
