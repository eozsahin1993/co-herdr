//! Goes to the coordinator of a project, which is brought back or started if need be.
//!
//!     heel open [<folder>]          as typed, and as the key in herdr runs it: see ../../../herdr-plugin.toml. That does it twice:
//!                                   - in the background, for the folder of the pane the user is in. If the coordinator runs, that's all
//!                                   - or else again in a small window, as it then takes a while, and may have to ask something
//!     heel start-coordinator [<word>]  what /heel in Claude runs, by the skill's start.sh: it only says where the coordinator is. With
//!                                   report, usage or settings, as in /heel report, it starts nothing: it opens that pane again if it
//!                                   was closed, and prints what it shows as a list for the chat
//!
//! However much is left of the coordinator that a project has, it comes back:
//!   - its workspace is open in herdr:       as `heel resume` does it, which leaves a complete one alone
//!   - its worktree is there, but not open:  opens it, then the same
//!
//! Those with a name of their own, and those started with --no-repo, count too. Where there is none, `heel init` starts one, for
//! /heel only in a git repository.

pub mod data;
pub mod logic;
pub mod view;

use crate::agents::{self, COORDINATORS};
use crate::ask::{self, forget, go_on_as, herdr, Failed, Why};
use crate::resume::{self, Said};
use crate::start::Stop;
use crate::system::Busy;
use crate::{clone, print};
use logic::{By, Open, Project};
use std::process::exit;

/// What this program does last. A test stops before that.
#[derive(Debug, PartialEq)]
enum Last {
    Ends,
    /// With that as its last words, though nothing went wrong.
    Says(String),
    /// Becomes the command `heel` with these words.
    Becomes(Vec<String>),
}

pub fn run(words: &[&str]) -> ! {
    let ended = open(words, &data::by());
    // The window goes when this ends, so what went wrong has to stay until it's read.
    let stays = data::by() == By::Window && ask::is_in_terminal();
    end(ended.map_err(|Stop(why, status)| Stop(if why.is_empty() { why } else { format!("heel: {why}") }, status)), stays)
}

pub fn skill(words: &[&str]) -> ! {
    end(in_claude(words, &mut Said::new(true)), false)
}

fn end(ended: Result<Last, Stop>, stays: bool) -> ! {
    let ended = ended.and_then(|last| match last {
        Last::Ends => Ok(()),
        Last::Says(words) => {
            print(&words);
            Ok(())
        }
        Last::Becomes(words) => {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            Err(Stop(format!("heel: {}", go_on_as(&heel(), &words)), 1))
        }
    });
    let Err(Stop(why, status)) = ended else { exit(0) };
    if !why.is_empty() {
        eprintln!("{why}");
    }
    if stays {
        ask::user(view::TO_CLOSE);
    }
    exit(status)
}

/// The command itself.
pub fn heel() -> String {
    clone().join("bin/heel").to_string_lossy().into_owned()
}

fn init(project: &Project) -> Vec<String> {
    vec!["init".to_owned(), project.folder.clone()]
}

/// This may run in another coordinator, whose size to compact at isn't meant for whom it starts.
pub fn forgets_its_own() {
    forget(agents::seen(Some(COORDINATORS)).not_for_others());
}

fn open(words: &[&str], by: &By) -> Result<Last, Stop> {
    let named = logic::call(words).map_err(|wrong| Stop(view::wrong(&wrong), 2))?;
    let folder = match (named, by) {
        (Some(folder), _) => folder.to_owned(),
        (None, By::Key(folder)) => folder.clone().unwrap_or_default(),
        (None, _) => ask::folder().unwrap_or_default(),
    };
    let project = match data::project(&folder) {
        // Said in the window, as nobody sees what this prints.
        Err(_) if matches!(by, By::Key(_)) => return to_window(&folder),
        project => has_project(project, &folder)?,
    };
    forgets_its_own();
    // From a plain terminal: init starts herdr first.
    if !herdr::is_there() {
        return Ok(Last::Becomes(init(&project)));
    }
    if data::goes_to_running(&project) {
        return Ok(Last::Ends);
    }
    if matches!(by, By::Key(_)) {
        return to_window(&project.folder);
    }
    if !ask::is_in_terminal() {
        return Err(view::nobody_to_ask(&project.folder).into());
    }
    let mut said = Said::new(false);
    let is_back = {
        let _busy = Busy::new(view::WORK);
        brings_back(&project, None, true, &mut said)
    };
    let is_back = is_back.map_err(|Stop(why, status)| {
        said.note(format!("heel: {why}"));
        Stop(said.all(), status)
    })?;
    match is_back {
        Some(true) => shows(&project, &said),
        Some(false) => Err(said.all().into()),
        None => starts(&project),
    }
}

fn has_project(project: ask::Result<Option<Project>>, folder: &str) -> Result<Project, Stop> {
    let project = project.map_err(|failed| view::cant_tell(folder, &failed.why.to_string()))?;
    Ok(project.ok_or_else(|| view::cant_open(folder))?)
}

