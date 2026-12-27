//! Drawing: a line is a list of pieces, each a text with a color, bold and a background.

use crate::unicode;

pub type Rgb = (u8, u8, u8);
pub type Line = Vec<Piece>;

/// What light is mixed from.
pub const WHITE: Rgb = (255, 255, 255);

/// The colors a frame is drawn in.
#[derive(Clone, Copy)]
pub struct Palette {
    pub text: Rgb,
    pub dim: Rgb,
    pub off: Rgb,
    pub track: Rgb,
    pub ink: Rgb,
    pub green: Rgb,
    pub blue: Rgb,
    pub pink: Rgb,
    pub yellow: Rgb,
    pub orange: Rgb,
    pub red: Rgb,
}

/// For herdr's theme `terminal`. With any other, theme.rs has the theme's in their place.
pub const OWN: Palette = Palette {
    text: (215, 218, 230),
    dim: (110, 115, 140),
    off: (60, 64, 84),
    track: (50, 53, 70),
    ink: (20, 22, 30),
    green: (90, 220, 130),
    blue: (80, 140, 250),
    pink: (245, 110, 190),
    yellow: (255, 200, 80),
    orange: (255, 190, 90),
    red: (255, 85, 85),
};

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    text: String,
    style: Style,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Style {
    color: Option<Rgb>,
    bold: bool,
    back: Option<Rgb>,
}

impl Piece {
    pub fn bold(mut self) -> Self {
        self.style.bold = true;
        self
    }

    pub fn on(mut self, back: Rgb) -> Self {
        self.style.back = Some(back);
        self
    }
}

/// Text in the terminal's own color.
pub fn plain(text: impl Into<String>) -> Piece {
    Piece { text: text.into(), style: Style::default() }
}

pub fn s(text: impl Into<String>, color: Rgb) -> Piece {
    let mut piece = plain(text);
    piece.style.color = Some(color);
    piece
}

pub fn pill(color: Rgb, text: &str, ink: Rgb) -> Piece {
    s(format!(" {text} "), ink).bold().on(color)
}

pub fn mix(a: Rgb, b: Rgb, k: f64) -> Rgb {
    let one = |x: u8, y: u8| (f64::from(x) + (f64::from(y) - f64::from(x)) * k) as u8;
    (one(a.0, b.0), one(a.1, b.1), one(a.2, b.2))
}

/// Titles and names come from outside: no escape sequences from them.
pub fn clean(text: &str) -> String {
    text.chars().filter(|&c| unicode::printable(c)).collect()
}

/// The part of text that fits in that many columns, and its width.
pub fn fit(text: &str, room: i64) -> (&str, i64) {
    let mut used = 0;
    for (at, c) in text.char_indices() {
        let wide = unicode::width(c);
        if used + wide > room {
            return (&text[..at], used);
        }
        used += wide;
    }
    (text, used)
}

/// The first characters of text, at most that many.
pub fn first(text: &str, count: i64) -> String {
    text.chars().take(count.max(0) as usize).collect()
}

pub fn length(text: &str) -> i64 {
    text.chars().count() as i64
}

/// One line cut to the pane's width. Neighbours in one style are one run.
fn runs(line: &[Piece], cols: i64) -> Vec<(String, Style)> {
    let (mut runs, mut room) = (Vec::<(String, Style)>::new(), cols);
    for piece in line {
        let (text, used) = fit(&piece.text, room);
        if text.is_empty() {
            continue;
        }
        room -= used;
        match runs.last_mut() {
            Some((before, style)) if *style == piece.style => before.push_str(text),
            _ => runs.push((text.to_owned(), piece.style)),
        }
    }
    runs
}

pub fn paint_plain(line: &[Piece], cols: i64) -> String {
    let text: String = runs(line, cols).into_iter().map(|(text, _)| text).collect();
    text.trim_end().to_owned()
}

pub fn paint(line: &[Piece], cols: i64) -> String {
    let mut out = String::new();
    for (text, Style { color, bold, back }) in runs(line, cols) {
        let mut codes = Vec::new();
        if bold {
            codes.push("1".to_owned());
        }
        if let Some((r, g, b)) = color {
            codes.push(format!("38;2;{r};{g};{b}"));
        }
        if let Some((r, g, b)) = back {
            codes.push(format!("48;2;{r};{g};{b}"));
        }
        if codes.is_empty() {
            out.push_str(&text);
        } else {
            out.push_str(&format!("\x1b[{}m{text}\x1b[0m", codes.join(";")));
        }
    }
    out
}

