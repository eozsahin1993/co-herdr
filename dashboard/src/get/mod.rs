//! What get.sh does, once it has this program: it installs Heel, from nothing to the command heel. It looks at what is there, says what
//! it's going to do, and asks once before it changes anything. What is there is used as it is, and never upgraded, so running it again only
//! does what is left, as after it was stopped halfway. get.sh says what it does and with which words.

mod data;
mod logic;
mod view;

use crate::ask::{self, git, herdr, Halts, Terminal};
use crate::installed;
use crate::resume::Said;
use crate::system::Busy;
use crate::text::quoted;
use crate::warn;
use data::{Places, There};
use logic::{Call, How, Machine, ShellFile, Tool};
use std::path::{Path, PathBuf};
use std::process::exit;
use std::time::Duration;

/// Heel's own project at GitHub.
const HEEL: &str = "eozsahin1993/herdr-heel";
/// What it runs may not ask for anything, nor report it.
const QUIET: [(&str, &str); 5] = [
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GH_TELEMETRY", "0"),
    ("HOMEBREW_NO_ANALYTICS", "1"),
    ("DISABLE_TELEMETRY", "1"),
    ("DO_NOT_TRACK", "1"),
];

/// Why it ends before all is done.
#[derive(Debug, PartialEq)]
enum End {
    /// The user said no.
    No,
    /// It can't, for that reason.
    Stopped(String),
    /// Ctrl-C and the like.
    Halted,
}

impl From<String> for End {
    fn from(why: String) -> Self {
        End::Stopped(why)
    }
}

impl From<&str> for End {
    fn from(why: &str) -> Self {
        End::Stopped(why.to_owned())
    }
}

/// `temp` is the folder that get.sh has made for what is only needed here, and with it this program. `mine` is the folder that get.sh is
/// in, "" if it was piped into bash.
pub fn run(temp: &str, mine: &str, words: &[&str]) -> ! {
    let halts = Halts::new();
    let made = data::Made(Path::new(temp));
    let status = ends_with(temp, mine, words);
    drop(made);
    drop(halts);
    exit(status)
}

fn ends_with(temp: &str, mine: &str, words: &[&str]) -> i32 {
    let Some(call) = logic::call(words) else {
        warn(view::USAGE);
        return 2;
    };
    let Some(to) = Places::now() else {
        warn(view::NO_HOME);
        return 1;
    };
    if let Err(why) = installed::may_use(&to.home) {
        warn(&why);
        return 1;
    }
    let mut get = Get::new(call, to, (temp, mine), Said::new(true));
    let done = get.all();
    get.calm();
    match done {
        Ok(()) => 0,
        Err(End::No) => 1,
        Err(End::Stopped(why)) => {
            warn(&format!("\n{why}"));
            1
        }
        Err(End::Halted) => {
            warn(if get.has_begun { view::STOPPED_HALFWAY } else { view::STOPPED });
            130
        }
    }
}

/// What is left to do.
#[derive(Clone, Debug, PartialEq)]
enum Does {
    Gets(How),
    Heel,
    Link,
    Hook,
    Welcome,
    Plugin,
    Path(PathBuf),
}

struct Get<'a> {
    call: Call,
    to: Places,
    temp: &'a Path,
    mine: &'a str,
    is_mac: bool,
    /// How the releases on GitHub call this kind of machine.
    machine: &'static str,
    /// Whether ~/.local/bin was on the PATH before.
    on_path: bool,
    /// Whether what it prints is seen in a terminal, where it can move.
    in_terminal: bool,
    busy: Option<Busy>,
    said: Said,
    /// Whether anything may have changed by now.
    has_begun: bool,

    // What it finds.
    clone: Option<String>,
    was_there: bool,
    /// Heel's latest release, if that matters.
    tag: String,
    have: Vec<String>,
    will: Vec<(String, Does)>,
    notes: Vec<String>,
}

