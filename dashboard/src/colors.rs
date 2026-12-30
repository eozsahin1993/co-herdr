//! The colors as they are now. ui/theme.rs makes them, and this asks what it goes by: herdr's config, and what the terminal said.

use crate::ask::herdr;
use crate::system::{load, save};
use crate::ui::terminal::{self, Terminal};
use crate::ui::theme::{self, Palette};
use std::path::PathBuf;

/// What a pane heard last from its terminal. It's kept for the first frame of the next one, and for what has no
/// terminal to ask, such as the start of a session.
fn file() -> PathBuf {
    crate::state().join("terminal.json")
}

/// What to draw in.
pub fn now() -> Palette {
    terminal::recall(|| Terminal::from(&load(&file())));
    theme::palette(&herdr::config().unwrap_or_default(), herdr::has_theme)
}

/// Keep what the terminal said.
pub fn keep() {
    let _ = save(&file(), &terminal::known().json());
}