/// What turns the last frame, or None after a new size, into this one: only the lines that changed,
/// and nothing if none did. A line is written over the old one and only what is left behind it is
/// erased, and the terminal shows it all at once (synchronized output), so it never flickers.
pub fn changes(lines: &[Line], before: Option<&[Line]>, cols: i64, rows: i64) -> String {
    let mut out = String::new();
    for (i, line) in lines.iter().enumerate() {
        if before.and_then(|before| before.get(i)) == Some(line) {
            continue;
        }
        out.push_str(&format!("\x1b[{};1H\x1b[0m{}", i + 1, paint(line, cols)));
        // After a full line the cursor is still on its last column, and would erase that.
        let whole: String = line.iter().map(|piece| piece.text.as_str()).collect();
        if fit(&whole, cols).1 < cols {
            out.push_str("\x1b[0m\x1b[K");
        }
    }
    if (lines.len() as i64) < before.map_or(rows, |before| before.len() as i64) {
        out.push_str(&format!("\x1b[{};1H\x1b[0m\x1b[J", lines.len() + 1));
    }
    if out.is_empty() {
        out
    } else {
        format!("\x1b[?2026h{out}\x1b[?2026l")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLS: usize = 20;
    const ROWS: usize = 6;
    type Screen = Vec<Vec<char>>;

    /// The screen after each piece of out, as a terminal of that size would have it.
    fn play(out: &str, mut screen: Screen) -> Vec<Screen> {
        let (mut row, mut col, mut rest, mut seen) = (0, 0, out, Vec::new());
        while let Some(c) = rest.chars().next() {
            if c != '\x1b' {
                screen[row][col] = c;
                col += 1;
                rest = &rest[c.len_utf8()..];
            } else {
                let end = rest.find(|c: char| c.is_ascii_alphabetic()).unwrap();
                let (code, kind) = (&rest[2..end], rest.as_bytes()[end]);
                match kind {
                    b'H' => {
                        row = code.strip_suffix(";1").unwrap().parse::<usize>().unwrap() - 1;
                        col = 0;
                    }
                    b'J' | b'K' => {
                        // After a full line the cursor stays on the last column.
                        screen[row][col.min(COLS - 1)..].fill(' ');
                        if kind == b'J' {
                            screen[row + 1..].iter_mut().for_each(|line| line.fill(' '));
                        }
                    }
                    _ => {}
                }
                rest = &rest[end + 1..];
            }
            seen.push(screen.clone());
        }
        seen
    }

    fn frame(lines: &[&str]) -> Vec<Line> {
        lines.iter().map(|&line| if line.is_empty() { vec![] } else { vec![s(line, (1, 2, 3))] }).collect()
    }

    fn text(lines: &[Line]) -> Screen {
        let mut screen = vec![vec![' '; COLS]; ROWS];
        for (row, line) in screen.iter_mut().zip(lines) {
            for (cell, c) in row.iter_mut().zip(line.iter().flat_map(|piece| piece.text.chars())) {
                *cell = c;
            }
        }
        screen
    }

    // A line that is erased before it's written again flickers: herdr can show what is in between.
    #[test]
    fn a_redraw_never_shows_a_line_missing_or_cut() {
        let (x, y, z) = ("x".repeat(20), "y".repeat(20), "z".repeat(25));
        let frames = [
            frame(&["a title", "", "tokens 10", &x]),
            frame(&["a title", "", "tokens 9", &y]),
            frame(&["a title", &z, "tokens 9"]),
            frame(&["a longer title", "z", "", "", "w", "last"]),
        ];
        for old in &frames {
            for new in &frames {
                let out = changes(new, Some(old), COLS as i64, ROWS as i64);
                if old == new {
                    assert_eq!(out, "");
                    continue;
                }
                assert!(out.starts_with("\x1b[?2026h") && out.ends_with("\x1b[?2026l"), "{out:?}");
                assert_eq!(out.matches("\x1b[?2026").count(), 2, "{out:?}");
                let (before, after) = (text(old), text(new));
                let screens = play(&out, before.clone());
                for screen in &screens {
                    for r in 0..ROWS {
                        // Each character is the old one or the new one, never a gap.
                        for c in 0..COLS {
                            assert!([before[r][c], after[r][c]].contains(&screen[r][c]), "{old:?} {new:?} {:?}", screen[r]);
                        }
                    }
                }
                assert_eq!(screens.last(), Some(&after));
                for r in (0..old.len().min(new.len())).filter(|&r| old[r] == new[r]) {
                    assert!(!out.contains(&format!("\x1b[{};1H", r + 1)), "an unchanged line was written again");
                }
                // After a new size anything can be there.
                let screens = play(&changes(new, None, COLS as i64, ROWS as i64), vec![vec!['#'; COLS]; ROWS]);
                assert_eq!(screens.last(), Some(&after));
            }
        }
    }

    #[test]
    fn wide_and_combining_characters_are_measured() {
        assert_eq!(fit("日本語", 5), ("日本", 4));
        assert_eq!(fit("e\u{301}x", 1), ("e\u{301}", 1));
        assert_eq!(fit("abc", 0), ("", 0));
        assert_eq!(clean("a\x1b[31m\u{200d}\u{a0}é🟢"), "a[31mé🟢");
    }
}