impl<'a> Get<'a> {
    fn new(call: Call, to: Places, (temp, mine): (&'a str, &'a str), said: Said) -> Self {
        let on_path = ask::puts_first_on_path(&to.bin);
        ask::sets(&QUIET);
        let (system, machine) = data::kind();
        if ask::set("GIT_SSH_COMMAND").is_none() {
            ask::sets(&[("GIT_SSH_COMMAND", "ssh -o BatchMode=yes")]);
        }
        Get {
            call,
            to,
            temp: Path::new(temp),
            mine,
            is_mac: system == "Darwin",
            machine: if ["arm64", "aarch64"].contains(&machine.as_str()) { "arm64" } else { "amd64" },
            on_path,
            in_terminal: ask::prints_to_terminal(),
            busy: None,
            said,
            has_begun: false,
            clone: None,
            was_there: false,
            tag: String::new(),
            have: vec![],
            will: vec![],
            notes: vec![],
        }
    }

    fn all(&mut self) -> Result<(), End> {
        self.says(view::HELLO);
        self.busy(view::LOOKING);
        let looked = self.looks();
        self.calm();
        self.goes_on()?; // before what failed only as it was stopped
        looked?;
        if self.will.is_empty() {
            self.says(&view::all_there(&self.have));
            return self.ends();
        }
        // Whoever installs a plugin has said yes to that.
        let asks = !self.call.plugin || self.will.iter().any(|(_, does)| !matches!(does, Does::Heel | Does::Link));
        let texts: Vec<String> = self.will.iter().map(|(text, _)| text.clone()).collect();
        let with_brew = self.will.iter().any(|(_, does)| matches!(does, Does::Gets(How::Brew(_))));
        let plan = view::plan(&self.have, &texts, with_brew, &self.notes);
        if asks || self.call.dry {
            self.says(&plan);
        }
        if self.call.dry {
            self.says(view::ONLY_A_LOOK);
            return Ok(());
        }
        if asks && !self.call.yes {
            self.asks(&plan)?;
        }
        self.has_begun = true;
        for (_, does) in self.will.clone() {
            self.does(&does)?;
            self.goes_on()?;
        }
        self.ends()
    }

    /// Once nothing is left of what was asked for.
    fn ends(&mut self) -> Result<(), End> {
        self.offers_update()?;
        self.goes_on()?;
        self.offers_key();
        self.goes_on()?;
        self.says("");
        self.says_what_next();
        if !self.call.dry {
            data::clears_halves(&self.to);
        }
        Ok(())
    }

    // --- What it says ---

    fn busy(&mut self, what: &str) {
        self.calm();
        if self.in_terminal {
            self.busy = Some(Busy::timed(what));
        } else {
            self.said.adds(format!("  {what}..."));
        }
    }

    fn calm(&mut self) {
        self.busy = None;
    }

    fn says(&mut self, line: &str) {
        self.calm();
        self.said.adds(line.to_owned());
    }

    fn done(&mut self, what: &str) {
        self.says(&view::done(what));
    }

    /// Unless Ctrl-C was pressed.
    fn goes_on(&self) -> Result<(), End> {
        if Halts::halted() {
            Err(End::Halted)
        } else {
            Ok(())
        }
    }

    // --- What is there ---

    fn looks(&mut self) -> Result<(), End> {
        let (have, missing): (Vec<Tool>, Vec<Tool>) = Tool::ALL.into_iter().partition(|tool| data::has(*tool, self.is_mac));
        self.have = have.into_iter().map(|tool| view::name(tool).to_owned()).collect();
        self.finds_clone()?;
        if let Some(folder) = ask::set("CLAUDE_CONFIG_DIR") {
            let (folder, own) = (Path::new(&folder), self.to.home.join(".claude"));
            if folder != own && !data::are_same(folder, &own) {
                return Err(view::other_claude_folder(&self.to.short(folder)).into());
            }
        }
        if !missing.is_empty() || self.clone.is_none() {
            self.tag = data::latest(HEEL).map_err(|_| view::OFFLINE)?;
        }
        self.goes_on()?;
        self.looks_for_tools(&missing)?;
        self.looks_at_heel();
        self.looks_at_herdr();
        self.looks_at_path();
        Ok(())
    }

