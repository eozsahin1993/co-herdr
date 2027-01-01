//! What is on this machine, and what gets put there.

use super::logic::{self, Tool};
use crate::ask::{self, git, herdr, path_of, set};
use sha2::{Digest, Sha256};
use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Where things go.
pub struct Places {
    pub home: PathBuf,
    /// ~/.local/bin
    pub bin: PathBuf,
    /// Heel's own folder, if there is none yet.
    pub heel: PathBuf,
}

impl Places {
    /// None if HOME isn't set to a folder: never the one that the system knows for this user.
    pub fn now() -> Option<Self> {
        let home = set("HOME").map(PathBuf::from).filter(|home| home.is_dir())?;
        Some(Places { bin: home.join(".local/bin"), heel: home.join(".local/share/heel"), home })
    }

    /// With ~ for the home folder.
    pub fn short(&self, path: impl AsRef<Path>) -> String {
        let path = path.as_ref();
        match path.strip_prefix(&self.home) {
            Ok(rest) if rest != Path::new("") => format!("~/{}", rest.display()),
            _ => path.display().to_string(),
        }
    }
}

pub fn are_same(one: &Path, other: &Path) -> bool {
    crate::system::are_same(one, other)
}

/// Whether this user can write there, or make it, if there is nothing.
pub fn can_write(file: &Path) -> bool {
    let at = file.ancestors().find(|at| at.symlink_metadata().is_ok()).unwrap_or(Path::new("/"));
    let Ok(at) = CString::new(at.as_os_str().as_bytes()) else { return false };
    // SAFETY: a path that ends with a zero, and nothing is changed.
    unsafe { libc::access(at.as_ptr(), libc::W_OK) == 0 }
}

pub fn is_root() -> bool {
    // SAFETY: it only answers.
    unsafe { libc::getuid() == 0 }
}

// --- What is there ---

/// A Mac has a stand-in for git, which only offers to install Apple's tools.
pub fn has(tool: Tool, is_mac: bool) -> bool {
    let at = path_of(tool.command());
    let is_apples = tool == Tool::Git && is_mac && at.as_deref() == Some(Path::new("/usr/bin/git"));
    at.is_some() && (!is_apples || has_apples_git())
}

/// The folder that xcode-select names can be gone, as after an upgrade of macOS.
pub fn has_apples_git() -> bool {
    let at = apples_folder();
    !at.is_empty() && ask::is_program(&Path::new(&at).join("usr/bin/git"))
}

pub fn apples_folder() -> String {
    ask::run("xcode-select", &["-p"]).unwrap_or_default().trim_end().to_owned()
}

/// What kind of system and of machine this is, in the words of uname.
pub fn kind() -> (String, String) {
    let says = |what| ask::run("uname", &[what]).unwrap_or_default().trim_end().to_owned();
    (says("-s"), says("-m"))
}

/// Homebrew, where this user may install with it.
pub fn has_brew() -> bool {
    if is_root() || !ask::has("brew") {
        return false;
    }
    let cellar = ask::run("brew", &["--cellar"]).unwrap_or_default();
    let cellar = Path::new(cellar.trim_end());
    cellar.is_dir() && can_write(cellar)
}

/// The number of the version that it says it is.
pub fn version_of(tool: Tool) -> Option<String> {
    let said = ask::run(tool.command(), &["--version"]).ok()?;
    logic::number_in(&said).map(str::to_owned)
}

/// The clone that the command leads to: that in ~/.local/bin, or else the one on the PATH.
pub fn linked_clone(to: &Places) -> Option<String> {
    let links = [Some(to.bin.join("heel")), path_of("heel")];
    links.into_iter().flatten().find_map(|link| {
        let command = fs::read_link(link).ok()?;
        let clone = command.to_str()?.strip_suffix("/bin/heel")?.to_owned();
        (command.is_absolute() && is_heel(&clone)).then_some(clone)
    })
}

/// Whether that folder is one of Heel's.
pub fn is_heel(folder: &str) -> bool {
    ["bin/heel", "install.sh"].iter().all(|file| ask::is_program(&Path::new(folder).join(file)))
}

/// What is in Heel's own place.
pub enum There {
    Nothing,
    /// From a run that was stopped before it was linked.
    Heel(String),
    SomethingElse,
}

pub fn in_place(to: &Places) -> There {
    let place = to.heel.display().to_string();
    if to.heel.symlink_metadata().is_err() {
        There::Nothing
    } else if is_heel(&place) && to.heel.join(".git").exists() {
        There::Heel(place)
    } else {
        There::SomethingElse
    }
}

/// What the clone says of its version. Without its program its command would fetch that first, and nothing is changed before the user
/// has said yes: then this one tells it.
pub fn heels_version(clone: &str) -> Option<String> {
    let said = if has_program(clone) {
        ask::run_to_its_end(&format!("{clone}/bin/heel"), &["--version"]).ok()?
    } else {
        crate::version::of(clone)
    };
    Some(said.trim_end().to_owned()).filter(|said| !said.is_empty())
}

