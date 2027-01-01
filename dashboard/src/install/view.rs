//! What an install says. What is right already begins with "ok  ".

use super::logic::{Found, Lack, THEME};
use std::fmt::Display;

pub const USAGE: &str = "usage: ./install.sh [--dry-run] [--main]";
pub const WAS_USED: &str =
    "note     this clone was installed from before, so it stays on main. For the releases: heel update --release";
pub const HAS_OWN_WORK: &str = "note     this clone has work of your own, so it stays on main";
pub const NO_RELEASE: &str = "note     there is no release yet, so this clone stays on main. Later: heel update --release";
pub const CANT_ASK: &str =
    "note     couldn't ask GitHub for the latest release, so this clone stays on main. Later: heel update --release";
pub const OPEN_SINCE_BEFORE: &str = "note     a session that has been open since before may still go by what was removed. \
                                     Once its work is done, end it with /exit and bring it back with heel resume";
pub const SETTINGS_STAY: &str = "note     your settings stay as they are for now, and work all the same";
pub const NO_HERDR: &str =
    "missing  herdr, so its skill too: install herdr (https://herdr.dev/tui/), then run install.sh again in a terminal";
pub const HERDR_IS_OLD: &str =
    "missing  herdr's skill: this herdr can't print it, so it may be too old. Update herdr, then run install.sh again";

pub const ODD_PATH: &str =
    "install.sh: the path of this clone has something in it that isn't UTF-8, so nothing was installed or \
                            changed. Rename that folder, then run install.sh again";

pub fn script(here: &str) -> String {
    format!("{here}/install.sh")
}

pub fn ok(what: impl Display) -> String {
    format!("ok       {what}")
}

pub fn cant(file: impl Display, error: impl Display) -> String {
    format!("install.sh: {file}: {error}")
}

// --- Which version ---

pub fn would_go_to(tag: &str) -> String {
    format!("would check out {tag}, the latest release (--main: stay on main)")
}

pub fn cant_go_to(tag: &str) -> String {
    format!("note     couldn't check out {tag}, so this clone stays on main. Later: heel update --release")
}

pub fn is_at_latest(tag: &str) -> String {
    format!("version  {tag}, the latest release (to stay on main instead: heel update --main)")
}

/// What brings the clone back to what it follows.
pub fn update(is_on_main: bool) -> String {
    format!("heel update{}", if is_on_main { " --main" } else { "" })
}

pub fn no_clone_for_first(here: &str) -> String {
    format!(
        "missing  0.4.0: only that one can bring over an install from before it, and {here} is no clone that could go there. Get Heel \
         with git clone, and run install.sh in that one"
    )
}

pub fn on_no_branch(here: &str) -> String {
    format!(
        "missing  0.4.0: only that one can bring over an install from before it, and {here} has commits that are on no branch. Give them \
         one first: git -C {here} branch <name>. Then run install.sh again"
    )
}

pub fn would_go_to_first(then: &str) -> String {
    format!("would check out v0.4.0 first: only that one can bring over an install from before it. Then, for the latest: {then}")
}

pub fn cant_go_to_first(here: &str, then: &str) -> String {
    format!(
        "missing  0.4.0: only that one can bring over an install from before it, so run: git -C {here} checkout v0.4.0 && \
         {here}/install.sh && {then}"
    )
}

pub fn is_at_first(then: &str) -> String {
    format!(
        "version  v0.4.0 for now, as only that one can bring over an install from before it. For the latest: end the coordinators and \
         general sessions that are open with /exit once their leads are done, bring them back with heel resume, then run: {then}"
    )
}

// --- Folders and links ---

pub fn leads_nowhere(data: impl Display, to: &str) -> String {
    format!(
        "missing  {data} is a link to {to}, and that isn't there. Bring it back, or remove the link to start without it, and run \
         install.sh again"
    )
}

pub fn would_make(data: impl Display, state: impl Display) -> String {
    format!("would make {data}, for your settings, and {state}, for what scripts remember")
}

pub fn doesnt_count(link: impl Display) -> String {
    format!("note     your link {link} is inside of projects/, where it doesn't count. It belongs in the place of that folder")
}

pub fn would_keep(path: impl Display) -> String {
    format!("would keep {path} as {path}.before-heel")
}

pub fn would_link(path: impl Display, from: &str, found: &Found) -> String {
    let instead = if let Found::OursFromBefore(to) = found { format!(", instead of {to}, which is gone") } else { String::new() };
    format!("would link {path} -> {from}{instead}")
}

pub fn kept(kept: impl Display) -> String {
    format!("kept     {kept}")
}

pub fn linked(path: impl Display, from: &str) -> String {
    format!("linked   {path} -> {from}")
}

pub fn would_remove(old: impl Display) -> String {
    format!("would remove {old}, as it's gone from Heel")
}

pub fn removed(old: impl Display) -> String {
    format!("removed  {old}, as it's gone from Heel")
}

pub fn is_yours(kept: impl Display) -> String {
    format!("note     {kept} is yours, moved out of the way by an earlier install: you can give it its name back")
}

// --- Settings and themes ---

pub fn both_exist(old: impl Display, new: impl Display) -> String {
    format!("note     both {old} and {new} exist: merge them by hand")
}

pub fn would_move(old: impl Display, new: impl Display) -> String {
    format!("would move {old} to {new}")
}

pub fn moved(old: impl Display, new: impl Display) -> String {
    format!("moved    {old} to {new}")
}

pub fn project_stays(file: impl Display) -> String {
    format!("note     {file} stays as it is for now, and works all the same")
}

pub fn would_link_theme(theme: impl Display) -> String {
    format!("would link {theme} -> {THEME}, as a session still uses it")
}

pub fn linked_theme(theme: impl Display) -> String {
    format!("linked   {theme} -> {THEME}, as a session still uses it")
}

pub fn cant_write_theme(error: impl Display) -> String {
    format!("heel: couldn't write Claude's theme: {error}")
}

pub fn would_remove_themes(home: impl Display) -> String {
    format!("would remove Heel's themes in {home}/.claude/themes that nothing uses any more")
}

pub fn removed_themes(home: impl Display) -> String {
    format!("removed  Heel's themes in {home}/.claude/themes that nothing uses any more")
}

// --- What else it needs ---

pub fn would_install_skill(file: impl Display) -> String {
    format!("would install herdr's skill at {file}, from herdr --skill")
}

pub fn installed_skill(file: impl Display) -> String {
    format!("installed herdr's skill at {file}")
}

pub fn lack(lack: &Lack) -> String {
    match lack {
        Lack::Tool(tool) => format!("missing  {tool}: the coordinator and its skills need it"),
        Lack::Stack => "optional gh stack isn't installed: stacked pull requests then stay a plain chain. To install it, in a \
                        terminal: gh extension install github/gh-stack"
            .to_owned(),
        Lack::Login => {
            "note     gh isn't logged in: run gh auth login in a terminal, as pull requests and CI go through it".to_owned()
        }
        Lack::Hook => "note     herdr's integration for Claude Code isn't installed, so the report can't show what a lead asks you: \
                       run herdr integration install claude in a terminal"
            .to_owned(),
        Lack::OnlySomeRemote(settings) => format!(
            "note     remoteControlAtStartup is true in {settings}: leads and workers would get Remote Control too. Set it to false"
        ),
        Lack::OnPath => "note     ~/.local/bin isn't on your PATH".to_owned(),
    }
}