    fn will(&mut self, text: String, does: Does) {
        self.will.push((text, does));
    }

    fn finds_clone(&mut self) -> Result<(), End> {
        let linked = data::linked_clone(&self.to);
        self.clone = if self.call.here {
            if self.mine.is_empty() || !data::is_heel(self.mine) {
                return Err(view::NOT_IN_HEEL.into());
            }
            if let Some(clone) = linked.filter(|clone| !data::are_same(Path::new(clone), Path::new(self.mine))) {
                return Err(view::is_elsewhere(&self.to.short(&clone), &self.to.short(self.mine)).into());
            }
            Some(self.mine.to_owned())
        } else if linked.is_some() {
            linked
        } else {
            match data::in_place(&self.to) {
                There::Nothing => None,
                There::Heel(clone) => Some(clone),
                There::SomethingElse => return Err(view::is_in_the_way(&self.to.short(&self.to.heel)).into()),
            }
        };
        self.was_there = self.clone.is_some();
        Ok(())
    }

    fn looks_for_tools(&mut self, missing: &[Tool]) -> Result<(), End> {
        let on = Machine {
            is_mac: self.is_mac,
            has_brew: !missing.is_empty() && data::has_brew(),
            has_terminal: Terminal::open().is_some(),
            is_remote: ask::set("SSH_CONNECTION").is_some(),
        };
        let Some(all) = logic::how(missing, &on) else {
            let how = logic::installs_git(ask::has, data::is_root());
            return Err(view::no_git(self.is_mac, how.as_deref()).into());
        };
        let bin = self.to.short(&self.to.bin);
        all.into_iter().for_each(|how| self.will(view::gets(&how, &bin), Does::Gets(how)));
        Ok(())
    }

    fn looks_at_heel(&mut self) {
        let bin = self.to.short(&self.to.bin);
        let Some(clone) = self.clone.clone() else {
            let version = if self.call.main { "from main" } else { self.tag.strip_prefix('v').unwrap_or(&self.tag) };
            let puts = view::puts_heel(version, &self.to.short(&self.to.heel));
            self.will(puts, Does::Heel);
            return self.will(view::links_new(&bin), Does::Link);
        };
        let version = data::heels_version(&clone).unwrap_or_else(|| "Heel".to_owned());
        let shown = self.to.short(&clone);
        if data::is_linked(&clone) {
            self.have.push(format!("{version} ({shown})"));
        } else {
            self.will(view::links(&version, &shown, &bin), Does::Link);
        }
    }

    fn looks_at_herdr(&mut self) {
        match herdr::is_installed().then(|| herdr::hook_is_there("claude")) {
            Some(Ok(true)) => {}
            Some(Err(_)) => self.notes.push(view::OLD_HERDR.to_owned()),
            None | Some(Ok(false)) => self.will(view::ADDS_HOOK.to_owned(), Does::Hook),
        }
        let config = herdr::config_path();
        if !data::is_taken(&config) {
            self.will(view::skips_welcome(&self.to.short(config)), Does::Welcome);
        }
        // As that plugin, herdr is just about to add it by itself.
        if !self.call.plugin && data::lacks_plugin(self.clone.as_deref()) {
            self.will(view::ADDS_PLUGIN.to_owned(), Does::Plugin);
        }
    }

    fn looks_at_path(&mut self) {
        if self.on_path {
            return;
        }
        let shell = ask::set("SHELL").unwrap_or_default();
        let is_there = |name: &str| self.to.home.join(name).exists();
        let bin = self.to.short(&self.to.bin);
        let file = match logic::shell_file(&shell, self.is_mac, is_there) {
            None => return self.notes.push(view::unknown_shell(&bin, shell.rsplit('/').next().unwrap_or_default())),
            Some(ShellFile::Zsh) => ask::set("ZDOTDIR").map_or(self.to.home.clone(), PathBuf::from).join(".zshrc"),
            Some(ShellFile::Bash(name)) => self.to.home.join(name),
            Some(ShellFile::Fish) => ask::set("XDG_CONFIG_HOME")
                .map_or_else(|| self.to.home.join(".config"), PathBuf::from)
                .join("fish/conf.d/heel.fish"),
        };
        if logic::puts_on_path(&data::text(&file)) {
            return;
        }
        let shown = self.to.short(&file);
        if data::can_write(&file) {
            self.will(view::adds_to_path(&bin, &shown), Does::Path(file));
        } else {
            self.notes.push(view::cant_write_shell_file(&shown, logic::path_line(&file)));
        }
    }

