//! Usage: the plan limits, and the tokens today per topic.

mod data;
pub mod logic;
mod view;

use crate::agents::claude_logs::Tokens;
use crate::ask::herdr;
use crate::bell;
use crate::pane::Screen;
use crate::shown::Shown;
use crate::system::{every, whole};
use crate::time::{midnight, now};
use crate::ui::draw::Line;
use crate::ui::live::Beat;
use crate::ui::theme::Palette;
use logic::Facts;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub struct Usage {
    /// Only the thread that reads the logs uses it.
    tokens: Mutex<Tokens>,
    facts: Mutex<Facts>,
    /// Only the drawing uses it.
    bars: Mutex<view::Bars>,
    shown: Arc<Shown>,
}

impl Usage {
    pub fn new(tokens: Tokens, shown: Arc<Shown>) -> Self {
        Usage { tokens: Mutex::new(tokens), facts: Mutex::default(), bars: Mutex::default(), shown }
    }

    fn facts(&self) -> MutexGuard<'_, Facts> {
        self.facts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn look(&self) {
        let limits = data::limits();
        self.facts().limits = limits;
        let totals = data::named(self.tokens.lock().unwrap_or_else(PoisonError::into_inner).look(midnight()));
        self.facts().totals = Some(totals);
    }
}

impl Screen for Usage {
    const RESTS: bool = true;

    fn once(&self) {
        let broke = whole(|| self.look()).is_none();
        self.facts().broke = broke;
    }

    fn start(self: Arc<Self>) {
        let shown = Arc::clone(&self.shown);
        shown.start();
        every(&shown, 60, 600, move || {
            self.once();
            bell::ring();
        });
    }

    fn follow(&self) {
        let in_bar = data::in_bar();
        self.facts().in_bar = in_bar;
    }

    fn chat(&self) -> Vec<String> {
        view::chat(&self.facts(), now())
    }

    fn frame(&self, cols: i64, rows: i64, p: &Palette, beat: Option<Beat>) -> Vec<Line> {
        let bars = &mut *self.bars.lock().unwrap_or_else(PoisonError::into_inner);
        view::frame(&self.facts(), (cols, rows), now(), p, beat, bars)
    }
}

/// One line for herdr's own bar.
pub fn bar() -> String {
    view::bar(&data::limits(), herdr::width(), now())
}

#[cfg(test)]
mod tests;
