//! A machine on which nobody has installed anything: a new home folder, and a PATH with only what the system has.

use crate::Done;
use std::ffi::{CStr, OsStr};
use std::os::unix::fs::{symlink, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs, process};

/// Where the system has its own, and nobody else.
const SYSTEM: &str = "/usr/bin:/bin:/usr/sbin:/sbin";

/// What a machine has before anyone installs something on it. The second line is what only some have, or what get.sh gets there.
const TOOLS: &str = "bash sh env echo cat cp mv rm mkdir rmdir chmod ln ls find head tail sed awk grep egrep tr cut sort uniq paste wc date \
     sleep touch mktemp pwd dirname basename readlink tar gzip gunzip unzip shasum sha256sum cmp diff cksum id uname kill tee xargs printf \
     expr seq stat ps df nohup perl setsid python3 python ldd getconf stty sysctl xcrun xcode-select \
     git jq curl ssh apt-get dnf yum pacman zypper apk";

/// Two new folders: the home, and one for what the test itself needs. Both are gone with this.
pub struct Throwaway {
    pub home: PathBuf,
    pub work: PathBuf,
}

impl Throwaway {
    pub fn new() -> Done<Self> {
        let of = fs::canonicalize(env::temp_dir()).map_err(|error| format!("there is no temporary folder: {error}"))?;
        let name = |what: &str| of.join(format!("heel-{what}.{}", process::id()));
        let (home, work) = (name("home"), name("work"));
        // It fails if it's there, so neither is ever another one's.
        let new = |folder: &Path| fs::create_dir(folder).map_err(|error| format!("{}: {error}", folder.display()));
        new(&home)?;
        new(&work).inspect_err(|_| drop(fs::remove_dir(&home)))?;
        // Before there is anything that would take it away.
        if real_home().is_none_or(|real| real == home) {
            return Err("the new home is the real one, or nobody knows that one".to_owned());
        }
        let this = Throwaway { home, work };
        let tools = this.home.join("tools");
        new(&tools)?;
        for tool in TOOLS.split_whitespace() {
            let found = env::split_paths(SYSTEM)
                .map(|folder| folder.join(tool))
                .find(|file| fs::metadata(file).is_ok_and(|about| about.is_file() && about.permissions().mode() & 0o111 != 0));
            if let Some(found) = found {
                symlink(found, tools.join(tool)).map_err(|error| format!("{tool}: {error}"))?;
            }
        }
        // herdr's panes start their own shell, with what this machine puts on its PATH.
        let asked = this.sets(Command::new("/bin/bash").args(["-lc", "command -v heel coordinator"])).output();
        let found = String::from_utf8_lossy(&asked.map_err(|error| format!("bash: {error}"))?.stdout).into_owned();
        if let Some(at) = found.lines().find(|at| !Path::new(at).starts_with(&this.home)) {
            return Err(format!("another heel is on the PATH of every shell here, at {at}"));
        }
        Ok(this)
    }

    /// The environment in there. Nothing that says something about the herdr, the Claude or the repo that this was called from.
    pub fn sets<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        const NOT: [&str; 13] = [
            "HERDR_ENV",
            "HERDR_PANE",
            "HERDR_TAB",
            "HERDR_WORK",
            "HERDR_SOCK",
            "HERDR_BIN",
            "CLAUDE",
            "ANTHROPIC",
            "GIT_",
            "GH_",
            "GITHUB_TOKEN",
            "HEEL_",
            "CARGO",
        ];
        for (name, _) in env::vars_os() {
            let known = name.to_string_lossy();
            if NOT.iter().any(|begin| known.starts_with(begin)) || ["XDG_STATE_HOME", "TURN_FILE"].contains(&&*known) {
                command.env_remove(&name);
            }
        }
        let config = self.home.join(".config");
        command
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &config)
            .env("HERDR_CONFIG_PATH", config.join("herdr/config.toml"));
        command.env("HEEL_ONLY_IN", &self.home).env("PATH", self.home.join("tools")).env("SHELL", "/bin/bash");
        command.env("TERMINAL_SECONDS", "100").env("TERMINAL_PAUSE", "2")
    }
}

