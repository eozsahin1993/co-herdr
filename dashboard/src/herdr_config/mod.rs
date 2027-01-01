//! What Heel adds to herdr's config, which is the user's: `heel sidebar`, the lines for herdr's own sidebar and bar, and `heel key`,
//! the key that opens the coordinator of the project you're in, as a plugin can't bring one. Both only show what they would add,
//! until it's asked for.
//!
//!     sidebar.sh            shows what would be added, and changes nothing
//!     sidebar.sh --write    adds it, and keeps the old config as <name>.before-heel
//!     sidebar.sh --remove   takes them out again, if they are as they were added: for `heel uninstall`
//!     sidebar.sh --update [--dry-run]    what an install does too: only puts the lines of an
//!                           earlier Heel right, and says nothing if there are none
//!
//! A config with [ui], [ui.sidebar] or [theme.custom] settings of its own is never changed:
//! it says what to add by hand. But in one with the lines of an earlier Heel, those are replaced.

mod data;
mod logic;
mod view;

use crate::ask::{self, herdr};
use crate::system::first_kept;
use crate::text::quoted;
use data::Trial;
use logic::key::{No, Wrong, KEY};
use logic::sidebar::{Plan, BEGINS};
use logic::{Cant, Config};
use std::path::Path;
use std::process::exit;

/// What it says at its end, if anything.
type Done = Result<String, Stop>;

#[derive(Debug, PartialEq)]
enum Stop {
    /// It can't, and says so where all else goes.
    Said(String),
    /// Where errors go, with that status.
    Wrong(String, i32),
}

pub fn run_sidebar(words: &[&str]) -> ! {
    end(sidebar(words))
}

pub fn run_key(words: &[&str]) -> ! {
    end(key(words, &mut ask::user))
}

/// For an install: puts only the lines of an earlier Heel right. What there is to say, "" if there are none, or what went wrong.
pub fn updates_sidebar(dry: bool) -> Result<String, String> {
    match sidebar(if dry { &["--update", "--dry-run"] } else { &["--update"] }) {
        Ok(said) | Err(Stop::Said(said)) => Ok(said),
        Err(Stop::Wrong(why, _)) => Err(why),
    }
}

/// What Heel put into the config, for `heel uninstall`, which takes it out again.
pub struct Ours {
    /// Where that is.
    pub path: String,
    plugin: String,
    pub has_key: bool,
    /// Maybe only a part of it, or changed.
    pub has_look: bool,
    /// Why neither is known, if it's there and can't be read.
    pub hidden: Option<String>,
}

pub fn ours() -> Ours {
    let (config, plugin) = (data::look(), logic::key::plugin(&data::manifest()).to_owned());
    let (has_key, has_look) = (logic::key::is_there(&config, &plugin), logic::sidebar::is_there(&config));
    let hidden = if config.text.is_none() { data::cant_read(&config.path) } else { None };
    Ours { path: config.path, plugin, has_key, has_look, hidden }
}

impl Ours {
    /// Which plugin of herdr's it is.
    pub fn plugin(&self) -> &str {
        &self.plugin
    }

    /// Whether herdr's welcome screen is off as get.sh has it in a config that it makes: that is the first line of it.
    pub fn skips_welcome(&self) -> bool {
        data::look().text.is_some_and(|text| text.lines().next().is_some_and(|line| line.trim_end() == "onboarding = false"))
    }

    /// Takes the key out, or says why it stays.
    pub fn removes_key(&self) -> Result<(), String> {
        let config = data::look();
        let without = without_key(&config, &self.plugin)?;
        data::write(&config, &without).map(drop).map_err(|error| view::unwritten(&config.path, &error))
    }

    /// The same for the look. What to do by hand then is in `look`.
    pub fn removes_look(&self) -> Result<(), String> {
        match remove_look(&data::look(), "") {
            Ok(_) => Ok(()),
            Err(Stop::Said(why) | Stop::Wrong(why, _)) => Err(why),
        }
    }
}

/// What of the look is in the config now.
pub struct Look {
    /// What the user does to take it out.
    pub by_hand: String,
    /// herdr runs `heel bar` for it.
    pub has_bar: bool,
}

