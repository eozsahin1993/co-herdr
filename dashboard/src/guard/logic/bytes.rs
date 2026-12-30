//! What is looked for in a text of any encoding.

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