/// Whether the program of that clone is there, or it's from before there was one.
fn has_program(clone: &str) -> bool {
    let names = format!("{clone}/dashboard/binary.sh");
    !Path::new(&names).exists() || ask::run("bash", &["-c", "source \"$0\" && [ -x \"$program\" ]", &names]).is_ok()
}

/// Whether its install.sh has nothing left to do. That may need herdr, for herdr's own skill. Not without its program, which even a dry
/// run of that would fetch.
pub fn is_linked(clone: &str) -> bool {
    let left = || ask::run_to_its_end(&format!("{clone}/install.sh"), &["--dry-run"]);
    herdr::is_installed() && has_program(clone) && left().is_ok_and(|left| !left.lines().any(|line| line.starts_with("would")))
}

/// Whether herdr has Heel as a plugin from nowhere yet, and can have one. An old Heel has no manifest, and an old herdr no plugins.
pub fn lacks_plugin(clone: Option<&str>) -> bool {
    let has = |id: &str| if herdr::is_installed() { herdr::knows_plugin(id) } else { Ok(false) };
    match clone {
        None => has("heel").is_ok(),
        Some(clone) => {
            let manifest = fs::read_to_string(Path::new(clone).join("herdr-plugin.toml")).unwrap_or_default();
            logic::plugins_id(&manifest).is_some_and(|id| has(id).is_ok_and(|has| !has))
        }
    }
}

/// Whether anything is there, also a link that leads nowhere.
pub fn is_taken(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// The tag of the latest release of that project at GitHub.
pub fn latest(project: &str) -> Result<String, String> {
    let how =
        ["-fsSLI", "--retry", "2", "--connect-timeout", "10", "--max-time", "30", "-o", "/dev/null", "-w", "%{url_effective}"];
    let address = format!("https://github.com/{project}/releases/latest");
    let said = ask::run_to_its_end("curl", &[&how[..], &[&address]].concat()).map_err(|failed| failed.why.to_string())?;
    logic::tag_of(said.trim_end()).map(str::to_owned).ok_or_else(|| format!("no release at https://github.com/{project}"))
}

/// The project whose folder this is run in, unless it's all of home, or Heel itself.
pub fn project(home: &Path, clone: &str) -> Option<String> {
    let here = git::At(&ask::folder()?).run(&["rev-parse", "--show-toplevel"]).ok()?.trim_end_matches('\n').to_owned();
    let is_one = !here.is_empty() && git::At(&here).commit("HEAD").is_some();
    (is_one && !are_same(Path::new(&here), home) && !are_same(Path::new(&here), Path::new(clone))).then_some(here)
}

/// The words for the key that opens the coordinator, if there is one.
pub fn key(clone: &str) -> Option<String> {
    let words = ask::run_to_its_end(&format!("{clone}/bin/heel"), &["key", "--words"]).ok()?;
    Some(words.trim_end().to_owned())
}

// --- What gets put there ---

/// Whether that file has the checksum that it has in the list.
pub fn is_whole(file: &Path, list: &Path, name: &str) -> io::Result<bool> {
    let list = fs::read_to_string(list)?;
    let sum: String = Sha256::digest(fs::read(file)?).iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(logic::sum_of(name, &list) == Some(sum.as_str()))
}

/// Puts a program into ~/.local/bin, whole or not at all.
pub fn put(from: &Path, tool: Tool, to: &Places) -> Result<(), String> {
    let name = tool.command();
    let (new, at) = (to.bin.join(format!(".{name}.new")), to.bin.join(name));
    if is_taken(&at) {
        return Err(format!("{} is in the way: move it away first", at.display()));
    }
    let copies = || {
        fs::create_dir_all(&to.bin)?;
        let _ = fs::remove_file(&new);
        fs::copy(from, &new)?;
        fs::set_permissions(&new, fs::Permissions::from_mode(0o755))
    };
    let undoes = |why: String| {
        let _ = fs::remove_file(&new);
        why
    };
    copies().map_err(|error| undoes(format!("{}: {error}", new.display())))?;
    // Tried in that folder, as some systems run nothing in the one for temporary files.
    ask::run(&new.to_string_lossy(), &["--version"])
        .map_err(|failed| undoes(format!("{}\nthis {name} doesn't run here", failed.why)))?;
    fs::rename(&new, &at).map_err(|error| undoes(format!("{}: {error}", at.display())))
}

/// A folder next to Heel's place for its clone, so that what is in that place is always whole.
pub fn makes_half(to: &Places) -> io::Result<PathBuf> {
    let beside = to.heel.parent().unwrap_or(&to.home);
    fs::create_dir_all(beside)?;
    // In a container, each run can have the same number.
    let make = |n: u32| {
        let half = beside.join(format!("heel.new.{}-{n}", std::process::id()));
        fs::create_dir(&half).map(|()| half)
    };
    let is_free = |made: &io::Result<PathBuf>| !matches!(made, Err(error) if error.kind() == io::ErrorKind::AlreadyExists);
    let half = (0..100).map(make).find(is_free).unwrap_or_else(|| Err(io::ErrorKind::AlreadyExists.into()))?;
    fs::set_permissions(&half, fs::Permissions::from_mode(0o755))?;
    Ok(half)
}

/// What runs that were killed have left: the folders that `makes_half` and get.sh make. Those two are only this user's to read or in a
/// folder of theirs, have a name that nothing else has, and are a day old, as one may still wait for its yes or a slow network.
pub fn clears_halves(to: &Places, temp: &Path) {
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
    let is_half = |name: &str| {
        let numbers = name.strip_prefix("heel.new.").and_then(|rest| rest.split_once('-'));
        numbers.is_some_and(|(process, n)| is_number(process) && is_number(n))
    };
    let is_made = |begins: &str, name: &str| {
        name.strip_prefix(begins).is_some_and(|rest| rest.len() == 6 && rest.bytes().all(|c| c.is_ascii_alphanumeric()))
    };
    clears_old(to.heel.parent(), is_half);
    clears_old(Some(&to.home), |name| is_made(".heel-get.", name));
    clears_old(temp.parent().filter(|_| is_made_by_get(temp)), |name| is_made("heel-get.", name));
}

fn clears_old(folder: Option<&Path>, is_ours: impl Fn(&str) -> bool) {
    const DAY: Duration = Duration::from_secs(24 * 3600);
    for one in folder.and_then(|folder| fs::read_dir(folder).ok()).into_iter().flatten().flatten() {
        // Of a link, this is the link itself.
        let is_old = |file: &fs::Metadata| {
            file.is_dir()
                && file.uid() == unsafe { libc::getuid() } // SAFETY: it only answers
                && file.modified().is_ok_and(|at| at.elapsed().is_ok_and(|age| age > DAY))
        };
        if one.file_name().to_str().is_some_and(&is_ours) && one.metadata().is_ok_and(|file| is_old(&file)) {
            removes(&one.path());
        }
    }
}

/// Into its place, unless something is there by now.
pub fn takes_place(half: &Path, to: &Places) -> Result<(), String> {
    if is_taken(&to.heel) {
        return Err(format!("{} is there by now", to.heel.display()));
    }
    fs::rename(half, &to.heel).map_err(|error| format!("{}: {error}", to.heel.display()))
}

/// The folder that get.sh made for this run. It goes with this, also if something breaks off. Only by the name that get.sh gives, as this
/// is a word that anyone can type.
pub struct Made<'a>(pub &'a Path);

