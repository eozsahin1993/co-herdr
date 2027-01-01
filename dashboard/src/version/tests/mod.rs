//! The versions, and the words for them. With the real git and the real scripts they are in tests/checks/version.rs.

use super::logic::{is_version, newest, of_address, At, Since};
use super::{of, view};
use crate::world::World;

#[test]
fn only_a_whole_version_is_one() {
    for tag in ["v0.1.0", "v0.0.0", "v10.20.30"] {
        assert!(is_version(tag), "{tag}");
    }
    let others =
        ["", "v", "0.1.0", "v0.1", "v0.1.0.0", "v0.1.0-rc.1", "v01.0.0", "v0.1.x", "v0..1", "v1.2.3 ", "panes-0123456789ab"];
    for tag in others {
        assert!(!is_version(tag), "{tag}");
    }
    let tags = ["v9.0.0-rc.1", "v0.2.0", "v0.1.0"].map(str::to_owned);
    assert_eq!(newest(&tags), Some("v0.2.0"));
    assert_eq!(newest(&tags[..1]), None);
}

#[test]
fn the_latest_release_is_where_github_goes_on_to() {
    let releases = "https://github.com/eozsahin1993/herdr-heel/releases";
    assert_eq!(of_address(&format!("{releases}/tag/v0.4.0")), Some("v0.4.0"));
    // Without one it's the list. And what a network's login page or another tag is called is no version.
    for address in
        [releases.to_owned(), format!("{releases}/latest"), format!("{releases}/tag/panes-0123456789ab"), String::new()]
    {
        assert_eq!(of_address(&address), None, "{address}");
    }
}

#[test]
fn it_says_what_is_checked_out() {
    let since = |last: Option<(&str, usize)>, branch: Option<&str>| {
        let last = last.map(|(tag, count)| (tag.to_owned(), count));
        Err(Since { last, commit: "abc1234".to_owned(), branch: branch.map(str::to_owned) })
    };
    let says = |at, is_changed| view::version(&At { at, is_changed });
    assert_eq!(says(Ok("v0.4.0".to_owned()), false), "Heel 0.4.0");
    assert_eq!(says(Ok("v0.4.0".to_owned()), true), "Heel 0.4.0, with changes of your own");
    assert_eq!(says(since(Some(("v0.4.0", 1)), Some("main")), false), "Heel 0.4.0 and 1 commit since (abc1234 on main)");
    assert_eq!(says(since(Some(("v0.4.0", 20)), None), false), "Heel 0.4.0 and 20 commits since (abc1234)");
    assert_eq!(says(since(None, Some("feat/x")), true), "Heel, no release yet (abc1234 on feat/x), with changes of your own");
}

#[test]
fn a_plain_copy_has_none() {
    let w = World::new();
    let copy = w.folder().join("copy").to_string_lossy().into_owned();
    assert_eq!(of(&copy), format!("Heel, version unknown: {copy} isn't a git clone"));
}