    // --- The question ---

    /// The answer comes from the terminal, as get.sh itself comes through the pipe.
    fn asks(&mut self, plan: &str) -> Result<(), End> {
        let mut terminal = Terminal::open().ok_or(view::NO_TERMINAL)?;
        if !ask::prints_to_terminal() {
            terminal.says(plan); // they have to see what they say yes to
        }
        terminal.forgets();
        loop {
            let answer = terminal.asks(view::GO_AHEAD);
            self.goes_on()?;
            match answer.as_deref().map_or(Some(false), logic::is_yes) {
                Some(true) => break,
                Some(false) => {
                    if answer.is_none() {
                        self.says("");
                    }
                    self.says(view::UNCHANGED);
                    return Err(End::No);
                }
                None => self.says(view::Y_OR_N),
            }
        }
        self.says("");
        Ok(())
    }

    // --- What it does ---

    /// Shows that this is at work. What it says is only shown if it fails.
    fn step(&mut self, what: &str, work: impl FnOnce(&Self) -> Result<(), String>) -> Result<(), End> {
        self.busy(what);
        let done = work(self);
        self.calm();
        self.goes_on()?;
        done.map_err(|said| view::failed(what, &said).into())
    }

    /// Runs that, with all that it prints in a file. What it said, if it fails.
    fn runs(&self, command: &str, args: &[&str]) -> Result<(), String> {
        let here = ask::folder().unwrap_or_else(|| "/".to_owned());
        self.logs(|log| ask::printed_to(log, &here, command, args))
    }

    fn logs(&self, work: impl FnOnce(&Path) -> ask::Result<()>) -> Result<(), String> {
        let log = self.log();
        work(&log).map_err(|failed| {
            let said = data::text(&log);
            if said.trim().is_empty() {
                failed.to_string()
            } else {
                said
            }
        })
    }

    fn log(&self) -> PathBuf {
        self.temp.join("log")
    }

    fn does(&mut self, does: &Does) -> Result<(), End> {
        match does {
            Does::Gets(how) => self.gets(how)?,
            Does::Heel => {
                self.step("Heel", Self::gets_heel)?;
                let clone = self.to.heel.display().to_string();
                self.done(&data::heels_version(&clone).unwrap_or_else(|| "Heel".to_owned()));
                self.clone = Some(clone);
            }
            Does::Link => {
                self.step(view::LINKS, Self::links_in)?;
                self.done(view::LINKED);
                let log = data::text(&self.log());
                logic::worth_saying(&log).for_each(|line| self.says(&format!("  {line}")));
            }
            Does::Hook => {
                self.step(view::HOOK, |get| {
                    data::makes_folder(&get.to.home.join(".claude"))?;
                    get.logs(|log| herdr::adds_hook(log, "claude"))
                })?;
                self.done(view::HOOK);
            }
            Does::Welcome => {
                self.step(view::WELCOME, |_| data::skips_welcome(&herdr::config_path()))?;
                self.done(view::WELCOME_IS_OFF);
            }
            Does::Plugin => self.adds_plugin()?,
            Does::Path(file) => {
                self.step("PATH", |_| data::adds_to_path(file))?;
                self.done(view::ON_PATH);
            }
        }
        Ok(())
    }

