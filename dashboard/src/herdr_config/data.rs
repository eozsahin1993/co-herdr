//! herdr's config as it is on disk, and what herdr says of a new one.

use super::logic::{Cant, Config, Left, Unwritten};
use crate::ask::{herdr, says};
use crate::settings::logic::lines::{bytes, text};
use crate::system::{is_nothing, lost_on_the_way, place_to_keep, Calm};
use std::ffi::CString;
use std::fs::{self, DirBuilder, File};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::{env, process};

/// What gives a file its content.
type Writes<'a> = &'a mut dyn FnMut(&Path, &[u8]) -> io::Result<()>;

pub fn look() -> Config {
    look_at(&herdr::config_path())
}

/// That one, or a copy of it.
pub fn look_at(path: &Path) -> Config {
    let named = path.to_string_lossy().into_owned();
    if !path.exists() {
        return Config { path: named, ..Config::default() };
    }
    let read = if path.is_file() { fs::read(path).ok() } else { None };
    let cant = match &read {
        None => Some(Cant::Read),
        Some(_) if !is_writable(path) => Some(Cant::Write),
        Some(_) if !is_writable(folder_of(path)) => Some(Cant::WriteFolder), // the backup goes there
        Some(_) => None,
    };
    Config { path: named, text: read.map(|read| text(&read)), cant }
}

/// Why what is in that file can't be told. None if there is no such file, and no folder on the way there that is only away.
pub fn cant_read(path: &str) -> Option<String> {
    let path = Path::new(path);
    let error = fs::read(path).err()?;
    if !is_nothing(&error) {
        return Some(error.to_string());
    }
    let lost = lost_on_the_way(path)?;
    let it = if lost == path { "it".to_owned() } else { lost.display().to_string() };
    Some(format!("{it} leads to what isn't there now"))
}

/// For a name alone, as in HERDR_CONFIG_PATH=config.toml, it's the one that this runs in.
fn folder_of(path: &Path) -> &Path {
    path.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."))
}

fn is_writable(path: &Path) -> bool {
    // SAFETY: it only reads the path.
    CString::new(path.as_os_str().as_bytes()).is_ok_and(|path| unsafe { libc::access(path.as_ptr(), libc::W_OK) } == 0)
}

/// Gives herdr's config that content, and says where the old one is kept, if there was one. It's written into the file itself,
/// which may be a link into someone's dotfiles. If that fails, as on a full disk, it gets back what it had.
pub fn write(config: &Config, new: &str) -> Result<Option<String>, Unwritten> {
    write_by(&mut |path, text| fs::write(path, text), config, new)
}

/// With `writes` in place of the disk, as a test can't fill that up.
pub fn write_by(writes: Writes, config: &Config, new: &str) -> Result<Option<String>, Unwritten> {
    let _calm = Calm::new(); // halfway, it would be neither the old one nor the new one
    let path = Path::new(&config.path);
    let before = |error: io::Error| Unwritten { why: error.to_string(), left: Left::AsItWas };
    fs::create_dir_all(folder_of(path)).map_err(before)?;
    let Some(old) = &config.text else { return writes(path, &bytes(new)).map(|()| None).map_err(before) };
    let kept = place_to_keep(path).to_string_lossy().into_owned();
    fs::copy(path, &kept).inspect_err(|_| drop(fs::remove_file(&kept))).map_err(before)?;
    if let Ok(changed) = fs::metadata(path).and_then(|file| file.modified()) {
        let _ = File::options().append(true).open(&kept).and_then(|file| file.set_modified(changed));
    }
    match writes(path, &bytes(new)) {
        Ok(()) => Ok(Some(kept)),
        Err(error) => {
            let left = if writes(path, &bytes(old)).is_ok() { Left::Back(kept) } else { Left::OnlyIn(kept) };
            Err(Unwritten { why: error.to_string(), left })
        }
    }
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
