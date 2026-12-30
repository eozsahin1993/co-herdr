//! herdr's config as it is on disk, and what herdr says of a new one.

use super::logic::{Cant, Config};
use crate::ask::{herdr, says};
use crate::settings::logic::lines::{bytes, text};
use std::ffi::CString;
use std::fs::{self, DirBuilder, File};
use std::io::{self, BufRead, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::{env, process};

pub fn look() -> Config {
    let path = herdr::config_path();
    let named = path.to_string_lossy().into_owned();
    if !path.exists() {
        return Config { path: named, ..Config::default() };
    }
    let read = if path.is_file() { fs::read(&path).ok() } else { None };
    let cant = match &read {
        None => Some(Cant::Read),
        Some(_) if !is_writable(&path) => Some(Cant::Write),
        Some(_) if !path.parent().is_some_and(is_writable) => Some(Cant::WriteFolder), // the backup goes there
        Some(_) => None,
    };
    Config { path: named, text: read.map(|read| text(&read)), cant }
}

fn is_writable(path: &Path) -> bool {
    // SAFETY: it only reads the path.
    CString::new(path.as_os_str().as_bytes()).is_ok_and(|path| unsafe { libc::access(path.as_ptr(), libc::W_OK) } == 0)
}

/// Gives herdr's config that content, and says where the old one is kept, if there was one. It's written into the file itself,
/// which may be a link into someone's dotfiles. If that fails, as on a full disk, it gets back what it had.
pub fn write(config: &Config, new: &str) -> io::Result<Option<String>> {
    let path = Path::new(&config.path);
    fs::create_dir_all(path.parent().unwrap_or(path))?;
    let Some(old) = &config.text else { return fs::write(path, bytes(new)).map(|()| None) };
    let kept = free_name(&format!("{}.before-heel", config.path));
    fs::copy(path, &kept).inspect_err(|_| drop(fs::remove_file(&kept)))?;
    if let Ok(changed) = fs::metadata(path).and_then(|file| file.modified()) {
        let _ = File::options().append(true).open(&kept).and_then(|file| file.set_modified(changed));
    }
    fs::write(path, bytes(new)).inspect_err(|_| drop(fs::write(path, bytes(old))))?;
    Ok(Some(kept))
}

/// Never that of an earlier one.
fn free_name(name: &str) -> String {
    let is_free = |name: &String| Path::new(name).symlink_metadata().is_err();
    let dated = format!("{name}.{}", crate::time::in_a_name(crate::time::now()));
    let more = (2..).map(|n| format!("{dated}-{n}"));
    [name.to_owned(), dated.clone()].into_iter().chain(more).find(is_free).unwrap_or(dated)
}

/// A new config, in a folder of its own until it's asked about.
pub struct Trial(PathBuf);

impl Trial {
    pub fn new(new: &str) -> io::Result<Self> {
        let folder = |n: u32| env::temp_dir().join(format!("heel-config-{}-{n}", process::id()));
        let made = |n: u32| DirBuilder::new().mode(0o700).create(folder(n)).map(|()| Trial(folder(n)));
        let is_taken = |error: &io::Error| error.kind() == io::ErrorKind::AlreadyExists;
        let mut tried = (0..100).map(made).skip_while(|made| made.as_ref().err().is_some_and(is_taken));
        let trial = tried.next().unwrap_or_else(|| Err(io::ErrorKind::AlreadyExists.into()))?;
        fs::write(trial.file(), bytes(new))?;
        Ok(trial)
    }

    fn file(&self) -> PathBuf {
        self.0.join("config.toml")
    }

    /// herdr itself says whether it accepts it, before anything is changed. Else it's what it says.
    pub fn is_accepted(&self) -> Result<(), String> {
        herdr::accepts(&self.file())
    }

    /// What is another in it.
    pub fn difference(&self, config: &Config) -> String {
        says("diff", &[&config.path, &self.file().to_string_lossy()]).unwrap_or_default()
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn manifest_path() -> PathBuf {
    crate::clone().join("herdr-plugin.toml")
}

/// What says what the plugin is called.
pub fn manifest() -> String {
    fs::read_to_string(manifest_path()).unwrap_or_default()
}

/// Once the user has said no, the installer doesn't ask again, though each update comes by there.
fn no_key() -> PathBuf {
    crate::state().join("no-key")
}

pub fn has_said_no() -> bool {
    no_key().exists()
}

pub fn says_no() {
    let _ = fs::create_dir_all(crate::state()).and_then(|()| fs::write(no_key(), ""));
}

pub fn forgets_the_no() {
    let _ = fs::remove_file(no_key());
}

/// What the user types, or None if there is nobody.
pub fn answer(question: &str) -> Option<String> {
    print!("{question}");
    io::stdout().flush().ok()?;
    let mut answer = String::new();
    io::stdin().lock().read_line(&mut answer).ok()?;
    answer.ends_with('\n').then_some(answer)
}
