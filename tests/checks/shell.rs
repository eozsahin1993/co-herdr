//! What is still in shell: that bash can read all of it, as nothing else looks at a line before it runs. Most of it runs with what the
//! system has, which is 3.2 on a Mac. install.yml has this with the same one.

use crate::check::{root, Check};
use std::fs;
use std::path::Path;

/// The one that `#!/usr/bin/env bash` finds on a new Mac, whatever this one has. Elsewhere the first on the PATH.
const BASH: &str = if cfg!(target_os = "macos") { "/bin/bash" } else { "bash" };

/// The files of that repository that are in shell, by their ending or their first line. A link is another name for one of them.
fn files(c: &Check, folder: &Path) -> Vec<String> {
    let all = c.git(folder, "ls-files -co --exclude-standard");
    let is_shell = |name: &&str| {
        let file = folder.join(name);
        let is_one = || {
            let text = fs::read(&file).unwrap_or_default();
            let first = String::from_utf8_lossy(text.split(|one| *one == b'\n').next().unwrap_or_default()).into_owned();
            name.ends_with(".sh") || first.starts_with("#!") && first.ends_with("sh")
        };
        file.symlink_metadata().is_ok_and(|about| about.is_file()) && is_one()
    };
    all.lines().filter(is_shell).map(str::to_owned).collect()
}

/// What bash says of each that it can't read.
fn broken(c: &Check, folder: &Path) -> Vec<String> {
    let cant = |name: &String| c.run([BASH, "-n", &folder.join(name).to_string_lossy()]) != 0;
    files(c, folder).iter().filter(|name| cant(name)).map(|name| format!("{name}: {}", c.out())).collect()
}

#[test]
fn bash_can_read_every_script() {
    let c = Check::new();
    let all = files(&c, &root());
    for name in ["get.sh", "install.sh", "bin/heel", "skills/heel-watch/hook.sh", "tests/fakes/gh", "tools/run.sh"] {
        assert!(all.iter().any(|one| one == name), "{name} isn't among them: {all:?}");
    }
    let broken = broken(&c, &root());
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

#[test]
fn one_that_bash_cannot_read_is_found() {
    let c = Check::new();
    c.write(c.repo.join("good.sh"), "echo well\n");
    c.write(c.repo.join("bad.sh"), "if true; then echo\n");
    c.write(c.repo.join("bin/none"), "#!/usr/bin/env bash\necho \"open\n");
    c.write(c.repo.join("notes"), "if only\n");
    c.passes("ln -s bad.sh link.sh");
    let broken = broken(&c, &c.repo);
    assert_eq!(broken.len(), 2, "{broken:?}");
    assert!(broken[0].starts_with("bad.sh: ") && broken[1].starts_with("bin/none: "), "{broken:?}");
}