    fn gets(&mut self, how: &How) -> Result<(), End> {
        let one = |tool: Tool| view::versioned(view::name(tool), data::version_of(tool).as_deref());
        match how {
            How::Claude => {
                self.step(view::name(Tool::Claude), |get| {
                    get.by_installer("https://claude.ai/install.sh", "bash", &[], Tool::Claude)
                })?;
                self.done(&one(Tool::Claude));
            }
            How::Herdr => {
                let folder = format!("HERDR_INSTALL_DIR={}", self.to.bin.display());
                self.step(view::name(Tool::Herdr), |get| {
                    get.by_installer("https://herdr.dev/install.sh", "sh", &[&folder], Tool::Herdr)
                })?;
                self.done(&one(Tool::Herdr));
            }
            How::Git => {
                self.says(view::APPLE_ASKS);
                self.step(view::WAITS_FOR_APPLE, Self::gets_apples_git)?;
                self.done(&one(Tool::Git));
            }
            How::Brew(tools) => {
                for tool in tools {
                    self.step(&view::by_brew(*tool), |get| get.gets_with_brew(*tool))?;
                    self.done(&one(*tool));
                }
            }
            How::Released(tools) => {
                for tool in tools {
                    self.step(view::name(*tool), |get| if *tool == Tool::Jq { get.gets_jq() } else { get.gets_gh() })?;
                    self.done(&one(*tool));
                }
            }
        }
        Ok(())
    }

    fn is_there(&self, tool: Tool) -> Result<(), String> {
        if data::has(tool, self.is_mac) {
            Ok(())
        } else {
            Err(format!("{} still isn't there", tool.command()))
        }
    }

    fn fetches(&self, address: &str, name: &str) -> Result<PathBuf, String> {
        let file = self.temp.join(name);
        let how = ["-fsSL", "--proto", "=https", "--retry", "2", "--connect-timeout", "10", "--max-time", "900", "-o"];
        self.runs("curl", &[&how[..], &[&file.to_string_lossy(), address]].concat())?;
        Ok(file)
    }

    fn by_installer(&self, address: &str, shell: &str, sets: &[&str], tool: Tool) -> Result<(), String> {
        let script = self.fetches(address, &format!("{}.sh", tool.command()))?;
        self.runs("env", &[sets, &[shell, &script.to_string_lossy()]].concat())?;
        self.is_there(tool)
    }

    /// Only that one: not what is there, nor what depends on it.
    fn gets_with_brew(&self, tool: Tool) -> Result<(), String> {
        const ONLY: [&str; 5] = [
            "HOMEBREW_NO_INSTALL_UPGRADE=1",
            "HOMEBREW_NO_INSTALLED_DEPENDENTS_CHECK=1",
            "HOMEBREW_NO_INSTALL_CLEANUP=1",
            "HOMEBREW_NO_ENV_HINTS=1",
            "NONINTERACTIVE=1",
        ];
        self.runs("env", &[&ONLY[..], &["brew", "install", "--formula", tool.command()]].concat())?;
        self.is_there(tool)
    }

    /// That file of a release, once its checksum is found right in the list there.
    fn fetches_whole(&self, release: &str, name: &str, list: &str) -> Result<PathBuf, String> {
        let list = self.fetches(&format!("{release}/{list}"), "sums")?;
        let file = self.fetches(&format!("{release}/{name}"), name)?;
        match data::is_whole(&file, &list, name) {
            Ok(true) => Ok(file),
            Ok(false) => Err(view::wrong_sum(name)),
            Err(error) => Err(format!("{}: {error}", file.display())),
        }
    }

    /// One file.
    fn gets_jq(&self) -> Result<(), String> {
        let release = format!("https://github.com/jqlang/jq/releases/download/{}", data::latest("jqlang/jq")?);
        let name = format!("jq-{}-{}", if self.is_mac { "macos" } else { "linux" }, self.machine);
        data::put(&self.fetches_whole(&release, &name, "sha256sum.txt")?, Tool::Jq, &self.to)?;
        self.is_there(Tool::Jq)
    }