/// The key has no terminal. So the rest is done in a window, which runs this again.
fn to_window(folder: &str) -> Result<Last, Stop> {
    herdr::opens_window(&data::plugin(), "open", folder)?;
    Ok(Last::Ends)
}

/// Goes to the one that has just come back.
fn shows(project: &Project, said: &Said) -> Result<Last, Stop> {
    if data::goes_to_running(project) {
        return Ok(Last::Ends);
    }
    let one = data::open_ones(project).ok().and_then(|all| all.into_iter().next());
    // Typed in its own workspace, maybe in the very pane that it now comes back in.
    if one.is_some() && one.as_ref().map(|one| &one.space) == herdr::space().as_ref() {
        return Ok(said.lines.first().cloned().map_or(Last::Ends, Last::Says));
    }
    // herdr can take a moment to see what runs there. It knows the name at once.
    let is_shown = one.is_some_and(|one| herdr::goes_to(&one.who).is_ok());
    if is_shown {
        Ok(Last::Ends)
    } else {
        Err(view::NOT_SHOWN.to_owned().into())
    }
}

/// The first one of a project. Whoever pressed the key in herdr may have meant another project, so nothing starts without a yes. Where
/// nothing is set for the project yet, the table of the settings comes first, and is the question.
fn starts(project: &Project) -> Result<Last, Stop> {
    if let Some(cant) = data::cant_start(project) {
        return Err(view::cant_start(&cant, &project.folder).into());
    }
    if project.common.is_none() || data::has_settings(project) {
        let (question, without) = view::question(project);
        let answer = ask::user(&question);
        print("");
        if !logic::is_yes(answer.as_deref(), without) {
            return Ok(Last::Says(view::NOT_STARTED.to_owned()));
        }
    }
    let words = init(project);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    // It has said by itself what went wrong.
    ask::in_terminal(None, &heel(), &words).map(|()| Last::Ends).map_err(|failed| match failed.why {
        Why::Ended(..) => Stop(String::new(), failed.status()),
        _ => failed.into(),
    })
}

fn in_claude(words: &[&str], said: &mut Said) -> Result<Last, Stop> {
    match words {
        [] => {}
        [word @ ("report" | "usage" | "settings" | "config")] => {
            return Ok(Last::Becomes(vec![(*word).to_owned(), "--chat".to_owned()]));
        }
        _ => return Err(view::IN_CLAUDE.to_owned().into()),
    }
    if !herdr::is_there() {
        return Err(view::NO_HERDR.to_owned().into());
    }
    forgets_its_own();
    let folder = ask::folder().unwrap_or_default();
    let project = has_project(data::project(&folder), &folder)?;
    match brings_back(&project, None, false, said)? {
        Some(true) => Ok(Last::Ends),
        Some(false) => Err(Stop(String::new(), 1)), // which has said why
        None if project.common.is_none() => Err(view::no_repo(&project.folder).into()),
        None if !data::has_commit(&project) => Err(view::no_commit(&project.folder).into()),
        None => Ok(Last::Becomes(init(&project))),
    }
}

/// Brings back the coordinator that the project has, or that of this name. None if there is none, and false if one still needs something,
/// which is said by then. A fresh one starts with a new conversation if it has none.
pub fn brings_back(project: &Project, wanted: Option<&str>, fresh: bool, said: &mut Said) -> Result<Option<bool>, Stop> {
    let is_meant = |who: &str| wanted.is_none_or(|wanted| who == wanted);
    let mut fails = |failed: Failed, what: &str| {
        said.note(failed.why.to_string());
        Stop::from(what.to_owned())
    };
    let mut all = data::open_ones(project).map_err(|failed| fails(failed, view::NO_SPACES))?;
    all.retain(|one| is_meant(&one.who));
    if !all.is_empty() {
        let ended: Vec<bool> = all.iter().map(|one| is_back(one, fresh, said)).collect();
        return Ok(Some(!ended.contains(&false)));
    }

    // Its worktree, when only its workspace was closed.
    let mut closed = data::closed_ones(project).map_err(|failed| fails(failed, view::NO_WORKTREES))?;
    closed.retain(|who| is_meant(who));
    let who = match &closed[..] {
        [] => return Ok(None),
        [who] => who,
        _ => {
            said.note(view::several(project, &closed));
            return Ok(Some(false));
        }
    };
    let opened = herdr::open_worktree(&project.folder, who, "coordinator").map_err(|failed| match &failed.why {
        Why::Broken(_) => failed.to_string(),
        why => {
            said.note(why.to_string());
            view::not_opened(who)
        }
    })?;
    data::awaits_prompt(&opened.pane);
    let one = Open { space: opened.space.unwrap_or_default(), label: "coordinator".to_owned(), who: who.clone() };
    // Nothing runs there, so with fresh it can only gain: it still continues the conversation, if there is one.
    Ok(Some(is_back(&one, true, said)))
}

fn is_back(one: &Open, fresh: bool, said: &mut Said) -> bool {
    let is_back = resume::one(&one.who, Some(&one.space), fresh, said);
    if is_back {
        said.adds(view::runs(one));
    }
    is_back
}

#[cfg(test)]
mod tests;
