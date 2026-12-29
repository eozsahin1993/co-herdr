//! What the terminal says of its colors. herdr's config can leave a color to the terminal, by its name or
//! with the theme `terminal`, and the choice between a light and a dark theme too. herdr passes these
//! questions on to the terminal it runs in, or answers them itself.

use crate::system::{load, save};
use crate::ui::draw::Rgb;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// None is what it hasn't said.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Terminal {
    pub light: Option<bool>,
    pub text: Option<Rgb>,
    pub ground: Option<Rgb>,
    /// Its colors 0 to 15: black, red, green, yellow, blue, magenta, cyan, white, and the bright ones.
    pub colors: [Option<Rgb>; 16],
}

/// Have it no longer say when it turns light or dark.
pub const QUIET: &str = "\x1b[?2031l";

/// How long a slow terminal, as over a slow line, may take to answer all.
const SLOW: Duration = Duration::from_secs(2);
/// How the last answer begins: they come in the order of the questions.
const LAST: &str = "]4;15;";

/// Ask for all of it, and to be told when it turns light or dark.
pub fn questions(answers: &mut Answers) -> String {
    answers.until = Some(Instant::now() + SLOW);
    let colors: String = (0..16).map(|n| format!("\x1b]4;{n};?\x1b\\")).collect();
    format!("\x1b[?2031h\x1b[?996n\x1b]10;?\x1b\\\x1b]11;?\x1b\\{colors}")
}

static KNOWN: Mutex<Option<Terminal>> = Mutex::new(None);
static ASK: AtomicBool = AtomicBool::new(false);

/// Have the pane ask it: what is drawn depends on it.
pub fn ask() {
    ASK.store(true, Relaxed);
}

/// Whether to ask it now. Then it isn't until the next ask().
pub fn asked() -> bool {
    ASK.swap(false, Relaxed)
}

/// What a pane heard last. It's kept for the first frame of the next one, and for what has no
/// terminal to ask, such as the start of a session.
fn file() -> PathBuf {
    crate::state().join("terminal.json")
}

pub fn known() -> Terminal {
    *KNOWN.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_with(|| Terminal::from(&load(&file())))
}

/// Take what it answered. Whether that is news.
pub fn hear(answers: &mut Answers, bytes: &[u8]) -> bool {
    let before = known();
    let mut now = before;
    answers.read(bytes, &mut now);
    if now == before {
        return false;
    }
    *KNOWN.lock().unwrap_or_else(PoisonError::into_inner) = Some(now);
    let _ = save(&file(), &now.json());
    true
}

impl Terminal {
    fn from(saved: &Value) -> Self {
        let color = |value: &Value| rgb(value.as_str()?);
        let mut terminal = Terminal {
            light: saved["light"].as_bool(),
            text: color(&saved["text"]),
            ground: color(&saved["ground"]),
            ..Self::default()
        };
        for (n, known) in terminal.colors.iter_mut().enumerate() {
            *known = color(&saved["colors"][n]);
        }
        terminal
    }

    fn json(&self) -> Value {
        let color = |color: Option<Rgb>| color.map(|(r, g, b)| format!("rgb:{r:02x}/{g:02x}/{b:02x}"));
        json!({"light": self.light, "text": color(self.text), "ground": color(self.ground), "colors": self.colors.map(color)})
    }

    /// Whether it's a light one. Without a word on that, it shows in its background, as herdr has it.
    pub fn is_light(&self) -> bool {
        let bright = |(r, g, b): Rgb| u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114 >= 128_000;
        self.light.or(self.ground.map(bright)).unwrap_or(false)
    }

    /// One answer, without its escape characters.
    fn take(&mut self, answer: &str) {
        match answer {
            "[?997;1n" => self.light = Some(false),
            "[?997;2n" => self.light = Some(true),
            _ => {
                let Some((what, color)) = answer.strip_prefix(']').and_then(|rest| rest.rsplit_once(';')) else { return };
                let Some(color) = rgb(color) else { return };
                match what {
                    "10" => self.text = Some(color),
                    "11" => self.ground = Some(color),
                    _ => {
                        let n = what.strip_prefix("4;").and_then(|n| n.parse::<usize>().ok());
                        if let Some(known) = n.and_then(|n| self.colors.get_mut(n)) {
                            *known = Some(color);
                        }
                    }
                }
            }
        }
    }
}

/// A color as terminals say it, such as rgb:1a1a/1b1b/2626: each part is one to four digits.
fn rgb(text: &str) -> Option<Rgb> {
    let mut parts = text.strip_prefix("rgb:")?.split('/').map(|part| {
        let most = (1u32 << (4 * part.len().min(4))) - 1;
        let value = u32::from_str_radix(part, 16).ok().filter(|value| most > 0 && *value <= most)?;
        Some(((value * 255 + most / 2) / most) as u8)
    });
    let color = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(color)
}