    /// Packed, in a folder of its own.
    fn gets_gh(&self) -> Result<(), String> {
        let tag = data::latest("cli/cli")?;
        let number = tag.strip_prefix('v').unwrap_or(&tag);
        let release = format!("https://github.com/cli/cli/releases/download/{tag}");
        let folder = format!("gh_{number}_{}_{}", if self.is_mac { "macOS" } else { "linux" }, self.machine);
        let name = format!("{folder}.{}", if self.is_mac { "zip" } else { "tar.gz" });
        let file = self.fetches_whole(&release, &name, &format!("gh_{number}_checksums.txt"))?;
        let into = self.temp.join("unpacked");
        data::makes_folder(&into)?;
        let (file, to) = (file.to_string_lossy(), into.to_string_lossy());
        if self.is_mac {
            self.runs("unzip", &["-q", &file, "-d", &to])?;
        } else {
            self.runs("tar", &["-xzf", &file, "-C", &to])?;
        }
        data::put(&into.join(folder).join("bin/gh"), Tool::Gh, &self.to)?;
        self.is_there(Tool::Gh)
    }

    /// Apple's installer asks in a window of its own, and says nothing here.
    fn gets_apples_git(&self) -> Result<(), String> {
        let _ = self.runs("xcode-select", &["--install"]); // it fails if its window is open already
        let is_put = || ask::is_program(Path::new("/Library/Developer/CommandLineTools/usr/bin/git"));
        for _ in 0..1200 {
            if data::has_apples_git() || is_put() || Halts::halted() {
                break;
            }
            ask::pause(Duration::from_secs(3));
        }
        if data::has_apples_git() {
            return self.is_there(Tool::Git);
        }
        Err(if is_put() { view::elsewhere_for_apple(&data::apples_folder()) } else { view::APPLE_TOOK_TOO_LONG.to_owned() })
    }

    fn gets_heel(&self) -> Result<(), String> {
        let half = data::makes_half(&self.to).map_err(|error| format!("{}: {error}", self.to.heel.display()))?;
        let done = self.clones_into(&half).and_then(|()| data::takes_place(&half, &self.to));
        if done.is_err() {
            data::removes(&half);
        }
        done
    }

    fn clones_into(&self, half: &Path) -> Result<(), String> {
        let from = ask::set("HEEL_REPO").unwrap_or_else(|| format!("https://github.com/{HEEL}")); // another one for the tests
        let half = half.to_string_lossy();
        self.logs(|log| git::clones_main(log, &from, &half))?;
        if self.call.main {
            return Ok(());
        }
        git::At(&half).goes_to_tag(&self.tag).map(drop).map_err(|failed| failed.why.to_string())
    }

    /// With --main it stays at the version it has. A new clone is at the right one already, and one that was found may be in use from
    /// another home, with an install.sh that would move it to the latest release.
    fn links_in(&self) -> Result<(), String> {
        self.runs(&format!("{}/install.sh", self.clone.as_deref().unwrap_or_default()), &["--main"])?;
        if data::is_taken(&self.to.bin.join("heel")) {
            Ok(())
        } else {
            Err(data::text(&self.log()))
        }
    }

    /// From Heel's own folder, so that an update of Heel is one of the plugin too.
    fn adds_plugin(&mut self) -> Result<(), End> {
        if !data::lacks_plugin(self.clone.as_deref()) {
            return Ok(());
        }
        self.busy(view::PLUGIN);
        let added = self.logs(|log| herdr::adds_plugin(log, self.clone.as_deref().unwrap_or_default()));
        self.goes_on()?;
        match added {
            Ok(()) => self.done(view::PLUGIN),
            Err(said) => self.says(&view::no_plugin(last_line(&said))),
        }
        Ok(())
    }

    // --- What it offers ---

