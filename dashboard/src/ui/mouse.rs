//! Clicks in a pane: which one is meant by what the terminal sends, and where it goes.

use crate::herdr;
use crate::ui::live;
use serde_json::json;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Have the terminal send presses, releases and the wheel, but no moves.
pub const ON: &str = "\x1b[?1000h\x1b[?1006h";
pub const OFF: &str = "\x1b[?1006l\x1b[?1000l";

/// A second click on the same within this time is a double click, which goes there once.
const DOUBLE: Duration = Duration::from_millis(500);

/// The left button with Ctrl. herdr keeps those on a link and opens it, and passes on the others.
const CTRL: i64 = 16;

/// Where a click goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// The agent in that pane.
    Agent(String),
    /// That page, on the computer that the user sits at. Only page() makes one.
    Page(String),
}

/// A pull request's page as GitHub gives it, if it's just that: nothing else is ever opened.
pub fn page(url: &str, number: i64) -> Option<Target> {
    let safe = |c: char| c.is_ascii_alphanumeric() || "-._/:".contains(c);
    let its = url.strip_prefix("https://")?.ends_with(&format!("/pull/{number}")) && url.chars().all(safe);
    its.then(|| Target::Page(url.to_owned()))
}

impl Target {
    /// Go there, on a thread of its own. What is gone meanwhile is left alone.
    pub fn go(self) {
        thread::spawn(move || match self {
            Target::Agent(pane) => {
                if herdr::ask("agent.focus", json!({"target": pane})).is_err() {
                    start("herdr", &["agent", "focus", &pane]);
                }
            }
            // herdr can't have a browser opened on another computer, but the clipboard it writes to is that of
            // whoever clicked. It doesn't say who that was: with both kinds attached, it's both.
            Target::Page(url) => {
                let seats = herdr::seats();
                if seats.away {
                    live::copied(&url);
                }
                if seats.here {
                    start(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }, &[&url]);
                }
            }
        });
    }
}

/// Run it to its end. In a group of its own: a browser that it starts isn't ended by Ctrl-C in the pane.
fn start(command: &str, args: &[&str]) {
    let mut command = Command::new(command);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    let _ = command.status();
}

/// What the terminal sent so far, for clicks on one kind of thing.
pub struct Mouse<T> {
    /// Whether a double click counts twice: it does for a key, but goes to a place once.
    twice: bool,
    /// The start of a sequence whose end is still to come.
    rest: Vec<u8>,
    /// Where the left button went down, and what is there.
    down: Option<(i64, i64, T)>,
    last: Option<(T, Instant)>,
}

impl<T> Default for Mouse<T> {
    fn default() -> Self {
        Mouse { twice: false, rest: Vec::new(), down: None, last: None }
    }
}

impl<T: Clone + PartialEq> Mouse<T> {
    /// For keys.
    pub fn twice() -> Self {
        Mouse { twice: true, ..Self::default() }
    }

    /// The clicks in these bytes. `hit` says what is at a column and row, from 0. A click is a press and
    /// a release at one place, give or take a column: a drag isn't, nor the wheel or another button.
    pub fn read(&mut self, bytes: &[u8], hit: impl Fn(i64, i64) -> Option<T>) -> Vec<T> {
        self.rest.extend(bytes);
        let (mut at, mut clicks) = (0, Vec::new());
        while let Some(start) = self.rest[at..].iter().position(|&byte| byte == 0x1b) {
            at += start;
            let end = self.rest[at + 1..].iter().position(|byte| !b"[<;0123456789".contains(byte));
            let Some(end) = end.map(|end| at + 1 + end) else { break };
            let (event, up) = (sequence(&self.rest[at..end]), self.rest[end] == b'm');
            at = if self.rest[end] == 0x1b { end } else { end + 1 };
            let Some((button, col, row)) = event else { continue };
            let down = self.down.take();
            if button != 0 && button != CTRL {
                continue;
            }
            let Some(target) = hit(col, row) else { continue };
            if !up {
                self.down = Some((col, row, target));
            } else if down.is_some_and(|(x, y, there)| y == row && (x - col).abs() <= 1 && there == target) {
                let double =
                    !self.twice && self.last.as_ref().is_some_and(|(last, when)| *last == target && when.elapsed() < DOUBLE);
                self.last = Some((target.clone(), Instant::now()));
                if !double {
                    clicks.push(target);
                }
            }
        }
        // Without another start, all that is left are keys. And no sequence of the mouse is that long.
        let open = self.rest[at..].first() == Some(&0x1b) && self.rest.len() - at < 32;
        self.rest.drain(..if open { at } else { self.rest.len() });
        clicks
    }

    /// Everything may be somewhere else now.
    pub fn forget(&mut self) {
        self.down = None;
    }
}

