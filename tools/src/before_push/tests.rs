use super::place::{ours, Place};
use std::collections::BTreeSet;
use std::path::Path;
use std::{env, fs};

const RUNNING: &str = "\
  1     0     1 Ss   /sbin/launchd
 10     1    10 S    /Applications/Browser --open https://example.com
 11    10    10 S    its child
 20     1    20 S    vi /tmp/before-push.0123456789
 21     1    21 S    vi /tmp/before-push.012345678/x
 30     1    30 S    bash /tmp/before-push.0123456789/repo/later.sh
 31    30    30 S    sleep 60
 32    31    31 S    its child
 33     1    33 Z    /tmp/before-push.0123456789/repo/zombie.sh
 40     1    41 S    one of the group
 50     1    50 S    one from before
";

fn numbers(all: impl IntoIterator<Item = u32>) -> BTreeSet<u32> {
    all.into_iter().collect()
}

#[test]
fn a_run_is_its_group_its_folder_and_what_these_have_started() {
    let folder = Path::new("/tmp/before-push.0123456789");
    assert_eq!(ours(RUNNING, &numbers([]), Some(41), folder), numbers([30, 31, 32, 40]));
    assert_eq!(ours(RUNNING, &numbers([50, 60]), None, folder), numbers([30, 31, 32, 50]));
    assert_eq!(ours(RUNNING, &numbers([]), None, Path::new("/tmp/before-push.none")), numbers([]));
    // One without a name would have all that names a web address.
    assert_eq!(ours(RUNNING, &numbers([]), None, Path::new("/")), numbers([]));
    assert_eq!(ours(RUNNING, &numbers([]), None, Path::new("")), numbers([]));
}

/// Whatever is at its path by the time that it's over: only what was made there is deleted.
#[test]
fn only_the_folder_that_was_made_is_deleted() {
    let of = env::temp_dir();
    let made = || Place::new_in(&of).expect("can't make it");
    let place = made();
    let path = place.path().to_owned();
    fs::write(path.join("one"), "").expect("can't write");
    drop(place);
    assert!(!path.exists());

    let (place, theirs) = (made(), made());
    let path = place.path().to_owned();
    fs::write(theirs.path().join("one"), "").expect("can't write");
    fs::remove_dir(&path).expect("it's empty");
    std::os::unix::fs::symlink(theirs.path(), &path).expect("can't link");
    drop(place);
    assert!(theirs.path().join("one").exists() && path.symlink_metadata().is_ok());
    fs::remove_file(&path).expect("it's a link");

    let place = made();
    let path = place.path().to_owned();
    fs::rename(&path, theirs.path().join("away")).expect("can't move it");
    fs::create_dir(&path).expect("can't make another");
    drop(place);
    assert!(path.exists());
    fs::remove_dir(&path).expect("it's empty");
}
