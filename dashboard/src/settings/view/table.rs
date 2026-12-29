//! How the table to change the settings in looks.

use crate::press::Press;
use crate::settings::logic::table::{Done, From, Note, State, What};
use crate::ui::draw::{fit, length, plain, s, Line, Piece, Rgb};
use crate::ui::theme::Palette;

/// Where the parts of a row start, in a pane of that width.
struct Columns {
    narrow: bool,
    part: i64,
    value: i64,
    from: i64,
}

fn columns(cols: i64) -> Columns {
    if cols < 80 {
        Columns { narrow: true, part: 14, value: 22, from: 43 }
    } else {
        Columns { narrow: false, part: 15, value: 23, from: 48 }
    }
}

fn width(line: &[Piece]) -> i64 {
    line.iter().map(Piece::width).sum()
}

fn pad(line: &mut Line, to: i64) {
    line.push(plain(" ".repeat((to - width(line)).max(0) as usize)));
}

/// Cut to that width, and marked if it was.
fn cut(text: &str, room: i64) -> String {
    if fit(text, i64::MAX).1 <= room {
        text.to_owned()
    } else {
        format!("{}…", fit(text, room - 1).0)
    }
}

/// In lines of at most that width, broken between words, or in one that is longer.
fn wrap(text: &str, room: i64) -> Vec<String> {
    let (mut lines, mut line, room) = (Vec::new(), String::new(), room.max(8));
    for word in text.split_whitespace() {
        if !line.is_empty() && fit(&line, i64::MAX).1 + 1 + fit(word, i64::MAX).1 > room {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        let mut rest = word;
        while fit(rest, i64::MAX).1 > room {
            let start = fit(rest, room).0;
            lines.push(start.to_owned());
            rest = &rest[start.len()..];
        }
        line.push_str(rest);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// What is changed, and with it what comes from there: this project is blue, and all of them are purple.
fn whose(all: bool, p: &Palette) -> Rgb {
    if all {
        p.pink
    } else {
        p.blue
    }
}

fn title(state: &State, cols: i64, p: &Palette) -> Line {
    let tab = |text: &str, all: bool| {
        let text = format!(" {text} ");
        let piece = if all == state.all { s(text, p.ink).bold().on(whose(all, p)) } else { s(text, p.dim).on(p.track) };
        piece.key(Press::All(all))
    };
    let mut title = vec![plain("Settings for ").bold()];
    if let Some(project) = &state.content.project {
        title.extend([tab(&cut(project, (cols - 30).max(6)), false), plain(" ")]);
    }
    title.push(tab("all projects", true));
    title
}

/// `named` is whether it says whose it is: only the first row in sight of a role does.
fn line(state: &State, at: usize, named: bool, cols: i64, p: &Palette) -> Line {
    let (row, all, on) = (&state.content.rows[at], state.all, at == state.at);
    let (columns, mine, from) = (columns(cols), whose(all, p), row.from(all));
    let bold = |piece: Piece, bold: bool| if bold { piece.bold() } else { piece };
    let mut line = vec![s(if on { "▌" } else { " " }, mine).key(Press::Row(at)), plain(" ")];
    if named || row.part.is_empty() {
        line.push(bold(plain(&row.label), on));
    }
    if !row.part.is_empty() {
        pad(&mut line, columns.part);
        line.push(if on { plain(&row.part).bold() } else { s(&row.part, p.dim) });
    }
    pad(&mut line, columns.value);

    let typing = state.typing.as_ref().filter(|_| on);
    let changes = row.changes(all);
    let arrow = |text: &str, by| if on { s(text, mine).bold() } else { s(text, p.off) }.key(Press::Flip(at, by));
    let words = match from {
        From::Each => "set in each project".to_owned(),
        _ => state.words(row, row.value(all), all),
    };
    let says_default = words.starts_with("default");
    // Where it's from fits behind most values. A longer one is cut, as far as something is there.
    let blank = typing.is_some() || !changes || from == From::Default && says_default && row.own.is_none();
    let room = if blank { cols } else { cols.min(columns.from - 1) } - columns.value - 4;
    if let Some(text) = typing {
        let mut tail = text.as_str();
        while fit(tail, i64::MAX).1 > room - 1 {
            tail = &tail[tail.chars().next().map_or(0, char::len_utf8)..];
        }
        line.extend([arrow("‹ ", 0), plain(tail).bold(), s("█", p.text), arrow(" ›", 0)]);
    } else {
        let own = matches!((from, all), (From::Project, false) | (From::All, true));
        let quiet = !on && (matches!(from, From::Default | From::Each) || !changes);
        let value = cut(&words, room);
        let value = match () {
            () if row.wrong(all) => s(value, p.red),
            () if quiet => s(value, p.dim),
            () => plain(value),
        };
        if changes {
            line.extend([arrow("‹ ", -1), bold(value, own), arrow(" ›", 1)]);
        } else {
            line.extend([plain("  "), value]);
        }
    }

    if typing.is_none() {
        let words = |from| match (from, columns.narrow) {
            (From::Project, false) => "this project",
            (From::Project, true) => "here",
            (From::All, false) => "all projects",
            (From::All, true) => "all",
            (From::Default, _) if !says_default && changes => "default",
            _ => "",
        };
        let color = match from {
            From::Project => whose(false, p),
            From::All if all => whose(true, p),
            _ => p.dim,
        };
        let mut behind = vec![s(words(from), color)];
        // What else there is to know, as far as there's room for it.
        let more = match (from, &row.own, &state.content.project) {
            (From::Project, ..) if !row.is("alone") && !row.is("own-wrong") => {
                Some((format!("others: {}", row.shown(row.plain(false))), p.dim))
            }
            (From::All | From::Default, Some(own), Some(project)) if all => {
                Some((format!("{project} has its own: {}", row.shown(own)), whose(false, p)))
            }
            _ => None,
        };
        if let Some((more, color)) = more.filter(|_| !columns.narrow) {
            if width(&behind) > 0 {
                behind.push(s(" · ", p.dim));
            }
            behind.push(s(more, color));
            if columns.from + width(&behind) > cols {
                behind.truncate(1);
            }
        }
        if width(&behind) > 0 && columns.from + width(&behind) <= cols {
            pad(&mut line, columns.from);
            line.extend(behind);
        }
    }
    if on {
        pad(&mut line, cols);
        line = line.into_iter().map(|piece| piece.on(p.track)).collect();
    }
    line
}

pub fn said(Done { what, project, was }: &Done) -> String {
    let place = project.as_deref().unwrap_or("all projects");
    match what {
        What::AsItWas => format!("Saved for {place}, as it was."),
        What::Follows => format!("Saved: {place} follows all projects again. It was {was}."),
        What::Changed => format!("Saved for {place}. It was {was}."),
        What::Undone => format!("Undone for {place}: it's {was} again."),
    }
}

/// Below the table: what the chosen row can be, what it does, from when a change counts, and what was just saved.
fn block(state: &State, cols: i64, p: &Palette) -> Vec<Line> {
    let (row, all) = (state.row(), state.all);
    let value = row.value(all);
    let mut block = Vec::new();
    let mut strip = vec![plain(" ")];
    let mut offer = |text: &str, on: bool, to: Press| {
        let text = format!(" {text} ");
        if width(&strip) + fit(&text, i64::MAX).1 > cols {
            block.push(std::mem::replace(&mut strip, vec![plain(" ")]));
        }
        strip.push(if on { plain(text).bold().on(p.off) } else { s(text, p.dim).key(to) });
    };
    if row.from(all) != From::Each {
        for (place, choice) in row.choices.iter().enumerate() {
            offer(&choice.shown, state.typing.is_none() && choice.value == value, Press::Pick(place));
        }
        if row.typed.is_some() {
            if !row.choices.iter().any(|choice| choice.value == value) && state.typing.is_none() {
                offer(&cut(value, cols - 12), true, Press::Type);
            }
            offer("other…", state.typing.is_some(), Press::Type);
        }
    }
    block.push(strip);

    let mut say = |text: &str, mark: &str, color: Option<Rgb>| {
        for (i, part) in wrap(text, cols - 3 - length(mark)).into_iter().enumerate() {
            let part = format!("  {}{part}", if i == 0 { mark.to_owned() } else { " ".repeat(mark.chars().count()) });
            block.push(vec![color.map_or_else(|| plain(&part), |color| s(&part, color))]);
        }
    };
    let help = row.choices.iter().find(|choice| choice.value == value).map_or(&row.help, |choice| &choice.help);
    match (&state.typing, &row.typed) {
        (Some(_), Some((_, help))) => say(help, "", None),
        _ if row.wrong(all) => {
            say(help, "", None);
            say(&format!("{value} is wrong here. It can be {}.", row.values), "", Some(p.red));
        }
        _ if row.from(all) == From::Each => {
            say(&format!("{} It's set in each project, never for all at once.", row.help), "", None)
        }
        _ => say(help, "", None),
    }
    let changed = state.note.is_some() && state.is_noted();
    let when = if state.start { "Counts from the start." } else { &row.when };
    let when = match (&state.note, &row.own, &state.content.project) {
        _ if row.from(all) == From::Each => String::new(),
        (Some(Note::Warned(_, warning)), ..) => warning.clone(),
        (_, Some(_), Some(project)) if all => {
            let but = format!("{}, but not in {project}, which has its own.", when.trim_end_matches('.'));
            if fit(&but, i64::MAX).1 <= cols - 3 {
                but
            } else {
                when.to_owned()
            }
        }
        _ => when.to_owned(),
    };
    let stands_out = matches!(state.note, Some(Note::Warned(..))) || changed && row.is("restart") && !state.start;
    say(&when, "", Some(if stands_out { p.yellow } else { p.dim }));
    match (&state.failed, &state.note) {
        (Some((why, _)), _) => say(why, "✗ ", Some(p.red)),
        (_, Some(Note::Saving)) => say("Saving…", "", Some(p.dim)),
        (_, Some(Note::Saved(done) | Note::Warned(done, _))) => say(&said(done), "✓ ", Some(p.green)),
        _ => {}
    }
    if !columns(cols).narrow {
        block.resize(block.len().max(4), Vec::new()); // so that nothing below it moves
    }
    block
}

fn keys(state: &State, cols: i64, p: &Palette) -> Vec<Line> {
    let row = state.row();
    let mut keys: Vec<(&str, String, Option<Press>)> = Vec::new();
    if state.typing.is_some() {
        keys.push(("enter", "save".to_owned(), Some(Press::Enter)));
        keys.push(("esc", "leave it as it was".to_owned(), Some(Press::Esc)));
    } else {
        if state.start {
            keys.push(("enter", "start".to_owned(), Some(Press::Enter)));
        }
        keys.push(("↑↓", "choose".to_owned(), None));
        if row.changes(state.all) {
            keys.push(("←→", "change".to_owned(), None));
            if let Some((what, _)) = &row.typed {
                keys.push((if state.start { "t" } else { "enter" }, format!("type {what}"), Some(Press::Type)));
            }
        }
        if !state.changes.is_empty() {
            keys.push(("u", "undo".to_owned(), Some(Press::Char('u'))));
        }
        if let Some(project) = &state.content.project {
            let other = if state.all { format!("only {}", cut(project, 24)) } else { "all projects".to_owned() };
            keys.push(("tab", other, Some(Press::Tab)));
        }
        keys.push(("q", if state.start { "start nothing" } else { "done" }.to_owned(), Some(Press::Char('q'))));
    }
    let gap = if columns(cols).narrow { 2 } else { 3 };
    let (mut lines, mut line) = (Vec::new(), vec![plain("  ")]);
    for (key, does, to) in keys {
        if width(&line) + length(key) + 1 + length(&does) > cols && line.len() > 1 {
            lines.push(std::mem::replace(&mut line, vec![plain("  ")]));
        }
        line.extend([plain(key).bold().key(to), s(format!(" {does}"), p.dim).key(to), plain(" ".repeat(gap))]);
    }
    lines.push(line);
    lines
}

/// The user's own rules, which are only shown. For all projects, without those of this one.
fn rules(state: &State, cols: i64, p: &Palette) -> Vec<Line> {
    let columns = columns(cols);
    let mut lines = Vec::new();
    for (all, text) in state.content.rules.iter().filter(|(all, _)| *all || !state.all) {
        for (i, part) in wrap(text, columns.from.min(cols) - 4).into_iter().enumerate() {
            let mut line = vec![plain("  "), plain(part)];
            if i == 0 && columns.from + 4 <= cols {
                pad(&mut line, columns.from);
                let words = match (all, columns.narrow) {
                    (true, false) => "all projects",
                    (true, true) => "all",
                    (false, false) => "this project",
                    (false, true) => "here",
                };
                line.push(s(words, if *all && !state.all { p.dim } else { whose(*all, p) }));
            }
            lines.push(line);
        }
    }
    if !lines.is_empty() {
        lines.insert(0, vec![plain("rules").bold()]);
        lines.push(vec![s(cut("  To change a rule, tell the coordinator.", cols), p.dim)]);
    }
    lines
}

pub fn frame(state: &State, (cols, rows): (i64, i64), p: &Palette) -> Vec<Line> {
    let (block, keys, rows) = (block(state, cols, p), keys(state, cols, p), rows.max(1));
    let count = state.content.rows.len();
    // An empty line between the groups: before the roles, and after them.
    let starts = |at: usize| at > 0 && state.content.rows[at].part.is_empty() != state.content.rows[at - 1].part.is_empty();
    let groups = (0..count).filter(|&at| starts(at)).count();
    let intro = match (state.lost, state.start) {
        (true, _) => Some("No project was found here, so this is only what counts for all projects."),
        (_, true) => Some("This is how it will work here. Change what you like now, or later with heel settings."),
        _ => None,
    };
    let intro = intro.map_or_else(Vec::new, |intro| wrap(intro, cols - 3));
    // In a short pane the empty lines go first, and then the table scrolls. Who sees this for the first time has to
    // know what it is, though.
    let rest = 1 + block.len() + keys.len();
    let says_intro = rows as usize >= rest + intro.len() + 5;
    let rest = rest + if says_intro { intro.len() } else { 0 };
    let mut spare = (rows as usize).saturating_sub(rest + count);
    let mut fits = |lines: usize| {
        let there = spare >= lines;
        spare -= if there { lines } else { 0 };
        there
    };
    let (above_block, below_title, above_keys) = (fits(1), fits(1), fits(1));
    let between = fits(groups);
    let seen = (rows as usize).saturating_sub(rest).clamp(1, count);
    let first = (state.at + 1 + seen / 2).min(count).saturating_sub(seen).min(state.at);

    let mut out = vec![title(state, cols, p)];
    out.extend(intro.iter().filter(|_| says_intro).map(|line| vec![s(line, p.dim)]));
    let air = |out: &mut Vec<Line>, there: bool| out.extend(there.then(Vec::new));
    air(&mut out, below_title);
    for at in first..first + seen {
        air(&mut out, between && starts(at));
        let named = at == first || starts(at) || state.content.rows[at].label != state.content.rows[at - 1].label;
        out.push(line(state, at, named, cols, p));
    }
    air(&mut out, above_block);
    out.extend(block);
    air(&mut out, above_keys);
    out.extend(keys);
    // The rules have what is left, if that is enough for one.
    let (rules, left) = (rules(state, cols, p), (rows - out.len() as i64 - 1).max(0) as usize);
    if !rules.is_empty() && between && left >= 3 {
        out.push(Vec::new());
        let (all, last) = (rules.len() <= left, left - 1);
        out.extend(rules.into_iter().take(if all { left } else { last }));
        if !all {
            out.push(vec![s(cut("  … all of them: heel settings --once", cols), p.dim)]);
        }
    }
    out.truncate(rows as usize);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::logic::rows::{Choice, Content, Row};
    use crate::ui::draw::paint_plain;
    use crate::ui::theme::OWN;

    #[test]
    fn a_made_up_table_is_drawn_and_a_narrow_one_says_less() {
        let choice = |value: &str| Choice { value: value.to_owned(), shown: value.to_owned(), help: format!("It's {value}.") };
        let row = Row {
            key: "Size".to_owned(),
            label: "Size".to_owned(),
            own: Some("big".to_owned()),
            default: "small".to_owned(),
            when: "Counts at once.".to_owned(),
            choices: ["small", "big"].map(choice).to_vec(),
            ..Row::default()
        };
        let done = |what| Done { what, project: Some("shop".to_owned()), was: "small".to_owned() };
        let state = State {
            content: Content { project: Some("shop".to_owned()), rows: vec![row], ..Content::default() },
            note: Some(Note::Saved(done(What::Changed))),
            noted: ("Size".to_owned(), false),
            ..State::default()
        };
        let shown = |cols| {
            let lines = frame(&state, (cols, 20), &OWN);
            lines.iter().map(|line| paint_plain(line, 200).trim_end().to_owned()).collect::<Vec<_>>()
        };
        let wide = "\
Settings for  shop   all projects

▌ Size                 ‹ big ›                  this project · others: small

  small  big
  It's big.
  Counts at once.
  ✓ Saved for shop. It was small.

  ↑↓ choose   ←→ change   tab all projects   q done";
        assert_eq!(shown(100).join("\n"), wide);
        assert_eq!(shown(60)[2], "▌ Size                ‹ big ›              here");
        let said = [What::AsItWas, What::Follows, What::Undone].map(|what| said(&done(what)));
        assert_eq!(said[0], "Saved for shop, as it was.");
        assert_eq!(said[1], "Saved: shop follows all projects again. It was small.");
        assert_eq!(said[2], "Undone for shop: it's small again.");
        assert_eq!(super::said(&Done { project: None, ..done(What::Changed) }), "Saved for all projects. It was small.");
    }
}