/// The button, the column and the row of "\x1b[<0;12;3", the latter from 0.
fn sequence(bytes: &[u8]) -> Option<(i64, i64, i64)> {
    let mut numbers = std::str::from_utf8(bytes).ok()?.strip_prefix("\x1b[<")?.split(';').map(|n| n.parse::<i64>().ok());
    let event = (numbers.next()??, numbers.next()?? - 1, numbers.next()?? - 1);
    numbers.next().is_none().then_some(event)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each row is another target, but the first two are one, and there is nothing from row 5 on.
    fn hit(_: i64, row: i64) -> Option<Target> {
        (row < 5).then(|| Target::Agent(format!("p{}", row.max(1))))
    }

    fn clicks(sent: &str) -> Vec<Target> {
        Mouse::default().read(sent.as_bytes(), hit)
    }

    fn agent(pane: &str) -> Vec<Target> {
        vec![Target::Agent(pane.to_owned())]
    }

    #[test]
    fn a_press_and_a_release_at_one_place_are_a_click() {
        assert_eq!(clicks("\x1b[<0;7;4M\x1b[<0;7;4m"), agent("p3"));
        assert_eq!(clicks("\x1b[<0;7;4M\x1b[<0;8;4m"), agent("p3"), "a finger that slips");
        assert_eq!(clicks("keys\x1b[A\x1b\x1b[<0;7;4Mx\x1b[<0;7;4m"), agent("p3"), "keys between");
        assert_eq!(clicks("\x1b[<16;7;4M\x1b[<16;7;4m"), agent("p3"), "with Ctrl");
        assert_eq!(clicks("\x1b[<0;7;9M\x1b[<0;7;9m"), []);
    }

    #[test]
    fn a_drag_the_wheel_and_other_buttons_are_not() {
        for sent in [
            "\x1b[<0;7;4M\x1b[<0;20;4m",             // along the row
            "\x1b[<0;7;4M\x1b[<0;7;5m",              // to another row
            "\x1b[<0;7;1M\x1b[<0;7;2m",              // to the same target's other row
            "\x1b[<0;7;9M\x1b[<0;7;4m",              // from where there is nothing
            "\x1b[<64;7;4M\x1b[<65;7;4M",            // the wheel
            "\x1b[<0;7;4M\x1b[<64;7;4M\x1b[<0;7;4m", // the wheel while it's down
            "\x1b[<2;7;4M\x1b[<2;7;4m",              // the right button
            "\x1b[<4;7;4M\x1b[<4;7;4m",              // with Shift
            "\x1b[<0;7;4m",                          // only the release
            "\x1b[<0;7M\x1b[<0;7;4;1M\x1b[<;;m",     // no such thing
        ] {
            assert_eq!(clicks(sent), [], "{sent:?}");
        }
    }

    #[test]
    fn a_click_can_come_in_pieces() {
        let (mut mouse, mut found) = (Mouse::default(), Vec::new());
        for byte in b"\x1b[<0;7;4M\x1b[<0;7;4m" {
            found.extend(mouse.read(&[*byte], hit));
        }
        assert_eq!(found, agent("p3"));
        mouse.read(&[b"\x1b[<".as_slice(), &[b'1'; 100]].concat(), hit);
        assert!(mouse.rest.is_empty(), "it keeps no more than a sequence can have");
    }

    #[test]
    fn a_double_click_goes_there_once_and_a_new_size_ends_a_press() {
        let click = b"\x1b[<0;7;4M\x1b[<0;7;4m";
        let mut mouse = Mouse::default();
        assert_eq!(mouse.read(&[click.as_slice(), click].concat(), hit), agent("p3"));
        assert_eq!(mouse.read(b"\x1b[<0;7;3M\x1b[<0;7;3m", hit), agent("p2"), "another one at once");
        mouse.read(b"\x1b[<0;7;5M", hit);
        mouse.forget();
        assert_eq!(mouse.read(b"\x1b[<0;7;5m", hit), []);
    }

    #[test]
    fn a_double_click_on_a_key_presses_it_twice() {
        let click = b"\x1b[<0;7;4M\x1b[<0;7;4m";
        let mut mouse = Mouse::twice();
        assert_eq!(mouse.read(&[click.as_slice(), click].concat(), |_, row| Some(row)), [3, 3]);
    }

    #[test]
    fn only_the_page_of_a_pull_request_is_opened() {
        let url = "https://github.com/example/app/pull/42";
        assert_eq!(page(url, 42), Some(Target::Page(url.to_owned())));
        for url in [
            "",
            "https://github.com/example/app/pull/41",
            "http://github.com/example/app/pull/42",
            "file:///example/pull/42",
            "-a/pull/42",
            "https://example.com/$(id)/pull/42",
            "https://example.com/a b/pull/42",
        ] {
            assert_eq!(page(url, 42), None, "{url}");
        }
    }
}
