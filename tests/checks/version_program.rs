//! What panes.yml does on main with the programs that it has built: `tools program`. gh is a stand-in, so nothing is published.

use crate::check::{root, Check};

/// A gh that has the releases that are named in `there`, and says what it was told to do. An upload fails as often as `fails` has lines.
fn with_gh() -> Check {
    let c = Check::new();
    c.script(
        "gh/gh",
        r#"#!/usr/bin/env bash
case $1-$2 in
  release-view) grep -qx -- "$3" "$T/there" 2>/dev/null ;;
  release-create) echo "$*" >>"$T/done"; echo "$3" >>"$T/there" ;;
  release-upload)
    echo "$1 $2 $3 $(cat "$4") $5" >>"$T/done"
    if [[ -s $T/fails ]]; then sed 1d "$T/fails" >"$T/fewer"; mv "$T/fewer" "$T/fails"; echo "HTTP 502" >&2; exit 1; fi ;;
  *) echo "unknown: $*" >&2; exit 64 ;;
esac
"#,
    );
    c.script("gh/sleep", "#!/bin/sh\necho \"$1\" >>\"$T/slept\"\n");
    c.set("PATH", format!("{}:{}", c.at("gh"), c.asks("sh -c 'echo \"$PATH\"'")));
    c.set("T", c.at(""));
    c.set("GITHUB_SHA", "abc123");
    c
}

/// A made-up checkout of Heel's with those sources, pushed to main. Its key is what the program is named after.
fn heel(c: &Check, source: &str) -> String {
    for script in ["binary.sh", "sources.sh"] {
        c.passes(["mkdir", "-p", &c.at("code/app/dashboard/src"), &c.at("code/app/agents")]);
        c.passes(["cp", &root().join("dashboard").join(script).to_string_lossy(), &c.at("code/app/dashboard")]);
    }
    for file in ["dashboard/Cargo.toml", "dashboard/Cargo.lock", "agents/a.rs"] {
        c.write(c.repo.join(file), "\n");
    }
    c.write(c.repo.join("dashboard/src/main.rs"), source);
    c.passes("git add -A");
    c.passes(["git", "commit", "-q", "-m", source]);
    c.passes("git push -q origin main");
    // As cargo says it, when tools/run.sh is that checkout's.
    c.set("CARGO_MANIFEST_DIR", c.at("code/app/tools"));
    c.passes(["mkdir", "-p", &c.at("code/app/tools")]);
    let key = c.asks("bash -c 'source dashboard/binary.sh; echo \"$program_key\"'");
    assert_eq!(key.len(), 12);
    key
}

#[test]
fn it_is_published_once_with_its_checksums() {
    let c = with_gh();
    let key = heel(&c, "one");
    c.exits(1, ["tools", "program", "publish", &c.at("fake")]);
    c.has("there is no program in ");
    c.write("out/heel-macos-arm64", "for a Mac");
    c.write("out/heel-linux-x86_64", "for Linux");
    let publish = ["tools", "program", "publish", &c.at("out")];
    c.passes(publish);
    let said = c.out();
    c.cd(c.at("out"));
    let sums = c.asks("shasum -a 256 heel-linux-x86_64 heel-macos-arm64");
    c.cd(&c.repo);
    assert_eq!(said, sums);
    assert_eq!(c.text("out/SHA256SUMS"), format!("{sums}\n"));
    let files = ["heel-linux-x86_64", "heel-macos-arm64", "SHA256SUMS"].map(|name| c.at(&format!("out/{name}"))).join(" ");
    let done = c.text("done");
    assert!(
        done.starts_with(&format!("release create panes-{key} --target abc123 --prerelease --title Panes {key} --notes ")),
        "{done}"
    );
    assert!(done.ends_with(&format!(" {files}\n")), "{done}");
    c.passes(publish);
    assert_eq!(c.out(), format!("panes-{key} is there already"));
    assert_eq!(c.text("done"), done);
}

#[test]
fn whoever_has_no_checkout_is_told_which_one_is_mains() {
    let c = with_gh();
    let key = heel(&c, "one");
    let upload = format!("release upload panes-newest {key} --clobber\n");
    c.passes("tools program newest");
    assert_eq!((c.out(), c.text("done")), (format!("main's program isn't out yet: {key}"), String::new()));
    c.write("there", format!("panes-{key}\n"));
    c.passes("tools program newest");
    let done = c.text("done");
    assert!(done.starts_with("release create panes-newest --target abc123 --prerelease --title Newest panes "), "{done}");
    assert!(done.ends_with(&upload), "{done}");
    // It takes the old file away first, so it may not end there.
    c.write("done", "");
    c.write("fails", "1\n2\n");
    c.passes("tools program newest");
    assert_eq!(c.text("done"), upload.repeat(3));
    assert_eq!(c.text("slept"), "5\n20\n");
    c.write("fails", "1\n2\n3\n4\n5\n");
    c.exits(1, "tools program newest");
    // This run is late, and that of the newer one may never come: GitHub keeps only one of those that wait.
    c.write("done", "");
    c.write("fails", "");
    let old = c.commit("HEAD");
    let newer = heel(&c, "two");
    c.passes(["git", "checkout", "-q", &old]);
    c.passes("tools program newest");
    assert_eq!((c.out(), c.text("done")), (format!("main's program isn't out yet: {newer}"), String::new()));
    c.write("there", format!("panes-{key}\npanes-newest\npanes-{newer}\n"));
    c.passes("tools program newest");
    assert_eq!(c.text("done"), format!("release upload panes-newest {newer} --clobber\n"));
}
