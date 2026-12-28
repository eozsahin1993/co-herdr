//! Drawing: a line is a list of pieces, each a text with a color, bold and a background.

use crate::mouse::Target;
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
    /// Where a click on it goes. That of a line's first piece is for the whole line.
    target: Option<Target>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Style {
    color: Option<Rgb>,
    bold: bool,
    back: Option<Rgb>,
    /// Only where it can be clicked: not in what is printed.
    underlined: bool,
    /// Whether herdr is told of the page it links to, too.
    linked: bool,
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

    /// A click on it goes there.
    pub fn to(mut self, target: Option<Target>) -> Self {
        self.target = target;
        self
    }

    /// The same, and it looks like it.
    pub fn link(mut self, target: Option<Target>) -> Self {
        self.style.underlined = target.is_some();
        self.style.linked = matches!(target, Some(Target::Page(_)));
        self.to(target)
    }

    /// It's on a line that moves: herdr draws all of its screen again for each change of a line with a link.
    pub fn moving(mut self) -> Self {
        self.style.linked = false;
        self
    }
}

/// Text in the terminal's own color.
pub fn plain(text: impl Into<String>) -> Piece {
    Piece { text: text.into(), style: Style::default(), target: None }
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

/// Where a click on that column of a line goes, from 0: as its piece there says, or else as the line does.
pub fn hit(line: &[Piece], col: i64) -> Option<&Target> {
    let mut end = 0;
    let piece = line.iter().find(|piece| {
        end += fit(&piece.text, i64::MAX).1;
        col < end
    });
    piece.and_then(|piece| piece.target.as_ref()).or(line.first()?.target.as_ref())
}

/// One line cut to the pane's width, with the page of what links to one. Neighbours in one style are one run.
fn runs(line: &[Piece], cols: i64) -> Vec<(String, Style, Option<&str>)> {
    let (mut runs, mut room) = (Vec::<(String, Style, Option<&str>)>::new(), cols);
    for piece in line {
        let (text, used) = fit(&piece.text, room);
        if text.is_empty() {
            continue;
        }
        room -= used;
        let page = match &piece.target {
            Some(Target::Page(url)) if piece.style.linked => Some(url.as_str()),
            _ => None,
        };
        match runs.last_mut() {
            Some((before, style, link)) if *style == piece.style && *link == page => before.push_str(text),
            _ => runs.push((text.to_owned(), piece.style, page)),
        }
    }
    runs
}

pub fn paint_plain(line: &[Piece], cols: i64) -> String {
    let text: String = runs(line, cols).into_iter().map(|(text, ..)| text).collect();
    text.trim_end().to_owned()
}

/// To print it.
pub fn paint(line: &[Piece], cols: i64) -> String {
    styled(line, cols, false)
}

fn styled(line: &[Piece], cols: i64, live: bool) -> String {
    let mut out = String::new();
    for (mut text, Style { color, bold, back, underlined, .. }, page) in runs(line, cols) {
        // A link of the terminal's own (OSC 8): herdr opens it with Ctrl-click, on the computer of whoever clicks.
        if let Some(url) = page.filter(|_| live) {
            text = format!("\x1b]8;;{url}\x1b\\{text}\x1b]8;;\x1b\\");
        }
        let mut codes = Vec::new();
        if bold {
            codes.push("1".to_owned());
        }
        if underlined && live {
            codes.push("4".to_owned());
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
        out.push_str(&format!("\x1b[{};1H\x1b[0m{}", i + 1, styled(line, cols, true)));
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
    fn a_click_goes_where_its_piece_or_its_line_says() {
        let (lead, page) = (Target::Agent("p1".to_owned()), Target::Page("https://x".to_owned()));
        let line = vec![plain("日本").to(Some(lead.clone())), plain(" a "), plain("#12").link(Some(page.clone())), plain(" b")];
        let at = |col| hit(&line, col);
        assert!([0, 3, 4, 6, 10, 11, 99].iter().all(|&col| at(col) == Some(&lead)), "the end of the row too");
        assert!([7, 8, 9].iter().all(|&col| at(col) == Some(&page)));
        assert_eq!(hit(&line[1..], 1), None);
        assert_eq!(hit(&[], 0), None);
        // Only what can be clicked is underlined.
        assert!(
            changes(std::slice::from_ref(&line), None, 80, 24).contains("\x1b[4m\x1b]8;;https://x\x1b\\#12\x1b]8;;\x1b\\\x1b[0m")
        );
        assert!(!paint(&line, 80).contains("\x1b"));
        let moving = vec![plain("#12").link(Some(page)).moving()];
        assert_eq!(hit(&moving, 0), hit(&line, 7));
        assert!(changes(&[moving], None, 80, 24).contains("\x1b[4m#12"));
    }

    #[test]
    fn wide_and_combining_characters_are_measured() {
        assert_eq!(fit("日本語", 5), ("日本", 4));
        assert_eq!(fit("e\u{301}x", 1), ("e\u{301}", 1));
        assert_eq!(fit("abc", 0), ("", 0));
        assert_eq!(clean("a\x1b[31m\u{200d}\u{a0}é🟢"), "a[31mé🟢");
    }
}