/// None if nothing of it is. `before`: the config as it was when Heel first changed it, if there is a copy of that.
pub fn look(before: Option<&Path>) -> Option<Look> {
    let (config, before) = (data::look(), before.map(data::look_at).unwrap_or_default());
    let left = logic::sidebar::left(&config, &before);
    let look = || Look { by_hand: view::sidebar::taken_out_by_hand(&left), has_bar: logic::sidebar::is_in_use(&config) };
    (!left.lines.is_empty()).then(look)
}

/// The config without our key, or why that has to stay.
fn without_key(config: &Config, plugin: &str) -> Result<String, String> {
    let is_out = |text: &String| config.cant.is_none() && !text.contains(&format!("{plugin}.open"));
    let without = config.without(&logic::key::lines(plugin)).filter(is_out);
    without.ok_or_else(|| view::key::why_it_stays(&config.path, config.cant))
}

fn end(done: Done) -> ! {
    let status = match &done {
        Ok(_) => 0,
        Err(Stop::Said(_)) => 1,
        Err(Stop::Wrong(_, status)) => *status,
    };
    match done {
        Ok(text) | Err(Stop::Said(text)) if !text.is_empty() => crate::print(&text),
        Err(Stop::Wrong(text, _)) if !text.is_empty() => eprintln!("{text}"),
        _ => {}
    }
    exit(status)
}

/// Goes wrong with that.
fn wrong<T>(text: impl Into<String>) -> Result<T, Stop> {
    Err(Stop::Wrong(text.into(), 1))
}

fn sidebar(words: &[&str]) -> Done {
    use logic::sidebar::{call, lines, plan, updated, Call};
    use view::sidebar as view;
    let call = call(words).map_err(|word| Stop::Wrong(view::wrong(word), 2))?;
    let only_ours = call.is_update();
    if !herdr::is_installed() {
        return if only_ours { Ok(String::new()) } else { wrong(view::NO_HERDR) };
    }
    let config = data::look();
    let path = &config.path;
    if call == Call::Remove {
        let look = look(first_kept(Path::new(path)).as_deref());
        return remove_look(&config, &look.map_or_else(String::new, |look| format!(". {}", look.by_hand)));
    }
    if config.cant == Some(Cant::Read) {
        return wrong(view::cant_read(path));
    }
    let old = match plan(&config, only_ours) {
        Plan::Nothing => return Ok(String::new()),
        Plan::AreThere => return Ok(view::are_there(path)),
        Plan::OwnRows(old) => return Ok(view::has_own_rows(path, old)),
        Plan::OwnSettings { has_stage } => return Ok(view::has_own_settings(path, has_stage)),
        Plan::Add => None,
        Plan::Update(old) => Some(old),
    };
    if let Some(cant) = config.cant.filter(|_| call.writes()) {
        let said = view::is_read_only(path, cant, old);
        return if only_ours { Ok(said) } else { Err(Stop::Said(said)) };
    }
    let new = match old {
        None => config.with(&lines()),
        Some(old) => match updated(&config, old) {
            Some(new) => new,
            None => return Ok(view::was_changed(path, old)),
        },
    };
    let trial = Trial::new(&new).or_else(|error| wrong(view::untried(&error)))?;
    trial.is_accepted().map_err(|why| Stop::Said(view::refused(path, &why, old)))?;
    if !call.writes() {
        return Ok(if old.is_some() { view::would_change(path, &trial.difference(&config)) } else { view::would_add(path) });
    }
    let kept = data::write(&config, &new).or_else(|error| wrong(view::cant_write(path, &error)))?;
    // A new report goes by the config, so herdr has to know a new row before it. But for one from before the theme's colors that
    // still runs, herdr needs the old row until the user has closed it.
    let is_read = old.is_some_and(|old| !old.status) && herdr::reload_config();
    let done = old.map_or_else(|| view::added(path), |old| view::updated(path, old, is_read));
    Ok(kept.map_or_else(String::new, |kept| view::kept(&kept) + "\n") + &done)
}

