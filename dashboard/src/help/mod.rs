//! `heel help`: the list of all commands, or one of them with its flags. bin/help.sh runs it, for `heel help` and each `--help`.

mod data;
pub mod logic;
pub mod view;

use logic::{Claudes, Page};
use std::process::exit;

pub fn run(words: &[&str]) -> ! {
    let word = words.first().copied().unwrap_or_default();
    if let Some(what) = Claudes::of(word) {
        eprintln!("heel: {}", view::in_claude(what));
        exit(1)
    }
    let Some(page) = Page::of(word) else {
        eprintln!("{}", view::unknown(word));
        exit(2)
    };
    crate::print(&view::page(page, data::has_colors()));
    exit(0)
}

#[cfg(test)]
mod tests;
