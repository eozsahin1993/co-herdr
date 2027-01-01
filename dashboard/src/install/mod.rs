//! What install.sh does, once it has this program: it links Heel into place, so that a new version that is checked out in its clone
//! (`heel update`) is in use at once.
//!
//!     bin/heel               -> ~/.local/bin/heel
//!     roles/coordinator.md   -> ~/.config/heel/coordinator.md (the role)
//!     dashboard/             -> ~/.config/heel/dashboard (the panes beside a coordinator)
//!     skills/<name>/         -> ~/.claude/skills/<name>
//!
//! It also installs herdr's own skill, if that is missing, brings the settings up to date, and the lines that `heel sidebar --write`
//! has put in herdr's config. Links to commands, skills and themes that are gone from Heel are taken away. What is already in the
//! place of a link and isn't ours is kept beside it, as <name>.before-heel.
//!
//! An install from before 0.4.0, when Heel had another name, is brought to 0.4.0 first, which moves its settings. The first install on
//! a machine moves a fresh clone from main to the latest release, and that one's install.sh goes on. With --main it stays there. An
//! install that is there already stays on what it follows, and so does a clone that was ever installed from, as it may be in use
//! from another home folder.
//!
//! `heel update` leaves out the lines that begin with "ok  ", also that of earlier versions, so they stay as they are.

pub mod data;
pub mod logic;
mod view;

use crate::agents::claude_theme;
use crate::ask::{go_on_as, herdr};
use crate::installed::{self, Places};
use crate::resume::Said;
use crate::settings::logic::lines;
use crate::start::Stop;
use crate::{colors, herdr_config, settings, version};
use logic::{Call, Found};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::exit;

/// The release that knows the names and places from before it.
const FIRST: &str = "v0.4.0";

/// What this program does last. A test stops before that.
#[derive(Debug, PartialEq)]
enum Last {
    Ends,
    /// The clone is at another version now, whose install.sh does the rest.
    GoesOn,
}

/// `here` is the clone by the path that install.sh was called with: the links lead there, not to where a link in it leads.
pub fn run(here: &str, words: &[&str]) -> ! {
    let Some(call) = logic::call(words) else {
        eprintln!("{}", view::USAGE);
        exit(2)
    };
    let to = installed::places().unwrap_or_else(|why| crate::fail(&why));
    match install(here, &to, &call, &mut Said::new(true)) {
        Ok(Last::Ends) => exit(0),
        Ok(Last::GoesOn) => crate::fail(&go_on_as(&view::script(here), &[]).to_string()),
        Err(Stop(why, status)) => {
            eprintln!("{why}");
            exit(status)
        }
    }
}

fn install(here: &str, to: &Places, call: &Call, said: &mut Said) -> Result<Last, Stop> {
    if logic::is_odd(here) {
        return Err(Stop(view::ODD_PATH.to_owned(), 1));
    }
    let mut install = Install { here, to, dry: call.dry, said };
    if data::is_from_before(to) {
        return install.goes_to_first();
    }
    if !call.stays_on_main && data::is_first(to) && data::is_on_main(here) {
        if data::was_used(here) {
            install.says(view::WAS_USED);
        } else if install.goes_to_latest() {
            return Ok(Last::GoesOn);
        }
    }
    if !install.dry {
        data::uses(here);
    }
    let was = data::earlier_clone(to);
    install.folders()?;
    install.link("bin/heel", &to.home.join(".local/bin/heel"))?;
    install.link("roles/coordinator.md", &to.data.join("coordinator.md"))?;
    install.link("dashboard", &to.data.join("dashboard"))?;
    install.takes_away_what_is_gone(&was)?;
    for skill in data::skills(here) {
        install.link(&format!("skills/{skill}"), &to.home.join(".claude/skills").join(&skill))?;
    }
    install.moves_old_projects();
    install.fits_the_program();
    install.fixed_colors()?;
    install.settings()?;
    install.sidebar();
    install.herdrs_skill()?;
    data::lacks(to).iter().for_each(|lack| install.says(&view::lack(lack)));
    install.says(&view::ok(version::of(here)));
    Ok(Last::Ends)
}

struct Install<'a> {
    here: &'a str,
    to: &'a Places,
    /// It only says what it would do.
    dry: bool,
    said: &'a mut Said,
}

/// Goes wrong with that file, where nothing after it would be right.
fn cant(file: &Path) -> impl Fn(io::Error) -> Stop + '_ {
    |error| Stop(view::cant(file.display(), error), 1)
}