/// `by_hand`: what to say if the user changed something in it.
fn remove_look(config: &Config, by_hand: &str) -> Done {
    use view::sidebar as view;
    let (path, text) = (&config.path, config.text.as_deref().unwrap_or_default());
    if !text.lines().any(|line| line.starts_with(BEGINS)) {
        return Ok(view::is_not_there(path));
    }
    if let Some(cant) = config.cant {
        return wrong(view::cant_remove(path, cant));
    }
    let Some(without) = config.without(&logic::sidebar::lines()) else { return wrong(view::were_changed(path) + by_hand) };
    data::write(config, &without).or_else(|error| wrong(view::cant_write(path, &error)))?;
    Ok(String::new())
}

/// `answer` asks the user that, and gives what they type.
fn key(words: &[&str], answer: &mut dyn FnMut(&str) -> Option<String>) -> Done {
    use logic::key::{as_pressed, call, is_there, is_yes, its, lines, plugin, Call};
    use view::key as view;
    let call = match call(words) {
        call @ Err(Wrong::TooMany(_)) => call,
        _ if !herdr::is_installed() => return wrong(view::NO_HERDR),
        call => call,
    };
    let call = call.map_err(|wrong| Stop::Wrong(view::wrong(&wrong), 2))?;
    let (config, manifest) = (data::look(), data::manifest());
    let (path, plugin) = (&config.path, plugin(&manifest));
    let (is_there, lines, pressed) = (is_there(&config, plugin), lines(plugin), as_pressed(KEY, &config));
    match call {
        Call::Words => match its(&config, plugin) {
            Some(key) => Ok(as_pressed(&key, &config)),
            None => wrong(""),
        },
        Call::Remove if !is_there => Ok(view::is_not_there(path)),
        Call::Remove => {
            let without = without_key(&config, plugin).or_else(|why| wrong(view::stays(&why)))?;
            let kept = data::write(&config, &without).or_else(|error| wrong(view::cant_write(path, &error)))?;
            Ok(view::removed(path, kept.as_deref(), herdr::reload_config()))
        }
        Call::Ask if is_there || data::has_said_no() => Ok(String::new()),
        Call::Ask => {
            let Ok(new) = with_key(&config, &lines) else { return Ok(String::new()) };
            if answer(&view::question(&pressed, &short(path))).is_some_and(|answer| is_yes(&answer)) {
                let (_, is_read) = write_key(&config, &new)?;
                Ok(if is_read { String::new() } else { view::not_read() })
            } else {
                data::says_no();
                Ok(view::NO.to_owned())
            }
        }
        Call::Show | Call::Write => {
            let said = if is_there {
                view::is_there(path)
            } else {
                match with_key(&config, &lines) {
                    Ok(new) if call == Call::Write => {
                        let (kept, is_read) = write_key(&config, &new)?;
                        view::added(&pressed, path, kept.as_deref(), is_read)
                    }
                    Ok(_) => view::would_add(&pressed, path, &lines),
                    Err(no) if call == Call::Write => return Err(Stop::Said(view::no(&no, &pressed, path, &lines))),
                    Err(no) => view::no(&no, &pressed, path, &lines),
                }
            };
            Ok(if herdr::has_plugin(plugin) { said } else { said + &view::no_plugin(&quoted(&crate::clone().to_string_lossy())) })
        }
    }
}

/// The config with the key in it, if it can have that.
fn with_key(config: &Config, lines: &str) -> Result<String, No> {
    config.cant.map_or(Ok(()), |cant| Err(No::Cant(cant)))?;
    let new = config.with(lines);
    let trial = Trial::new(&new).map_err(|error| No::Untried(error.to_string()))?;
    trial.is_accepted().map_err(logic::key::refused)?;
    Ok(new)
}

/// Where the old one is kept, and whether each herdr that runs has read the new one.
fn write_key(config: &Config, new: &str) -> Result<(Option<String>, bool), Stop> {
    let kept = data::write(config, new).or_else(|error| wrong(view::key::cant_write(&config.path, &error)))?;
    data::forgets_the_no();
    Ok((kept, herdr::reload_config()))
}

/// With ~ for the home folder.
fn short(path: &str) -> String {
    let home = crate::home();
    let below = path.strip_prefix(&*home.to_string_lossy()).filter(|rest| rest.starts_with('/'));
    below.map_or_else(|| path.to_owned(), |rest| format!("~{rest}"))
}

#[cfg(test)]
mod tests;
