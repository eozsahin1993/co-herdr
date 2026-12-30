//! Opens a pane, and keeps it drawn until it closes: what is the same for each `Screen`, whatever it shows.

use crate::ask::git;
use crate::press::{Press, Then};
use crate::report::Report;
use crate::settings::data::watch::Watch;
use crate::settings::logic::catalog::{animated, Key};
use crate::settings::Table;
use crate::shown::Shown;
use crate::system::every;
use crate::ui::draw::{self, Line};
use crate::ui::live::{self, Beat, Pane};
use crate::ui::mouse::Target;
use crate::ui::theme::Palette;
use crate::usage::Usage;
use crate::{bell, claude, claude_theme, colors, fail, go, home, print};
use std::io::IsTerminal;
use std::path::Path;
use std::process::exit;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};
use std::{env, io};

/// A pane's content. `Sync`, as threads of its own keep it up to date while it's drawn.
pub trait Screen: Send + Sync + 'static {
    /// Whether it stops looking and drawing while it's hidden.
    const RESTS: bool;
    /// Whether something in it can be clicked. In one without, the mouse stays herdr's, to select text.
    const CLICKS: bool = false;
    /// Whether it follows the setting `Animations`.
    const MOVES: bool = true;
    /// Read everything once.
    fn once(&self);
    /// Keep it up to date from now on.
    fn start(self: Arc<Self>);
    fn chat(&self) -> Vec<String>;
    fn frame(&self, cols: i64, rows: i64, palette: &Palette, beat: Option<Beat>) -> Vec<Line>;
    /// Look at herdr's config again.
    fn follow(&self) {}
    /// A key, or a click that stands for one.
    fn press(&self, _: Press) -> Then {
        Then::Nothing
    }
    /// The pane has ended, and the terminal is as before. What to say there, if something went wrong, and the exit status.
    fn leave(&self) -> (Option<String>, i32) {
        (None, 0)
    }
}

/// The size to print one frame in: as COLUMNS and LINES say, or else the terminal's.
fn size_to_print() -> (i64, i64) {
    let set = |name| env::var(name).ok().and_then(|value| value.parse().ok()).filter(|&size: &i64| size > 0);
    let (cols, rows) = live::size().unwrap_or_default();
    let or = |size, usual| if size > 0 { size } else { usual };
    (set("COLUMNS").unwrap_or(or(cols, 80)), set("LINES").unwrap_or(or(rows, 24)))
}

/// What a pane takes from around it while it's open: the colors, and whether it moves.
pub struct Around {
    palette: Mutex<Palette>,
    pub animated: AtomicBool,
    /// Whether anybody sees it move. A screen that never rests has `shown` always true, for what it looks at. Its
    /// animations rest all the same, so only they follow this one, and only once they're on.
    seen: Arc<Shown>,
}

impl Around {
    /// As it is now, and from now on.
    pub fn follow<S: Screen>(screen: &Arc<S>, shown: &Arc<Shown>, project: &str) -> Arc<Self> {
        let seen = if S::RESTS { Arc::clone(shown) } else { Arc::new(Shown::new()) };
        let around = Arc::new(Around { palette: Mutex::new(colors::now()), animated: AtomicBool::new(false), seen });
        let (here, mut settings, mut followed) = (Arc::clone(&around), Watch::new(project), S::RESTS);
        let mut animate = move || {
            if !S::MOVES {
                return;
            }
            let Some(value) = settings.news(Key::Animations) else { return };
            let on = animated(&value);
            if on && !followed {
                here.seen.start();
                followed = true;
            }
            if here.animated.swap(on, Relaxed) != on {
                bell::ring();
            }
        };
        animate(); // before the first frame, or the first bars would be there at once instead of growing
        let (here, screen) = (Arc::clone(&around), Arc::clone(screen));
        every(shown, 5, 60, move || {
            here.recolor();
            screen.follow();
            animate();
        });
        around
    }

    pub fn palette(&self) -> Palette {
        *self.palette.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// herdr's theme, also after the user or the terminal changes it.
    fn recolor(&self) {
        let palette = colors::now();
        *self.palette.lock().unwrap_or_else(PoisonError::into_inner) = palette;
        claude_theme::keep(&palette);
    }
}

/// A screen in its pane. All that ui/ finds out from the terminal goes from here to what does it.
struct Open<S> {
    screen: Arc<S>,
    around: Arc<Around>,
}

impl<S: Screen> Pane for Open<S> {
    const RESTS: bool = S::RESTS;
    const CLICKS: bool = S::CLICKS;

