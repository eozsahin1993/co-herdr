//! What topic.sh is told to write down, and with which words.

/// The words of the user are kept up to that many bytes.
const MOST: usize = 600;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call {
    /// What is written down.
    Told,
    Review,
    Merge,
    Unreview,
    Hold,
    Release,
    Waits,
    Go,
}

/// `many`: how many words there are, with the branch and that one.
pub fn call(what: &str, many: usize) -> Option<Call> {
    Some(match (what, many) {
        ("", 1) => Call::Told,
        ("review", _) => Call::Review,
        ("merge", _) => Call::Merge,
        ("unreview", 2) => Call::Unreview,
        ("hold", _) => Call::Hold,
        ("release", 2) => Call::Release,
        ("waits", 3) => Call::Waits,
        ("go", 2) => Call::Go,
        _ => return None,
    })
}

/// On one line, and not too long.
pub fn kept(words: &str) -> String {
    let words = words.replace(['\r', '\n', '\t'], " ");
    if words.len() <= MOST {
        return words;
    }
    let end = (0..=MOST).rev().find(|end| words.is_char_boundary(*end)).unwrap_or_default();
    format!("{}...", &words[..end])
}

/// Whether there is anything but blanks and punctuation, in any alphabet, or a thumbs-up. Not the example from a manual, such as
/// '<their words>'.
pub fn has_words(words: &str) -> bool {
    let is_none = |c: char| c.is_ascii_punctuation() || matches!(c, ' ' | '\t'..='\r');
    let is_example = words.len() > 1 && words.starts_with('<') && words.ends_with('>');
    !is_example && !words.chars().all(is_none)
}
