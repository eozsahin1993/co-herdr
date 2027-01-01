//! Run again where Heel is, and a newer version is out.

use super::*;
use crate::get::data::Places;
use crate::get::{End, Get};
use crate::resume::Said;
use crate::world::World;

/// Heel 0.4.0, from a release, and 0.5.0 is out.
fn before() -> World {
    let w = World::new();
    w.says("latest", "v0.5.0");
    let home = w.folder().to_string_lossy().into_owned();
    w.state().folder = Some(home);
    w.write("version", "Heel 0.4.0\n");
    w.script(
        "clone/bin/heel",
        "#!/bin/sh\nh=${0%/clone/bin/heel}\ncase $1 in --version) cat \"$h/version\" ;; update) . \"$h/updates\" ;; esac\n",
    );
    w.write("updates", "echo 'Heel 0.5.0' >\"$h/version\"\n");
    w
}

/// What it says then, after it found that Heel.
fn offers(w: &World, words: &[&str]) -> (Result<(), End>, String) {
    let temp = w.folder().join("temp").to_string_lossy().into_owned();
    std::fs::create_dir_all(&temp).unwrap();
    let to = Places { home: w.folder().clone(), bin: w.folder().join(".local/bin"), heel: w.folder().join("clone") };
    let mut get = Get::new(logic::call(words).unwrap(), to, (&temp, ""), Said::new(false));
    get.clone = Some(w.folder().join("clone").to_string_lossy().into_owned());
    get.was_there = true;
    let ended = get.offers_update();
    (ended, get.said.lines.join("\n"))
}

fn is_at(w: &World, version: &str) -> bool {
    std::fs::read_to_string(w.folder().join("version")).unwrap() == format!("Heel {version}\n")
}

#[test]
fn a_plugin_asks_in_a_terminal() {
    let w = before();
    w.with("terminal");
    w.says("types", "\nn\nwhat\n");
    let (ended, said) = offers(&w, &["--plugin"]);
    assert!(ended.is_ok() && is_at(&w, "0.5.0") && said.ends_with("✓ Heel 0.5.0"), "{said}");
    let asked = w.asked().join("\n");
    assert!(asked.contains("Heel 0.4.0 is here already, in ~/clone, and 0.5.0 is out. Update it? [Y/n]"), "{asked}");
    // Only a yes is one: not a no, nor a word that isn't known, nor the end of the input.
    w.write("version", "Heel 0.4.0\n");
    for _ in 0..3 {
        let (_, said) = offers(&w, &["--plugin"]);
        assert!(is_at(&w, "0.4.0") && said.ends_with(view::STAYS), "{said}");
    }
}

#[test]
fn who_isnt_asked_is_told() {
    let w = before();
    let says = "Heel 0.4.0 is here, in ~/clone, and 0.5.0 is out. To update it: heel update";
    assert_eq!(offers(&w, &[]).1, says);
    assert_eq!(offers(&w, &["--plugin"]).1, says);
    w.with("terminal");
    for words in [&[][..], &["--yes"]] {
        assert_eq!(offers(&w, words).1, says);
    }
    assert!(w.asked().is_empty());
    assert!(is_at(&w, "0.4.0"));
    // But for a plugin whose install was said yes to: herdr has just got its latest version.
    w.without("terminal");
    assert!(offers(&w, &["--plugin", "--yes"]).1.ends_with("✓ Heel 0.5.0") && is_at(&w, "0.5.0"));
}

#[test]
fn it_says_nothing_where_there_is_nothing_to_update() {
    let w = before();
    for words in ["--main", "--here", "--dry-run"] {
        assert_eq!(offers(&w, &[words]), (Ok(()), String::new()), "{words}");
    }
    for version in ["Heel 0.5.0", "Heel 0.6.0", "Heel 0.4.0 and 3 commits since (abc1234)", ""] {
        w.write("version", &format!("{version}\n"));
        assert_eq!(offers(&w, &[]).1, "", "{version}");
    }
    w.write("version", "Heel 0.4.0\n");
    w.says("clone-on", "main\n");
    assert_eq!(offers(&w, &[]).1, "");
    w.without("clone-on");
    w.with("offline");
    assert_eq!(offers(&w, &[]), (Ok(()), String::new()));
}

#[test]
fn an_update_that_fails_says_why() {
    let w = before();
    w.write("updates", "echo first; echo \"heel: linking it in didn't work: see above. Once that's sorted out, run heel update again\" >&2; exit 1\n");
    let (ended, said) = offers(&w, &["--plugin", "--yes"]);
    let why = "  The update didn't work: linking it in didn't work. Once that's sorted out, run heel update again";
    assert!(ended.is_ok() && said.ends_with(why), "{said}");
}