impl Drop for Throwaway {
    fn drop(&mut self) {
        let herdr = self.home.join(".local/bin/herdr");
        if herdr.exists() {
            let mut stops = Command::new(herdr);
            self.sets(stops.args(["server", "stop"])).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            let _ = stops.status();
        }
        let _ = Command::new("/bin/chmod").args(["-R", "u+w"]).arg(&self.home).stderr(Stdio::null()).status();
        for folder in [&self.work, &self.home] {
            if let Err(error) = fs::remove_dir_all(folder) {
                eprintln!("{} is still there: {error}", folder.display());
            }
        }
    }
}

/// By the system's own list, as HOME can say anything.
fn real_home() -> Option<PathBuf> {
    // SAFETY: what it gives is there until the next such question, and is copied before that. Nothing else runs here yet.
    let home = unsafe {
        let user = libc::getpwuid(libc::getuid());
        if user.is_null() || (*user).pw_dir.is_null() {
            return None;
        }
        CStr::from_ptr((*user).pw_dir).to_string_lossy().into_owned()
    };
    fs::canonicalize(&home).ok().or(Some(home.into())).filter(|home| !home.as_os_str().is_empty())
}

/// It, as the steps see it, with what the last command said.
pub struct Machine {
    pub home: PathBuf,
    pub work: PathBuf,
    pub out: String,
}

impl Machine {
    /// What get.sh has put there.
    pub fn bin(&self, name: &str) -> PathBuf {
        self.home.join(".local/bin").join(name)
    }

    /// Whether it went well. What it said on both streams is in `out`.
    pub fn runs(&mut self, command: &mut Command) -> Done<bool> {
        let file = self.work.join("said");
        let cant = |error: std::io::Error| format!("{}: {error}", command.get_program().to_string_lossy());
        // To a file, as something that goes on in the background would hold a pipe open.
        let said = fs::File::create(&file).map_err(cant)?;
        let both = said.try_clone().map_err(cant)?;
        let status = command.stdin(Stdio::null()).stdout(both).stderr(said).status();
        let status = status.map_err(|error| format!("{}: {error}", command.get_program().to_string_lossy()))?;
        self.out = String::from_utf8_lossy(&fs::read(&file).unwrap_or_default()).into_owned();
        Ok(status.success())
    }

    /// The same for a program with its words, which has to go well.
    pub fn passes<S: AsRef<OsStr>>(&mut self, program: impl AsRef<OsStr>, words: impl IntoIterator<Item = S>) -> Done {
        let mut command = Command::new(program);
        command.args(words);
        match self.runs(&mut command)? {
            true => Ok(()),
            false => Err(format!("{command:?} failed")),
        }
    }

    /// As if someone typed: see stand_in/terminal.rs.
    pub fn in_terminal(&mut self, steps: &[&str], command: &[&str]) -> Done<bool> {
        let this = env::current_exe().map_err(|error| error.to_string())?;
        self.runs(Command::new(this).arg("terminal").args(steps).arg("--").args(command))
    }

    pub fn has(&self, text: &str) -> Done {
        if self.out.contains(text) {
            Ok(())
        } else {
            Err(format!("it doesn't say: {text}"))
        }
    }

    /// The names of all that is in the home folder, in order.
    pub fn files(&self) -> Vec<PathBuf> {
        let (mut all, mut folders) = (Vec::new(), vec![self.home.clone()]);
        while let Some(folder) = folders.pop() {
            for one in fs::read_dir(folder).into_iter().flatten().flatten() {
                if one.file_type().is_ok_and(|kind| kind.is_dir()) {
                    folders.push(one.path());
                }
                all.push(one.path());
            }
        }
        all.sort();
        all
    }

    /// None of them is new, and none gone.
    pub fn is_as(&self, before: &[PathBuf]) -> bool {
        self.files() == before
    }

    pub fn writes(&self, file: impl AsRef<Path>, text: &str) -> Done {
        let file = file.as_ref();
        fs::create_dir_all(file.parent().unwrap_or(file))
            .and_then(|()| fs::write(file, text))
            .map_err(|error| format!("{}: {error}", file.display()))
    }
}
