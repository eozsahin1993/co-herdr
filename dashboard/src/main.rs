//! The live panes beside a coordinator, drawn from local data only: no Claude, no tokens.
//!
//!     coh-panes report [--no-repo] [--once|--chat]   this repo's topics, from herdr and gh
//!     coh-panes usage [--no-repo] [--once|--chat]    the plan limits, and tokens today per topic
//!     coh-panes bar                                  one line for herdr's own bar: the plan limits
//!     coh-panes theme                                the red and yellow of herdr's theme, for sidebar.sh
//!     coh-panes tell <request>                       sends herdr's socket that JSON, for open.sh and order.sh
//!
//! pane.sh runs the first two, from inside the project's folder. --no-repo is for a
//! coordinator without a code repository. --once prints one frame and ends.
//! --chat prints the same as a short Markdown list, to post in a chat and read on a phone.

// What is special about one kind of agent is in agents/.
#[path = "../../agents/claude.rs"]
mod claude;
mod draw;
mod herdr;
mod live;
mod report;
mod sidebar;
mod system;
mod theme;
mod time;
mod unicode;
mod usage;

use draw::{Line, Palette};
use herdr::Shown;
use report::Report;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::exit;
use std::sync::{Arc, Mutex, PoisonError};
use std::{env, io};
use system::{every, run};
use usage::Usage;

pub fn home() -> PathBuf {
    env::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

/// Where the settings and the state are. As in bin/installed.sh: the old folder counts until
/// install.sh has moved it.
pub fn state() -> PathBuf {
    let (data, old) = (home().join(".claude/co-herdr"), home().join(".claude/herdr-coord"));
    if !data.exists() && old.is_dir() { old } else { data }.join("state")
}

/// A pane's content. `Sync`, as threads of its own keep it up to date while it's drawn.
trait Screen: Send + Sync + 'static {
    /// Read everything once.
    fn once(&self);
    /// Keep it up to date from now on.
    fn start(self: Arc<Self>);
    fn chat(&self) -> Vec<String>;
    fn frame(&self, cols: i64, rows: i64, palette: &Palette) -> Vec<Line>;
    /// Look at herdr's config again.
    fn follow(&self) {}
}

fn print(text: &str) {
    let _ = writeln!(io::stdout(), "{text}"); // to a pipe that is gone: nobody reads it
}

fn fail(text: &str) -> ! {
    eprintln!("{text}");
    exit(1)
}

/// The size to print one frame in: as COLUMNS and LINES say, or else the terminal's.
fn size_to_print() -> (i64, i64) {
    let set = |name| env::var(name).ok().and_then(|value| value.parse().ok()).filter(|&size: &i64| size > 0);
    let (cols, rows) = live::size().unwrap_or_default();
    let or = |size, usual| if size > 0 { size } else { usual };
    (set("COLUMNS").unwrap_or(or(cols, 80)), set("LINES").unwrap_or(or(rows, 24)))
}

/// Print the screen's content, or keep it drawn until the pane closes.
fn show(screen: Arc<impl Screen>, shown: &Arc<Shown>, once: bool, chat: bool) {
    if chat {
        screen.once();
        return print(&screen.chat().join("\n"));
    }
    screen.follow();
    if once {
        let ((cols, rows), palette, tty) = (size_to_print(), theme::palette(), io::stdout().is_terminal());
        screen.once();
        let paint = if tty { draw::paint } else { draw::paint_plain };
        let lines: Vec<String> = screen.frame(cols, rows, &palette).iter().map(|line| paint(line, cols)).collect();
        return print(&lines.join("\n"));
    }
    // A panic's words would land in the middle of the pane. Those of the drawing come after it.
    let words = Arc::new(Mutex::new(String::new()));
    let heard = Arc::clone(&words);
    std::panic::set_hook(Box::new(move |panic| {
        if std::thread::current().name() == Some("main") {
            *heard.lock().unwrap_or_else(PoisonError::into_inner) = panic.to_string();
        }
    }));
    let palette = Arc::new(Mutex::new(theme::palette()));
    let (follows, wears) = (Arc::clone(&screen), Arc::clone(&palette));
    every(shown, 5, 60, move || {
        // herdr's theme, also after the user changes it.
        *wears.lock().unwrap_or_else(PoisonError::into_inner) = theme::palette();
        follows.follow();
    });
    Arc::clone(&screen).start();
    let colors = || *palette.lock().unwrap_or_else(PoisonError::into_inner);
    if live::live(|cols, rows| screen.frame(cols, rows, &colors()), || shown.now()).is_err() {
        fail(&words.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["bar"] => return print(&usage::bar()),
        ["theme"] => return print(&theme::for_sidebar()),
        ["tell", request] => match herdr::tell(request) {
            Ok(answer) if !answer.is_empty() => return,
            _ => exit(1),
        },
        _ => {}
    }
    let (options, screens): (Vec<&str>, Vec<&str>) = words.iter().partition(|word| word.starts_with("--"));
    let known = options.iter().all(|option| ["--no-repo", "--once", "--chat"].contains(option));
    if !known || (screens != ["report"] && screens != ["usage"]) {
        fail("usage: coh report|usage [--no-repo] [--once|--chat]");
    }
    let has = |option| options.contains(&option);
    let mut folder = env::current_dir().unwrap_or_default();
    let mut common = None;
    if !has("--no-repo") {
        let found = run("git", &["rev-parse", "--path-format=absolute", "--git-common-dir"]).unwrap_or_default();
        if found.trim().is_empty() {
            fail("coh: this folder is not in a git repository (use --no-repo for a plain folder)");
        }
        folder = Path::new(found.trim()).parent().unwrap_or(Path::new("")).to_owned();
        common = Some(found.trim().to_owned());
    }
    let project = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let shown = Arc::new(Shown::new()); // only the usage follows it: the report is up to date at all times
    if screens == ["report"] {
        show(Arc::new(Report::new(&project, common, Arc::clone(&shown))), &shown, has("--once"), has("--chat"));
    } else {
        let (root, worktrees) = match common {
            Some(_) => (home().join(".herdr/worktrees").join(project), true),
            None => (folder, false),
        };
        let tokens = claude::Tokens::new(&root, worktrees);
        show(Arc::new(Usage::new(tokens, Arc::clone(&shown))), &shown, has("--once"), has("--chat"));
    }
}
