//! The keys that are pressed in a pane, from what the terminal sends.

/// A key, or a click in the table that stands for something else than going somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    Tab,
    Enter,
    Esc,
    Back,
    Char(char),
    /// That row of the table.
    Row(usize),
    /// An arrow beside its value: that many values on.
    Flip(usize, i64),
    /// That value of the chosen row, by its place among those it can have.
    Pick(usize),
    /// To type a value.
    Type,
    /// Whether what is changed is for all projects.
    All(bool),
}

/// What comes after it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Then {
    Nothing,
    Draw,
    End,
}

/// What the terminal sent so far.
#[derive(Default)]
pub struct Keyboard {
    /// The start of a sequence or a character whose end is still to come.
    rest: Vec<u8>,
}

/// More than that without an end is no sequence.
const LONGEST: usize = 256;

impl Keyboard {
    /// The keys in these bytes. The mouse's sequences and what the terminal answers are none.
    pub fn read(&mut self, bytes: &[u8]) -> Vec<Press> {
        self.rest.extend(bytes);
        let (mut at, mut keys) = (0, Vec::new());
        while at < self.rest.len() {
            let Some((key, length)) = next(&self.rest[at..]) else { break };
            keys.extend(key);
            at += length;
        }
        if self.rest.len() - at > LONGEST {
            at = self.rest.len();
        }
        self.rest.drain(..at);
        keys
    }
}

/// The first key, if it is one, and how many bytes that took. None if its end is still to come.
fn next(bytes: &[u8]) -> Option<(Option<Press>, usize)> {
    let arrow = |letter: u8| match letter {
        b'A' => Some(Press::Up),
        b'B' => Some(Press::Down),
        b'C' => Some(Press::Right),
        b'D' => Some(Press::Left),
        b'Z' => Some(Press::Tab), // with Shift: there are only two to go between
        _ => None,
    };
    match bytes {
        // A terminal sends a sequence at once, so a lone one is the key.
        [0x1b] | [0x1b, 0x1b, ..] => Some((Some(Press::Esc), 1)),
        [0x1b, b'[', rest @ ..] => {
            let end = rest.iter().position(|byte| (0x40..=0x7e).contains(byte))?;
            Some((arrow(rest[end]), end + 3))
        }
        [0x1b, b'O'] => None,
        [0x1b, b'O', letter, ..] => Some((arrow(*letter), 3)),
        // An answer, which ends with a bell or with Esc and a backslash.
        [0x1b, b']' | b'P' | b'_' | b'^', rest @ ..] => {
            let end = rest.iter().position(|byte| [0x07, 0x1b].contains(byte))?;
            let long = if rest[end] == 0x07 { 1 } else { 2 };
            (rest.len() >= end + long).then_some((None, 2 + end + long))
        }
        [0x1b, rest @ ..] => Some((None, 1 + character(rest)?.1)), // with Alt
        [b'\r' | b'\n', ..] => Some((Some(Press::Enter), 1)),
        [b'\t', ..] => Some((Some(Press::Tab), 1)),
        [0x7f | 0x08, ..] => Some((Some(Press::Back), 1)),
        [0..=0x1f, ..] => Some((None, 1)),
        _ => character(bytes).map(|(c, length)| (c.map(Press::Char), length)),
    }
}

/// The first character and its length, without one if these bytes are none.
fn character(bytes: &[u8]) -> Option<(Option<char>, usize)> {
    let length = match bytes.first()? {
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf7 => 4,
        _ => 1,
    };
    let c = std::str::from_utf8(bytes.get(..length)?).ok().and_then(|text| text.chars().next());
    Some((c, if c.is_some() { length } else { 1 }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Press::*;

    fn keys(sent: &str) -> Vec<Press> {
        Keyboard::default().read(sent.as_bytes())
    }

    #[test]
    fn keys_are_read_and_nothing_else() {
        assert_eq!(keys("\x1b[A\x1b[B\x1bOC\x1b[1;2D"), [Up, Down, Right, Left]);
        assert_eq!(keys("\t\x1b[Z\r\n\x7f"), [Tab, Tab, Enter, Enter, Back]);
        assert_eq!(keys("uä日"), [Char('u'), Char('ä'), Char('日')]);
        assert_eq!(keys("\x1b"), [Esc]);
        assert_eq!(keys("\x1b\x1b[A"), [Esc, Up]);
        // The mouse, what a terminal says of its colors, F5, Alt and Ctrl.
        assert_eq!(keys("\x1b[<0;7;4M\x1b[<0;7;4m\x1b[?997;1n\x1b]11;rgb:1a/1b/26\x1b\\\x1b]4;1;rgb:f7/76/8e\x07"), []);
        assert_eq!(keys("\x1b[15~\x1bq\x1bä\x01x"), [Char('x')]);
    }

    #[test]
    fn a_key_can_come_in_pieces() {
        let mut keyboard = Keyboard::default();
        assert_eq!(keyboard.read(b"\x1b["), []);
        assert_eq!(keyboard.read(b"C\xc3"), [Right]);
        assert_eq!(keyboard.read(b"\xa4"), [Char('ä')]);
        assert_eq!(keyboard.read(b"\x1b]11;rgb:1a/1"), []);
        assert_eq!(keyboard.read(b"b/26\x1b"), []);
        assert_eq!(keyboard.read(b"\\q"), [Char('q')]);
        keyboard.read(&[b"\x1b]".as_slice(), &[b'1'; 300]].concat());
        assert!(keyboard.rest.is_empty(), "it keeps no more than a sequence can have");
        assert_eq!(keyboard.read(b"\xff\xc3x"), [Char('x')], "bytes that are no text");
    }
}
