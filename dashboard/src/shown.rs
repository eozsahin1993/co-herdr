//! Whether anybody sees this pane, which herdr says on its socket.

use crate::ask::herdr;
use crate::system::{goes_on, whole};
use serde_json::{json, Value};
use std::io::{self, Read};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const MOVES: [&str; 5] = ["workspace.focused", "tab.focused", "workspace.closed", "tab.closed", "pane.moved"];

/// Whether this pane's tab is the one herdr shows, so that a hidden pane can rest. herdr has one
/// focus for all screens attached to it: a tab that only a second screen shows counts as hidden, so
/// a pane that rests still looks now and then. Where herdr can't tell, the pane is shown.
pub struct Shown {
    now: Mutex<bool>,
    changed: Condvar,
}

impl Shown {
    pub fn new() -> Self {
        Shown { now: Mutex::new(true), changed: Condvar::new() }
    }

    fn lock(&self) -> MutexGuard<'_, bool> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn now(&self) -> bool {
        *self.lock()
    }

    /// Follow it from now on. Until then the pane counts as shown.
    pub fn start(self: &Arc<Self>) {
        let (Some(_), Some(pane)) = (herdr::socket(), herdr::pane()) else { return };
        let shown = Arc::clone(self);
        goes_on(move || {
            // It ends when herdr restarts, or is too old for this. However it ends, the pane counts as shown: one that is taken for
            // hidden rests.
            let _ = whole(|| shown.follow(&pane));
            shown.set(true);
            thread::sleep(Duration::from_secs(30));
        });
    }

    fn follow(&self, pane: &str) -> Option<()> {
        let moves: Vec<Value> = MOVES.iter().map(|kind| json!({"type": kind})).collect();
        let mut herdr = herdr::connect(&herdr::request("events.subscribe", json!({"subscriptions": moves}))).ok()?;
        herdr.set_read_timeout(Some(Duration::from_secs(30))).ok()?;
        let mut events = [0; 4096];
        loop {
            // The first thing to read is herdr's answer. What an event says doesn't matter: look.
            // And look now and then without one, should herdr ever not tell.
            match herdr.read(&mut events) {
                Ok(0) => return None,
                Ok(_) => {}
                Err(e)
                    if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted) => {}
                Err(_) => return None,
            }
            self.set(look(pane)?);
        }
    }

    pub fn set(&self, now: bool) {
        let back = {
            let mut shown = self.lock();
            let back = now && !*shown;
            *shown = now;
            back
        };
        self.changed.notify_all();
        if back {
            crate::bell::ring();
        }
    }

    /// Wait that many seconds, or `hidden` seconds while the pane is hidden. Shown again, it ends at
    /// once, but never sooner than 5 seconds after it began.
    pub fn rest(&self, seconds: u64, hidden: u64) {
        let (start, mut hid, mut now) = (Instant::now(), false, self.lock());
        loop {
            hid = hid || !*now;
            let wait = match (*now, hid) {
                (false, _) => hidden,
                (true, true) => seconds.min(5),
                (true, false) => seconds,
            };
            let left = Duration::from_secs(wait).saturating_sub(start.elapsed());
            if left.is_zero() {
                return;
            }
            now = self.changed.wait_timeout(now, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}

fn look(pane: &str) -> Option<bool> {
    let tab = herdr::ask("pane.get", json!({"pane_id": pane})).ok()?;
    let tab = &tab["pane"];
    let space = herdr::ask("workspace.get", json!({"workspace_id": tab["workspace_id"].as_str()?})).ok()?;
    let space = &space["workspace"];
    Some(space["focused"].as_bool()? && space["active_tab_id"].as_str()? == tab["tab_id"].as_str()?)
}
