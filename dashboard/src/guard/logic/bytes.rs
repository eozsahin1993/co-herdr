//! What is looked for in a text of any encoding.

use super::{Text, UNKNOWN};
use memchr::memmem;

pub fn is_quote(c: u8) -> bool {
    matches!(c, b'"' | b'\'')
}

/// As [[:space:]] says it.
pub fn is_blank(c: u8) -> bool {
    c.is_ascii_whitespace() || c == b'\x0b'
}

/// In a name of a variable. A digit can't be its first one.
pub fn is_in_name(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

pub fn begins_name(text: &[u8]) -> bool {
    text.first().is_some_and(|&c| is_in_name(c) && !c.is_ascii_digit())
}

/// As long as these go, and what comes after them.
pub fn split(text: &[u8], goes_on: impl Fn(u8) -> bool) -> (&[u8], &[u8]) {
    text.split_at(text.iter().position(|&c| !goes_on(c)).unwrap_or(text.len()))
}

pub fn after(text: &[u8], goes_on: impl Fn(u8) -> bool) -> &[u8] {
    split(text, goes_on).1
}

/// A name with what comes after it, if there is one at the beginning.
pub fn name(text: &[u8]) -> Option<(&[u8], &[u8])> {
    begins_name(text).then(|| split(text, is_in_name))
}

/// The name and the value of `name=value`.
pub fn assignment(word: &[u8]) -> Option<(&[u8], &[u8])> {
    let (name, rest) = name(word)?;
    Some((name, rest.strip_prefix(b"=")?))
}

pub fn has(text: &[u8], one_of: &[&str]) -> bool {
    one_of.iter().any(|part| memmem::find(text, part.as_bytes()).is_some())
}

/// Without the folders before it.
pub fn last_part(path: &[u8]) -> &[u8] {
    path.rsplit(|&c| c == b'/').next().unwrap_or(path)
}

/// What a tool or a script is told as an option: -x and --x, and not - alone.
pub fn is_option(word: &[u8]) -> bool {
    word.len() > 1 && word[0] == b'-'
}

/// Whether it's a - and then one of these letters, and nothing else.
pub fn is_letter_option(word: &[u8], letters: &[u8]) -> bool {
    matches!(word, [b'-', letter] if letters.contains(letter))
}

/// Whether it's a -, some of these letters, or none, and then one of those as its last.
pub fn ends_in(word: &[u8], some: impl Fn(u8) -> bool, last: &[u8]) -> bool {
    matches!(word, [b'-', between @ .., end] if last.contains(end) && between.iter().all(|&c| some(c)))
}

/// What $'...' and printf make of a text: `\n` is the end of a line there, and `\x41` an A.
pub fn unescaped(text: &[u8]) -> Text {
    let (mut said, mut rest) = (Text::new(), text);
    while let Some(at) = rest.iter().position(|&c| c == b'\\').filter(|at| at + 1 < rest.len()) {
        said.extend(&rest[..at]);
        let (c, from) = (rest[at + 1], &rest[at + 1..]);
        let (code, after) = match c {
            b'a' => (7, &from[1..]),
            b'b' => (8, &from[1..]),
            b't' => (9, &from[1..]),
            b'n' => (10, &from[1..]),
            b'v' => (11, &from[1..]),
            b'f' => (12, &from[1..]),
            b'r' => (13, &from[1..]),
            b'e' | b'E' => (27, &from[1..]),
            b'\\' | b'\'' | b'"' | b'?' => (u32::from(c), &from[1..]),
            b'0'..=b'7' => number(from, 3, 8),
            b'x' => number(&from[1..], 2, 16),
            b'u' => number(&from[1..], 4, 16),
            b'U' => number(&from[1..], 8, 16),
            _ => {
                said.extend([b'\\', c]);
                rest = &from[1..];
                continue;
            }
        };
        rest = after;
        let code = if c == b'u' || c == b'U' { code } else { code & 0xff }; // as \440, which has more than fit
        match u8::try_from(code) {
            Ok(0 | UNKNOWN) => {} // they mean something else here
            Ok(code) if code < 128 || c != b'u' && c != b'U' => said.push(code),
            _ => said.extend(char::from_u32(code).unwrap_or('?').to_string().bytes()),
        }
    }
    said.extend(rest);
    said
}

/// The one at the beginning, of so many digits at most, and what comes after it.
fn number(text: &[u8], most: usize, base: u32) -> (u32, &[u8]) {
    let digits: Vec<u32> = text.iter().take(most).map_while(|&c| char::from(c).to_digit(base)).collect();
    (digits.iter().fold(0, |all: u32, digit| all.wrapping_mul(base).wrapping_add(*digit)), &text[digits.len()..])
}
