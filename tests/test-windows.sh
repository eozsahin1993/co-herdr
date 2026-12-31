#!/usr/bin/env bash
# Each window of the program, and each script that has moved into it, is a folder in dashboard/src/. It has data, which asks and
# saves, logic, which decides what is so from what it's given, and view, which draws or prints it. So a change of how something looks touches only a view, and a change of what
# is true none. data may use logic, and never the other way round.
# That holds by the names, so a new window is covered by itself. ui/, which they are all drawn with, knows only the terminal. ask/,
# the one place that asks herdr, git and GitHub, knows no window, and shared/, the types of what it's told, asks nothing.
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

# mixed_in <file>...: what each names that its part may not know, given at least two. All in one go, as this runs before each push.
# Each path counts in full: `use super::{data, logic}` in src/usage/view.rs is crate::usage::data and crate::usage::logic. What
# would hide where something is from is wrong in itself: `use super::*`, and another name for a module, as in `use crate as c`. A
# type can have one: it's written with a capital.
mixed_in() {
  local crates
  crates=$(sed -n '/^\[dependencies\]/,/^$/s/^\([a-z0-9_-]*\) =.*/\1/p' "$root/dashboard/Cargo.toml" | tr '\n-' '|_')
  # shellcheck disable=SC2016  # it's Perl's
  without_tests "$@" | crates=${crates%|} perl -e '
    use strict; use warnings;
    # All that is not of the same part, or a name in Rust itself.
    my $outside = qr/^(?:crate|std|$ENV{crates})::/;
    # What there is of libc for a terminal, the signals and the waiting. With another function of it, a file can be written, too.
    my $terminal = qr/[A-Z]\w*|c_int|pollfd|sigaction|sighandler_t|sigemptyset|termios|winsize|ioctl|isatty|tcgetattr|tcsetattr|poll|read|write|pipe|fcntl|fork|setsid|close|_exit|__error|__errno_location|_POSIX_VDISABLE/;
    my $plain = qr/borrow|cmp|collections|fmt|iter|mem|ops/;  # of Rust
    # ui/ and a view may have only what is named here, of the program and of Rust: so nothing that asks, not even for the theme of herdr.
    my $in_ui = qr/^crate::(?:ui|press|text|bell)(?:::|$)|^serde_json::|^libc::(?:$terminal)$|^std::(?:$plain|panic|ptr|str|sync|time)(?:::|$)|^std::io::Error(?:Kind)?(?:::|$)|^std::thread::Result$/;
    my $in_view = qr/^crate::(?:ui::(?:draw|live::Beat|mouse::(?:page|Target)|theme::(?:light|Palette|OWN|WHITE))|press|text|shared|\w+::(?:logic|view))(?:::|$)|^std::(?:$plain|time::Duration)(?:::|$)/;
    # Nor what time it is, which it is told.
    my $now = qr/^crate::time(?:::now)?$|^std::time$|^(?:std::time::)?(?:Instant|SystemTime)::now$/;
    my $not_in_logic = qr/$now|^crate::(?:ui|ask|agents|colors|go|installed|shown|system|bell|state|data|clone|repo|coordinator)(?:::|$)|^std::(?:env|fs|io|net|os|process|thread)(?:::|$)|^libc::/;
    my $not_in_data = qr/^crate::ui(?:::|$)|^crate::\w+::view(?:::|$)/;
    my $in_ask = qr/^crate::(?:ask|shared|system|text|time|home|state|clone|world)(?:::|$)/;

    my (@files, %text);
    while (<STDIN>) { if (/^==> (.*) <==$/) { push @files, $1; $text{$1} = "" } else { $text{$files[-1]} .= $_ } }
    my %window = map { m{(?:^|/src/)(\w+)/(?:data|logic|view)\b} ? ("crate::$1" => 1) : () } @files;
    for my $file (@files) {
      my ($name, $text, %wrong) = ($file =~ s{^.*/src/}{}r, $text{$file});
      my $part = $name =~ m{^(ui|ask|shared)/} ? $1 : $name =~ m{^(\w+)/(data|logic|view)(?:\.rs$|/)} ? $2 : next;
      my @here = split m{/}, $name =~ s{(/mod)?\.rs$}{}r;
      $text =~ s{(^|\s)//.*$}{$1}mg;
      1 while $text =~ s{([\w:]+)::\{([^{}]*)\}}{my $of = $1; join ",", map { s/^\s+|\s+$//gr =~ s/^/${of}::/r } split /,/, $2}e;
      $wrong{$1} = 1 while $text =~ /\b((?:\w+::)*[a-z_]\w*::\*)/g;
      while ($text =~ /(?:^|[;{}\]])\s*(?:pub(?:\([^)]*\))?\s+)?(?:use|extern\s+crate)\s+([^;]*)(?=;)/mg) {
        my $used = $1;
        $wrong{"$1 as $2"} = 1 while $used =~ /(?<![\w:])((?:\w+::)*[a-z_]\w*)\s+as\s+(?!_\b)(\w+)/g;
      }
      for ($text =~ /\b(?:[a-z_]\w*|Instant|SystemTime)(?:::\w+)+/g) {
        my @path = split /::/;
        if ($path[0] eq "super" || $path[0] eq "self") {
          my @from = @here; shift @path if $path[0] eq "self";
          while (@path && $path[0] eq "super") { shift @path; pop @from }
          @path = ("crate", @from, @path);
        }
        pop @path if $path[-1] eq "self";
        my $path = join "::", @path;
        my $is_wrong = $part eq "ui" ? $path =~ $outside && $path !~ $in_ui
          : $part eq "view" ? $path =~ /$outside|^(?:Instant|SystemTime)::/ && $path !~ $in_view
          # A whole window has its view in it.
          : $part eq "data" ? $window{$path} || $path =~ $not_in_data
          : $part eq "ask" ? $path =~ /^crate::/ && $path !~ $in_ask
          : $part eq "shared" ? $path =~ $not_in_logic || $path =~ /^(crate::\w+)/ && $window{$1}
          # Of a window, its own too, only the logic: not what is asked there, nor what joins the three.
          : $path =~ $not_in_logic || $path =~ /^(crate::\w+)/ && $window{$1} && $path !~ /^crate::\w+::logic(?:::|$)/;
        $wrong{$path} = 1 if $is_wrong;
      }
      print "$file: $_\n" for sort keys %wrong;
    }'
}

each_part_knows_only_what_it_may() {
  cd "$root/dashboard/src" || fail "no sources"
  local files=() file
  while IFS= read -r file; do files+=("${file#./}"); done < <(find . -name '*.rs' ! -path '*/tests/*')
  [[ ${#files[@]} -gt 40 ]] || fail "found only ${#files[@]} files"
  equals "$(mixed_in "${files[@]}")" ""
}

# asks <file>...: which of them run herdr, git or gh, or start anything by themselves, however that is broken into lines.
asks() {
  local file code
  for file in "$@"; do
    code=$(without_tests "$file" | tr -s '[:space:]' ' ')
    ! grep -qE '\( ?"(git|gh|herdr)"' <<<"$code" || echo "$file runs it"
    ! grep -qE 'process::(\{[^}]*)?Command|UnixStream' <<<"$code" || echo "$file starts something"
  done
}

# Only ask/ runs herdr, git and gh, and reaches herdr's socket. And nobody else starts a command by itself but for these two: a
# browser, which is not waited for, and cp, given a path that can be no text.
only_one_place_asks() {
  local file files=()
  cd "$root/dashboard/src" || fail "no sources"
  while IFS= read -r file; do files+=("${file#./}"); done < <(find . -name '*.rs' ! -path '*/tests/*' ! -path './ask/*' | LC_ALL=C sort)
  equals "$(asks "${files[@]}" ../../agents/*.rs)" "go.rs starts something
settings/data/files.rs starts something"
  equals "$(asks ask/git.rs ask/mod.rs)" "ask/git.rs runs it
ask/mod.rs starts something"
  printf 'let out = run(\n    "git",\n    &["status"],\n);\n' >"$T/broken.rs"
  printf 'use std::process::{\n    Stdio,\n    Command,\n};\n' >"$T/used.rs"
  equals "$(cd "$T" && asks broken.rs used.rs)" "broken.rs runs it
used.rs starts something"
}

# ui/ is what the views draw with, ask/ and shared/ are for all who ask, and tests/ is for all of them. Every other folder is a
# window.
each_window_has_the_same_three() {
  cd "$root/dashboard/src" || fail "no sources"
  local window part windows=0
  for window in */; do
    window=${window%/}; case $window in ui | ask | shared | tests) continue ;; esac
    [[ $window =~ ^[A-Za-z0-9_]+$ ]] || fail "$window can't be the name of a module"
    windows=$((windows + 1))
    for part in data logic view; do
      [[ -f $window/$part.rs || -f $window/$part/mod.rs ]] || fail "$window has no $part"
    done
    equals "$(cd "$window" && printf '%s\n' * | grep -vxE '(data|logic|view)(\.rs)?|mod\.rs|tests')" ""
  done
  (( windows >= 3 )) || fail "found only $windows windows"
}

# made_up <folder> <part> <lines>: that file of a made-up window, or of ui/, ask/ or shared/, in a src/ of its own.
made_up() {
  local file; case $2 in ui/* | ask/* | shared/* | shop2/*) file=$1/src/$2 ;; *) file=$1/src/shop/$2 ;; esac
  mkdir -p "${file%/*}"; printf '%s\n' "$3" >"$file"
}

what_is_mixed_is_found() {
  local part line at=0 lines=() found
  cd "$T" || fail "no folder"
  while IFS='|' read -r part line; do
    lines+=("$part: $line")
    made_up "wrong/$((at++))" "$part" "// use nothing::here
#[cfg(test)]
pub use pane::dots;
#[cfg(test)]
mod tests {
}
$line"
  done <<'LINES'
view.rs|use super::data::Limits;
view.rs|use super::{data, logic};
view.rs|use crate::{ask::herdr, text::clean};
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
logic.rs|use crate::{ask, text};
logic.rs|use crate::shown::Shown;
logic.rs|use crate::agents::Agent;
logic.rs|use crate::repo::Repo;
logic.rs|use crate::coordinator;
logic.rs|use std::process::Command;
data.rs|use crate::ui::theme::Palette;
data.rs|use super::view;
view.rs|use super::*; let now = now();
view.rs|use super::{logic::Facts, *};
view.rs|use crate as c; let now = c::time::now();
view/pane.rs|use super::super as shop; let limits = shop::data::limits();
view/pane.rs|use std::{self as s, fmt}; let text = s::fs::read_to_string("a");
logic.rs|pub(crate) use super::*;
logic.rs|use super as s;
logic.rs|extern crate self as c;
logic/rows.rs|use crate::shop; let color = shop::view::color();
logic.rs|use super::data::{Files, In};
logic.rs|use super::data;
logic/rows.rs|use crate::shop2::data::Files;
logic/rows.rs|use crate::shop::Files;
logic/rows.rs|let files = super::super::data::files();
logic.rs|let now = crate::time::now();
logic.rs|use crate::time::{self, parse}; let now = time::now();
logic.rs|use std::time::{Duration, Instant}; let now = Instant::now();
logic.rs|use std::time; let now = time::Instant::now();
view.rs|use crate as C; let now = C::time::now();
view.rs|use crate as _c; let now = _c::time::now();
view.rs|use super::logic::Facts; use crate as c; let now = c::time::now();
view.rs|#[rustfmt::skip] use crate as c;
view.rs|use crate::{self as C, text}; let now = C::time::now();
shop2/view.rs|use crate::ask::herdr;
shop2/view/pane.rs|use super::super::data;
shop2/logic.rs|use crate::ask::git::Branches;
shop2/logic.rs|use super::data::Files;
shop2/data.rs|use crate::ui::draw::Rgb;
shop2/data.rs|use crate::shop2;
data.rs|use crate::shop2::view::color;
data.rs|use crate::*;
ui/mouse.rs|use crate::ask::herdr;
ui/mouse.rs|use crate::shared::topic::Topic;
ui/mouse.rs|use crate::{go, press::Press};
ui/mouse.rs|use std::process::{Command, Stdio};
ui/mouse.rs|use crate::*;
ui/theme.rs|let config = crate::ask::herdr::config();
ui/theme.rs|use std::{collections::HashMap, fs};
ui/theme.rs|let home = std::env::home_dir();
ui/theme.rs|use crate::report::logic::facts::Row;
ui/terminal.rs|use crate::system::{load, save};
ui/terminal.rs|let file = crate::state().join("terminal.json");
ui/live.rs|use std::thread;
ui/live.rs|let file = libc::open(path, 0);
ui/live.rs|use std::io::{self, Write};
ask/herdr.rs|use crate::ui::draw::Line;
ask/herdr.rs|use crate::report::logic::facts::Turn;
ask/github.rs|use crate::shop::logic::Key;
ask/github.rs|use crate::*;
shared/topic.rs|use crate::ask::git;
shared/topic.rs|use crate::shop::logic::Key;
shared/topic.rs|let now = crate::time::now();
shared/topic.rs|use std::fs;
LINES
  while IFS='|' read -r part line; do
    made_up "fine/$((at++))" "$part" "// use super::data, std::fs::read or crate::ui::draw
$line
#[cfg(test)]
mod tests {
use super::super::data; use super::super::view; use crate::ui::draw; use super::*;
}"
  done <<'LINES'
view.rs|use super::logic::{Facts, Window};
view/pane.rs|use super::super::logic; use super::{color, dot}; use crate::{press::Press, text::clean, ui::draw::{fit, span}};
view/pane.rs|use std::{collections::HashMap, fmt::{self, Display}, time::Duration};
logic.rs|use crate::{press::Press, text::clean, time::parse}; use std::time::{Duration, Instant}; fn since(now: Instant) {}
logic/rows.rs|use super::super::logic::In; use super::lines::Lines; use crate::shop2::logic::Key; let key = self::key();
data.rs|use super::logic::facts; use crate::{ask::herdr, shared::topic::Topic, state}; use std::fs; let now = crate::time::now();
data/files.rs|use crate::shop::logic::In; use crate::shop::Table; use crate::shop2::data::Watch; use super::place::Place;
logic.rs|use std::fmt::{Result as Written, Write as _}; let width = 3 as usize; use Stage::*;
shop2/view.rs|use super::logic::Facts; use crate::shop::logic::Key; use crate::ui::draw::fit;
mod.rs|use super::*; use crate::ui::draw::Line; use crate::ask::herdr;
view.rs|use crate::shared::pull::Pull;
logic/rows.rs|use crate::shared::{agent::Agent, topic::Topic};
ask/turns.rs|let script = crate::clone().join("a"); let folder = crate::state(); let now = crate::time::now(); use std::fs;
ask/github.rs|use super::{Failed, Result}; use crate::shared::pull::Pull; use crate::time::parse; use std::process::Command;
shared/topic.rs|use super::agent::Agent; use crate::text::clean; use serde_json::Value;
ui/live.rs|use crate::{bell, ui::draw::Line}; use std::sync::{Mutex, PoisonError}; fn live() -> std::thread::Result<()> { libc::write(libc::STDOUT_FILENO, a, 1); }
LINES
  found=$'\n'$(mixed_in ./*/*/src/*/*.rs ./*/*/src/*/*/*.rs) || fail "it couldn't be looked for"
  [[ $found != *$'\n./fine/'* ]] || fail "wrong for no reason" "$found"
  for at in "${!lines[@]}"; do [[ $found == *$'\n'"./wrong/$at/"* ]] || fail "missed in ${lines[at]}"; done
}

check each_part_knows_only_what_it_may
check only_one_place_asks
check each_window_has_the_same_three
check what_is_mixed_is_found
finish