    /// The Heel that was here before can be older than the latest one. Only one that is at a release, and never without a yes. Only a
    /// plugin is asked, as herdr has just got its latest version: anyone else is told.
    fn offers_update(&mut self) -> Result<(), End> {
        if !self.was_there || self.call.dry || self.call.here || self.call.main {
            return Ok(());
        }
        let clone = self.clone.clone().unwrap_or_default();
        let version = data::heels_version(&clone).unwrap_or_default();
        // On a branch it follows that, even if that is at a release.
        let Some(now) = logic::release(&version).filter(|_| git::At(&clone).on().is_none()) else { return Ok(()) };
        if self.in_terminal {
            self.busy(view::NEWER);
        }
        let latest = data::latest(HEEL);
        self.calm();
        self.goes_on()?;
        let Ok(tag) = latest else { return Ok(()) };
        let newest = tag.strip_prefix('v').unwrap_or(&tag);
        if !logic::is_newer(newest, now) {
            return Ok(());
        }
        let shown = self.to.short(&clone);
        match Terminal::open().filter(|_| self.call.plugin && !self.call.yes) {
            Some(mut terminal) => {
                self.says("");
                terminal.forgets();
                let answer = terminal.asks(&view::asks_to_update(now, &shown, newest));
                self.goes_on()?;
                if answer.as_deref().and_then(logic::is_yes) != Some(true) {
                    self.says(view::STAYS);
                    return Ok(());
                }
            }
            None if self.call.plugin && self.call.yes => {}
            None => {
                self.says(&view::is_out(now, &shown, newest));
                return Ok(());
            }
        }
        self.has_begun = true;
        self.busy(&format!("Heel {newest}"));
        let updated = self.runs(&format!("{clone}/bin/heel"), &["update"]);
        self.goes_on()?;
        match updated {
            Ok(()) => {
                self.done(&data::heels_version(&clone).unwrap_or_else(|| "Heel".to_owned()));
                // It ends well too where git couldn't replace a file, and only git's words say so.
                logic::warnings(&data::text(&self.log())).iter().for_each(|line| self.says(line));
            }
            Err(said) => {
                self.says(&view::cant_update(last_line(&said)));
            }
        }
        Ok(())
    }

    /// A key in herdr's config, which a plugin can't bring. Only in a terminal, and only after a yes.
    fn offers_key(&mut self) {
        let clone = self.clone.clone().unwrap_or_default();
        let knows_key = Path::new(&clone).join("bin/key.sh").exists();
        if self.call.yes || self.call.dry || !knows_key || Terminal::open().is_none() {
            return;
        }
        self.says("");
        let asks = "exec \"$0\" key --ask </dev/tty >/dev/tty 2>&1";
        let _ = ask::in_terminal(None, "sh", &["-c", asks, &format!("{clone}/bin/heel")]);
    }

    fn says_what_next(&mut self) {
        let clone = self.clone.clone().unwrap_or_default();
        let run = if self.on_path { "heel".to_owned() } else { format!("{}/heel", self.to.short(&self.to.bin)) };
        let next = if self.call.plugin {
            view::next_in_herdr(&run, data::key(&clone).as_deref())
        } else {
            // Run in a project: then it's that one.
            let project = data::project(&self.to.home, &clone).map(|at| self.typed(&at));
            view::next(&run, project.as_deref())
        };
        self.says(&next);
        if data::is_logged_out() && !Halts::halted() {
            let gh = Tool::Gh.command();
            let is_far = !self.on_path && self.to.bin.join(gh).exists();
            let gh = if is_far { format!("{}/{gh}", self.to.short(&self.to.bin)) } else { gh.to_owned() };
            self.says(&format!("\n{}", view::logged_out(&gh)));
        }
        for note in self.notes.clone() {
            self.says(&format!("\n{note}"));
        }
        if self.call.plugin {
            self.says("");
        }
    }

    /// A folder as the user can type it: with ~, unless it needs quotes.
    fn typed(&self, folder: &str) -> String {
        let short = self.to.short(folder);
        if short.chars().all(|c| c.is_ascii_alphanumeric() || "_./~+-".contains(c)) {
            short
        } else {
            quoted(folder)
        }
    }
}

fn last_line(said: &str) -> &str {
    said.trim_end().lines().last().unwrap_or_default()
}

#[cfg(test)]
mod tests;