    fn frame(&self, cols: i64, rows: i64, beat: Option<Beat>) -> Vec<Line> {
        self.screen.frame(cols, rows, &self.around.palette(), beat)
    }

    fn animated(&self) -> bool {
        self.around.animated.load(Relaxed)
    }

    fn shown(&self) -> bool {
        self.around.seen.now()
    }

    fn heard(&self) {
        colors::keep();
    }

    fn recolor(&self) {
        self.around.recolor();
    }

    fn press(&self, press: Press) -> Then {
        self.screen.press(press)
    }

    fn go(&self, target: Target) {
        go::go(target);
    }
}

/// Print the screen's content, or keep it drawn until the pane closes.
fn show<S: Screen>(screen: Arc<S>, shown: &Arc<Shown>, project: &str, once: bool, chat: bool) {
    if chat {
        screen.once();
        return print(&screen.chat().join("\n"));
    }
    screen.follow();
    if once {
        let ((cols, rows), palette, tty) = (size_to_print(), colors::now(), io::stdout().is_terminal());
        screen.once();
        let paint = if tty { draw::paint } else { draw::paint_plain };
        let lines: Vec<String> = screen.frame(cols, rows, &palette, None).iter().map(|line| paint(line, cols)).collect();
        return print(&lines.join("\n"));
    }
    let guard = live::guard(); // before the first thread
                               // A panic's words would land in the middle of the pane. Those of the drawing come after it.
    let words = Arc::new(Mutex::new(String::new()));
    let heard = Arc::clone(&words);
    std::panic::set_hook(Box::new(move |panic| {
        if std::thread::current().name() == Some("main") {
            *heard.lock().unwrap_or_else(PoisonError::into_inner) = panic.to_string();
        }
    }));
    let around = Around::follow(&screen, shown, project);
    Arc::clone(&screen).start();
    let pane = Open { screen, around };
    let ended = live::live(&pane, guard);
    let (left, status) = pane.screen.leave();
    if ended.is_err() {
        fail(&words.lock().unwrap_or_else(PoisonError::into_inner));
    }
    if let Some(left) = left {
        eprintln!("{left}");
    }
    if status != 0 {
        exit(status);
    }
}

/// The table of the settings.
pub fn settings(what: Option<&str>) {
    match Table::open(what) {
        Ok(table) => show(Arc::new(table), &Arc::new(Shown::new()), "", false, false),
        Err(error) => fail(&format!("heel: the settings can't be read: {error}")),
    }
}

/// The report or the usage, of the project whose folder this is in.
pub fn beside_a_coordinator(words: &[&str]) {
    let (options, screens): (Vec<&str>, Vec<&str>) = words.iter().partition(|word| word.starts_with("--"));
    let known = options.iter().all(|option| ["--no-repo", "--once", "--chat"].contains(option));
    if !known || (screens != ["report"] && screens != ["usage"]) {
        fail("usage: heel report|usage [--no-repo] [--once|--chat]");
    }
    let has = |option| options.contains(&option);
    let mut folder = env::current_dir().unwrap_or_default();
    let mut common = None;
    if !has("--no-repo") {
        let found = String::from_utf8_lossy(&git::common().unwrap_or_default()).into_owned();
        if found.trim().is_empty() {
            fail("heel: this folder is not in a git repository (use --no-repo for a plain folder)");
        }
        folder = Path::new(found.trim()).parent().unwrap_or(Path::new("")).to_owned();
        common = Some(found.trim().to_owned());
    }
    let project = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let shown = Arc::new(Shown::new()); // only the usage follows it: the report is up to date at all times
    let name = project.clone();
    if screens == ["report"] {
        show(Arc::new(Report::new(&project, common, Arc::clone(&shown))), &shown, &name, has("--once"), has("--chat"));
    } else {
        let (root, worktrees) = match common {
            Some(_) => (home().join(".herdr/worktrees").join(project), true),
            None => (folder, false),
        };
        let tokens = claude::Tokens::new(&root, worktrees);
        show(Arc::new(Usage::new(tokens, Arc::clone(&shown))), &shown, &name, has("--once"), has("--chat"));
    }
}
