//! Checks made up for the checks of `tools test`, which take no building: in files as Rust has them, but with lines of shell in each
//! function. A made-up cargo says that it has built them.

use crate::check::Check;
use std::fs;

/// The program with all of them, as cargo has one: it lists them, or runs that one in the folder that it's started in.
const CHECKS: &str = r#"#!/usr/bin/env bash
if [[ $1 == --list ]]; then
  for file in tests/checks/*.rs; do
    suite=${file##*/}; sed -n "s/^fn \(.*\)() {\$/${suite%.rs}::\1: test/p" "$file"
  done
  exit
fi
fail() { echo "$1"; exit 1; }
root=$PWD
begin="^fn ${1##*::}() {\$" end='^}$'
does=$(sed -n "/$begin/,/$end/p" "tests/checks/${1%%::*}.rs" | sed '1d; $d')
[[ -n $does ]] || fail "there is nothing in $1"
eval "$does"
exit 0
"#;

/// From now on the repository "made" has such checks, and that cargo is the first on the PATH.
pub fn has_checks(c: &Check) {
    c.write("made/tests/checks/main.rs", "");
    fs::create_dir_all(c.t.join("made/tools")).expect("can't make it");
    c.script("checks", CHECKS);
    let says = format!(r#"{{"target":{{"name":"checks"}},"executable":"{}","fresh":true}}"#, c.at("checks"));
    c.script("bin/cargo", &format!("#!/bin/sh\necho '{says}'\n"));
    c.set("PATH", format!("{}:{}", c.at("bin"), c.var("PATH")));
}

/// A file with these checks: each its name, and what it does.
pub fn a_test(c: &Check, name: &str, checks: &[(&str, &str)]) {
    let text: String = checks.iter().map(|(check, does)| format!("#[test]\nfn {check}() {{\n{does}\n}}\n")).collect();
    c.write(format!("made/tests/checks/{}.rs", name.replace('-', "_")), text);
}
