//! How a change gets into the config, and what is left of it if it doesn't.

use super::super::data::{look, write_by};
use super::super::logic::Unwritten;
use super::super::view;
use super::*;
use std::io;

/// What the disk does with each write, one after another: does it, or is full and leaves the file empty.
fn unwritten(does: &[bool]) -> Unwritten {
    let mut does = does.iter();
    let mut writes = |path: &Path, text: &[u8]| {
        let does = *does.next().expect("it wrote once more");
        fs::write(path, if does { text } else { b"" })?;
        if does {
            Ok(())
        } else {
            Err(io::Error::other("the disk is full"))
        }
    };
    write_by(&mut writes, &look(), "new\n").unwrap_err()
}

#[test]
fn on_a_full_disk_it_gets_back_what_it_had() {
    let (_w, config) = world("onboarding = false\n");
    let (path, kept) = (config.display().to_string(), backup(&config).display().to_string());
    let said = format!("couldn't write {path}: the disk is full. It's as it was before, and there is a copy of that in {kept}");
    let why = unwritten(&[false, true]);
    assert_eq!(view::sidebar::cant_write(&path, &why), format!("sidebar: {said}"));
    assert_eq!(view::key::cant_write(&path, &why), format!("heel: {said}"));
    assert_eq!((read(&config), read(&kept)), ("onboarding = false\n".to_owned(), "onboarding = false\n".to_owned()));
}

#[test]
fn if_it_cant_have_that_back_it_says_where_that_is() {
    let (_w, config) = world("onboarding = false\n");
    let (path, kept) = (config.display().to_string(), backup(&config).display().to_string());
    let said = view::sidebar::cant_write(&path, &unwritten(&[false, false]));
    let end = format!(". What was in it is in {kept} now: copy that back by hand");
    assert_eq!(said, format!("sidebar: couldn't write {path}: the disk is full{end}"));
    assert_eq!((read(&config), read(&kept)), (String::new(), "onboarding = false\n".to_owned()));
}

#[test]
fn without_an_old_one_there_is_nothing_to_give_back() {
    let w = World::new();
    let path = w.folder().join(".config/herdr/config.toml").display().to_string();
    let said = view::sidebar::cant_write(&path, &unwritten(&[false]));
    assert_eq!(said, format!("sidebar: couldn't write {path}: the disk is full"));
}
