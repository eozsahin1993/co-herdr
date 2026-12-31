//! How the help looks: its texts, with colors in a terminal.

mod texts;

use super::logic::Page;

pub fn page(page: Page, has_colors: bool) -> String {
    let lines = text(page).concat();
    let shown = lines.trim_end_matches('\n').split('\n').enumerate();
    shown
        .map(|(at, line)| if has_colors { colored(line, at == 0) } else { heading(line).unwrap_or(line).to_owned() })
        .collect::<Vec<_>>()
        .join("\n")
}

fn text(page: Page) -> Vec<&'static str> {
    vec![match page {
        Page::Init => return vec![texts::INIT, texts::SETTINGS_FLAGS],
        Page::Name => return vec![texts::NAME, texts::SETTINGS_FLAGS],
        Page::List => texts::LIST,
        Page::Open => texts::OPEN,
        Page::Resume => texts::RESUME,
        Page::Report => texts::REPORT,
        Page::Usage => texts::USAGE,
        Page::Layout => texts::LAYOUT,
        Page::Settings => texts::SETTINGS,
        Page::Sidebar => texts::SIDEBAR,
        Page::Key => texts::KEY,
        Page::Bar => texts::BAR,
        Page::Update => texts::UPDATE,
        Page::Uninstall => texts::UNINSTALL,
        Page::Version => texts::VERSION,
        Page::Help => texts::HELP,
    }]
}

fn heading(line: &str) -> Option<&str> {
    line.strip_prefix("# ")
}

/// The headings, and what is typed: the command of the first line, and each command or flag at the beginning of a line below.
fn colored(line: &str, is_first: bool) -> String {
    let in_color = |color: &str, typed: &str, rest: &str| format!("\x1b[{color}m{typed}\x1b[0m{rest}");
    if is_first && line.starts_with("heel") {
        let (typed, rest) = line.split_at(line.find(':').unwrap_or(line.len()));
        return in_color("1;36", typed, rest);
    }
    if let Some(heading) = heading(line) {
        return in_color("1", heading, "");
    }
    let typed = line.strip_prefix("  ").and_then(|row| {
        let ends = if row.starts_with("heel") { row.find("  ") } else { row.starts_with("--").then(|| row.find(' ')).flatten() };
        ends.map(|at| row.split_at(at))
    });
    typed.map_or_else(|| line.to_owned(), |(typed, rest)| format!("  {}", in_color("36", typed, rest)))
}

pub fn unknown(word: &str) -> String {
    format!("heel: there is no command {word}. See: heel help")
}