impl Install<'_> {
    fn says(&mut self, line: &str) {
        self.said.adds(line.to_owned());
    }

    /// Whether the clone is at the latest release now. Never with work of the user's own in it.
    fn goes_to_latest(&mut self) -> bool {
        if data::has_own_work(self.here) {
            self.says(view::HAS_OWN_WORK);
            return false;
        }
        let tag = match version::data::latest_release() {
            Ok(Some(tag)) => tag,
            Ok(None) => {
                self.says(view::NO_RELEASE);
                return false;
            }
            Err(_) => {
                self.says(view::CANT_ASK);
                return false;
            }
        };
        if self.dry {
            self.says(&view::would_go_to(&tag));
            return false;
        }
        match data::goes_to(self.here, &tag) {
            Ok(words) => self.said.words(&words),
            Err(failed) => {
                self.said.words_of(&failed);
                self.says(&view::cant_go_to(&tag));
                return false;
            }
        }
        self.says(&view::is_at_latest(&tag));
        true
    }

    /// For an install from before 0.4.0: only that version knows the old name and the old places. Its own install.sh goes on.
    fn goes_to_first(&mut self) -> Result<Last, Stop> {
        if !data::is_clone(self.here) {
            return Err(Stop(view::no_clone_for_first(self.here), 1));
        }
        if !data::is_kept(self.here) {
            return Err(Stop(view::on_no_branch(self.here), 1));
        }
        let then = view::update(data::is_on_main(self.here));
        if self.dry {
            self.says(&view::would_go_to_first(&then));
            return Ok(Last::Ends);
        }
        let gone = if data::has_changes(self.here) { Err(None) } else { data::goes_to(self.here, FIRST).map_err(Some) };
        match gone {
            Ok(words) => self.said.words(&words),
            Err(failed) => {
                failed.iter().for_each(|failed| self.said.words_of(failed));
                return Err(Stop(view::cant_go_to_first(self.here, &then), 1));
            }
        }
        self.says(&view::is_at_first(&then));
        Ok(Last::GoesOn)
    }

    /// The one with the settings, and in it state/, for what is only this machine's: locks, logs and numbers.
    fn folders(&mut self) -> Result<(), Stop> {
        let to = self.to;
        let data = data::look(&to.data);
        if let Some(leads_to) = data.leads_to.as_ref().filter(|_| !data.is_there) {
            return Err(Stop(view::leads_nowhere(to.data.display(), leads_to), 1));
        }
        if !self.dry {
            data::makes_folders(to).map_err(|(file, error)| cant(&file)(error))?;
        } else if !data.is_there {
            self.says(&view::would_make(to.data.display(), to.state.display()));
        }
        if let Some(link) = data::link_that_doesnt_count(to) {
            self.says(&view::doesnt_count(link.display()));
        }
        Ok(())
    }

    /// Has that path lead to what the clone has by that name.
    fn link(&mut self, name: &str, path: &Path) -> Result<(), Stop> {
        let from = format!("{}/{name}", self.here);
        let at = data::look(path);
        let found = logic::found(&at, &from, name, data::is_same(path, &from));
        if found == Found::Ours {
            self.says(&view::ok(path.display()));
            return Ok(());
        }
        if self.dry {
            if found == Found::Theirs {
                self.says(&view::would_keep(path.display()));
            }
            self.says(&view::would_link(path.display(), &from, &found));
            return Ok(());
        }
        if let Some(kept) = data::links(&from, path, &found).map_err(cant(path))? {
            self.says(&view::kept(kept.display()));
        }
        self.says(&view::linked(path.display(), &from));
        Ok(())
    }

    /// What was renamed or removed in Heel leaves its old link behind. Any other link, file or folder of such a name is the user's.
    fn takes_away_what_is_gone(&mut self, was: &str) -> Result<(), Stop> {
        let gone = data::gone_links(self.here, was, self.to);
        for old in &gone {
            if self.dry {
                self.says(&view::would_remove(old.display()));
            } else {
                data::removes(old).map_err(cant(old))?;
                self.says(&view::removed(old.display()));
            }
            data::kept_beside(old).iter().for_each(|kept| self.says(&view::is_yours(kept.display())));
        }
        if !gone.is_empty() && !self.dry {
            self.says(view::OPEN_SINCE_BEFORE);
        }
        Ok(())
    }

    /// The settings of projects were in ~/.claude/coordinator/projects once. Here projects/ is made only with the first one in it: a
    /// script of the user's that links a folder of theirs there would make the link inside one that is there already.
    fn moves_old_projects(&mut self) {
        for (old, new) in data::old_projects(self.to) {
            if data::is_taken(&new) {
                self.says(&view::both_exist(old.display(), new.display()));
            } else if self.dry {
                self.says(&view::would_move(old.display(), new.display()));
            } else if let Err(error) = data::moves(&old, &new) {
                self.said.note(view::cant(new.display(), error));
            } else {
                self.says(&view::moved(old.display(), new.display()));
            }
        }
    }

    /// It's there, as this is it. That also takes away those of earlier versions.
    fn fits_the_program(&mut self) {
        match data::fits_the_program(self.here, self.dry) {
            Ok(line) => self.says(&line),
            Err(failed) => self.said.words_of(&failed),
        }
    }

    /// Until January 2027 Message color had eight fixed colors too, each a theme that was linked from the clone. What names one gets
    /// `theme` now. A session, or the user's own settings, can still have one: without its file, Claude Code forgets the color of the
    /// messages. So until the first install without such a session, that one leads to the theme that is left.
    fn fixed_colors(&mut self) -> Result<(), Stop> {
        let gone = data::gone_themes(self.to);
        if gone.is_empty() {
            return Ok(());
        }
        let texts = data::what_names_themes(self.to);
        let (used, unused): (Vec<_>, Vec<_>) =
            gone.into_iter().partition(|theme| logic::may_be_used(&data::theme_of(theme), texts.as_deref()));
        for theme in used.iter().filter(|theme| data::look(theme).leads_to.is_some_and(|to| to != logic::THEME)) {
            if self.dry {
                self.says(&view::would_link_theme(theme.display()));
                continue;
            }
            if let Err(error) = claude_theme::write(&colors::now()) {
                self.said.note(view::cant_write_theme(error));
            }
            data::leads_to_the_theme(theme).map_err(cant(theme))?;
            self.says(&view::linked_theme(theme.display()));
        }
        if unused.is_empty() {
            return Ok(());
        }
        if self.dry {
            self.says(&view::would_remove_themes(self.to.home.display()));
            return Ok(());
        }
        unused.iter().try_for_each(|theme| data::removes(theme).map_err(cant(theme)))?;
        self.says(&view::removed_themes(self.to.home.display()));
        Ok(())
    }

    /// Older ones: Worker model was for leads too, a project's file has only its settings now, not its rules and "Next up", and
    /// Message color has no fixed colors.
    fn settings(&mut self) -> Result<(), Stop> {
        if !self.changes_settings(&["carry"])? {
            self.says(view::SETTINGS_STAY);
        }
        for file in data::projects(self.to) {
            if !self.changes_settings(&["--project", &data::project_of(&file), "tidy"])? {
                self.says(&view::project_stays(file.display()));
            }
        }
        Ok(())
    }

    /// False if that didn't work, and it's said why. A dry run ends there, as it can't say what would be.
    fn changes_settings(&mut self, words: &[&str]) -> Result<bool, Stop> {
        let words = [words, if self.dry { &["--dry-run"][..] } else { &[] }].concat();
        let (told, wrong) = settings::told(&lines::text(self.to.data.as_os_str().as_bytes()), &words);
        for (is_warning, line) in told {
            if is_warning {
                self.said.note(line);
            } else {
                self.said.adds(line);
            }
        }
        match wrong {
            None => Ok(true),
            Some(why) if self.dry => Err(Stop(why, 1)),
            Some(why) => {
                self.said.note(why);
                Ok(false)
            }
        }
    }

    /// herdr's config, only if the lines of an earlier Heel are in it: `heel sidebar` adds them.
    fn sidebar(&mut self) {
        match herdr_config::updates_sidebar(self.dry) {
            Ok(said) if said.is_empty() => {}
            Ok(said) => self.said.adds(said),
            Err(why) => self.said.note(why),
        }
    }

    /// The coordinator and its skills lean on that one for herdr's commands. herdr prints the copy that fits its version.
    fn herdrs_skill(&mut self) -> Result<(), Stop> {
        let file = self.to.home.join(".claude/skills/herdr/SKILL.md");
        if data::has_text(&file) {
            self.says(&view::ok(file.display()));
        } else if !herdr::is_installed() {
            self.says(view::NO_HERDR);
        } else if self.dry {
            self.says(&view::would_install_skill(file.display()));
        } else if let Some(skill) = herdr::skill() {
            data::writes(&file, &skill).map_err(cant(&file))?;
            self.says(&view::installed_skill(file.display()));
        } else {
            self.says(view::HERDR_IS_OLD);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