/// What the terminal sent so far.
#[derive(Default)]
pub struct Answers {
    /// The start of an answer whose end is still to come.
    rest: Vec<u8>,
    /// Until when there may be more, if the last one hasn't come.
    until: Option<Instant>,
}

impl Answers {
    /// Whether it may still be answering: a shell that gets the terminal now would get that as typed.
    pub fn due(&self) -> bool {
        self.until.is_some_and(|until| Instant::now() < until)
    }

    /// The answers in these bytes, among keys and clicks.
    fn read(&mut self, bytes: &[u8], terminal: &mut Terminal) {
        self.rest.extend(bytes);
        let mut at = 0;
        while let Some(start) = self.rest[at..].iter().position(|&byte| byte == 0x1b) {
            at += start;
            let body = &self.rest[at + 1..];
            // A color ends with a bell or with the escape character of another sequence, the rest with a letter.
            let end = match body.first() {
                Some(b']') => body.iter().position(|&byte| byte == 0x07 || byte == 0x1b),
                Some(b'[') => body[1..].iter().position(|byte| (0x40..0x7f).contains(byte)).map(|end| end + 2),
                Some(_) => Some(0),
                None => None,
            };
            let Some(end) = end else { break };
            if let Ok(answer) = std::str::from_utf8(&body[..end]) {
                self.until = self.until.filter(|_| !answer.starts_with(LAST));
                terminal.take(answer);
            }
            at += 1 + end;
        }
        // No answer is that long: then it's something else, and its end won't matter.
        let open = self.rest[at..].first() == Some(&0x1b) && self.rest.len() - at < 64;
        self.rest.drain(..if open { at } else { self.rest.len() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAID: &[u8] = b"\x1b[?997;2n\x1b]10;rgb:4c4c/4f4f/6969\x1b\\\x1b[<0;12;3M\x1b]11;rgb:ef/f1/f5\x07x\x1b]4;3;rgb:dfdf/8e8e/1d1d\x1b\\\x1b]4;15;rgb:f/0/f\x1b\\\x1b]4;16;rgb:1/1/1\x1b\\\x1b]4;1;?\x1b\\";

    fn said(pieces: &[&[u8]]) -> Terminal {
        let (mut answers, mut terminal) = (Answers::default(), Terminal::default());
        for piece in pieces {
            answers.read(piece, &mut terminal);
        }
        terminal
    }

    #[test]
    fn answers_are_heard_among_clicks_and_however_they_are_cut() {
        let all = said(&[SAID]);
        assert_eq!((all.light, all.text, all.ground), (Some(true), Some((76, 79, 105)), Some((239, 241, 245))));
        assert_eq!((all.colors[3], all.colors[15], all.colors[1]), (Some((223, 142, 29)), Some((255, 0, 255)), None));
        for cut in 0..SAID.len() {
            assert_eq!(said(&[&SAID[..cut], &SAID[cut..]]), all, "{cut}");
        }
        let one_by_one: Vec<&[u8]> = SAID.chunks(1).collect();
        assert_eq!(said(&one_by_one), all);
        assert_eq!(Terminal::from(&all.json()), all);
        assert_eq!(Terminal::from(&Value::Null), Terminal::default());
    }

    #[test]
    fn it_may_still_answer_until_the_last_one_came() {
        let (mut answers, mut terminal) = (Answers::default(), Terminal::default());
        assert!(!answers.due());
        assert!(questions(&mut answers).ends_with("\x1b]4;15;?\x1b\\") && answers.due());
        answers.read(b"\x1b]4;14;rgb:1/1/1\x1b\\\x1b]4;15;rgb:1/1", &mut terminal);
        assert!(answers.due());
        answers.read(b"/1\x1b\\", &mut terminal);
        assert!(!answers.due());
        answers.until = Some(Instant::now());
        assert!(!answers.due());
    }

    #[test]
    fn without_a_word_on_it_the_background_says_light_or_dark() {
        assert!(!said(&[b""]).is_light());
        assert!(said(&[b"\x1b]11;rgb:ff/ff/ff\x07"]).is_light());
        assert!(!said(&[b"\x1b]11;rgb:ff/ff/ff\x07\x1b[?997;1n"]).is_light());
    }

    #[test]
    fn what_never_ends_is_dropped() {
        let long = [b"\x1b]10;".as_slice(), &[b'1'; 100]].concat();
        let mut answers = Answers::default();
        answers.read(&long, &mut Terminal::default());
        assert!(answers.rest.is_empty());
    }
}