impl Drop for Made<'_> {
    fn drop(&mut self) {
        let Made(temp) = self;
        if is_made_by_get(temp) {
            removes(temp);
        }
    }
}

fn is_made_by_get(temp: &Path) -> bool {
    let name = temp.file_name().unwrap_or_default().to_string_lossy();
    let is_folder = temp.symlink_metadata().is_ok_and(|temp| temp.is_dir());
    temp.is_absolute() && is_folder && name.trim_start_matches('.').starts_with("heel-get.")
}

pub fn removes(folder: &Path) {
    let _ = fs::remove_dir_all(folder);
}

/// herdr's config, with nothing but that. Never over one that is there by now.
pub fn skips_welcome(config: &Path) -> Result<(), String> {
    let writes = || {
        fs::create_dir_all(config.parent().unwrap_or(Path::new("/")))?;
        File::create_new(config)?.write_all(b"onboarding = false\n")
    };
    writes().map_err(|error| format!("{}: {error}", config.display()))
}

/// The line that puts ~/.local/bin on the PATH, at the end of the shell's own file. Not behind a last line without an end, and not if it's
/// there by now, as from another run beside this one.
pub fn adds_to_path(file: &Path) -> Result<(), String> {
    let adds = || {
        fs::create_dir_all(file.parent().unwrap_or(Path::new("/")))?;
        let is = text(file);
        if logic::puts_on_path(&is) {
            return Ok(());
        }
        let is_open = !is.is_empty() && !is.ends_with('\n');
        let line = logic::path_line(file);
        let text = format!("{}\n# Where Heel puts heel\n{line}\n", if is_open { "\n" } else { "" });
        OpenOptions::new().append(true).create(true).open(file)?.write_all(text.as_bytes())
    };
    adds().map_err(|error| format!("{}: {error}", file.display()))
}

pub fn makes_folder(folder: &Path) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))
}

pub fn text(file: &Path) -> String {
    String::from_utf8_lossy(&fs::read(file).unwrap_or_default()).into_owned()
}
