//! Where a shell waits for a command: how its prompt looks with nothing typed, and whether it still does. A prompt can look like
//! anything, so that is learned from one that surely has nothing in it, and in every doubt something is typed there.

/// The latest lines of a pane, down to the last one with something in it. All numbers are alike, as a prompt can have a clock, and so
/// is any width of space. One that a keyboard hardly types, such as a no-break space, isn't space here: it's something, in doubt.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rows(Vec<String>);

impl Rows {
    pub fn new(text: &str) -> Self {
        let mut rows: Vec<String> = text.lines().map(alike).collect();
        rows.truncate(rows.iter().rposition(|row| !row.is_empty()).map_or(0, |last| last + 1));
        Rows(rows)
    }

    pub fn is_blank(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether something has run there since, given what was there before: the prompt is below that then.
    pub fn has_run_since(&self, before: &Rows) -> bool {
        self.0.len() > before.0.len() && self.0.last() == before.0.last()
    }
}

pub fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t'..='\r')
}

fn alike(line: &str) -> String {
    let mut same = String::with_capacity(line.len());
    for c in line.chars() {
        let c = if is_space(c) { ' ' } else { c };
        let c = if c.is_ascii_digit() { '0' } else { c };
        if !(matches!(c, ' ' | '0') && same.ends_with(c)) {
            same.push(c);
        }
    }
    same.truncate(same.trim_end_matches(' ').len());
    same
}

/// A prompt with nothing typed.
#[derive(Clone, Debug, PartialEq)]
pub struct Empty {
    /// The line where one types, and what is below it, such as a status line.
    rows: Vec<String>,
    /// What is over that line in a new pane, such as what a Mac's own bash says when it starts.
    above: Vec<String>,
}

impl Empty {
    /// Of a new pane as it was, and how it was with an x typed there. None if that doesn't tell which line it's on.
    pub fn learn(before: &Rows, with_x: &Rows) -> Option<Self> {
        if before.0.len() != with_x.0.len() {
            return None;
        }
        let at = before.0.iter().zip(&with_x.0).position(|(was, is)| was != is)?;
        // A line that goes on can look like this too.
        let is_it = is_with_x(&before.0[at], &with_x.0[at]) && before.0[at] != ">" && before.0[at + 1..] == with_x.0[at + 1..];
        is_it.then(|| Empty { rows: before.0[at..].to_vec(), above: before.0[..at].to_vec() })
    }

    /// The one of these lines, without anything above it.
    #[cfg(test)]
    pub fn of(text: &str) -> Self {
        Empty { rows: Rows::new(text).0, above: vec![] }
    }

    #[cfg(test)]
    pub fn rows(&self) -> &[String] {
        &self.rows
    }

    /// Whether that is how the pane ends now.
    pub fn is_in(&self, now: &Rows) -> bool {
        now.0.ends_with(&self.rows)
    }
}

/// Whether that line is that prompt with an x typed in it, at its end or before what it has on the right.
fn is_with_x(prompt: &str, line: &str) -> bool {
    let ends = prompt.char_indices().map(|(at, c)| at + c.len_utf8());
    ends.rev().any(|at| {
        let (left, right) = prompt.split_at(at);
        line.strip_prefix(left).and_then(|typed| typed.strip_suffix(right)).is_some_and(|typed| typed.contains('x'))
    })
}

/// Whether a command that begins like that, and has that in it, was typed in a pane and its shell hasn't read it yet. Then it's the last
/// thing there. Or it has a line for itself, from before the first prompt, and what the shell says while it starts comes below. Once it's
/// read, it's there again, behind a prompt, which can have something on the right too. None if there is no such command.
pub fn is_waiting(text: &str, begins: &str, has: &str) -> Option<bool> {
    let rows: Vec<&str> = text.lines().map(|row| row.trim_end_matches(is_space)).filter(|row| !row.is_empty()).collect();
    let begins_at = |row: &str| row.find(begins).filter(|from| row[*from..].contains(has));
    let (at, from) = rows.iter().enumerate().rev().find_map(|(at, row)| Some((at, begins_at(row)?)))?;
    // An agent that ends can say it too, below a line that leads to it.
    let is_said = at > 0 && rows[at - 1].ends_with(':');
    Some(at + 1 == rows.len() || from == 0 && !is_said)
}

/// Whether all there is in a pane comes from herdr, which typed that command there, and got such an answer: nothing else, but the same
/// prompt before and after, and over the first one what a new pane has there too.
pub fn is_only(text: &str, command: &str, is_answer: impl Fn(&str) -> bool, empty: Option<&Empty>) -> bool {
    let mut rows: Vec<&str> = text.lines().map(|row| row.trim_end_matches(is_space)).collect();
    rows.truncate(rows.iter().rposition(|row| !row.is_empty()).map_or(0, |last| last + 1));
    // It can have been typed before the prompt was there.
    let rows = rows.strip_prefix(&[command]).unwrap_or(&rows);
    let Some(at) = rows.iter().position(|row| row.ends_with(command)) else { return false };
    let (until, after) = rows.split_at(at + 1);
    let Some((said, prompt)) = after.split_first() else { return false };
    // The prompt has as many rows as there are after the answer. What is over the first one is from the start of the shell.
    if !is_answer(said) || prompt.is_empty() || prompt.len() > until.len() {
        return false;
    }
    let (over, typed) = until.split_at(until.len() - prompt.len());
    let is_known = || {
        let above = empty.map_or(&[][..], |empty| &empty.above);
        // There, what is over the line where one types has the other rows of the prompt too.
        above.len() == until.len() - 1 && over.iter().zip(above).all(|(row, known)| alike(row) == *known)
    };
    let bare = typed[typed.len() - 1].strip_suffix(command).unwrap_or_default().trim_end_matches(is_space);
    (over.is_empty() || is_known())
        && !bare.is_empty()
        && bare == prompt[prompt.len() - 1]
        && typed[..typed.len() - 1] == prompt[..prompt.len() - 1]
}
