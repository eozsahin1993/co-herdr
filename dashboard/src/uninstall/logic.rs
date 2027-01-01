//! What is Heel's own, and what may be the user's. In doubt it's theirs, and stays.

/// The agents that go on working with what an uninstall takes away. A name alone can be left on a pane where nothing runs any more.
pub fn still_run(agents: &[Agent]) -> Vec<String> {
    let is_ours = |name: &&String| name.ends_with("-coord") || name.ends_with("-general");
    let mut names: Vec<String> =
        agents.iter().filter(|one| one.runs).filter_map(|one| one.name.as_ref()).filter(is_ours).cloned().collect();
    names.sort();
    names.dedup();
    names
}

pub struct Agent {
    pub name: Option<String>,
    pub runs: bool,
}

/// `Ok(true)` to go ahead without being asked.
pub fn call<'a>(words: &[&'a str]) -> Result<bool, &'a str> {
    match words {
        [] => Ok(false),
        ["--yes"] => Ok(true),
        [_, more, ..] => Err(more),
        [word] => Err(word),
    }
}

pub fn is_yes(answer: &str) -> bool {
    matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

/// The clone is only what get.sh made, so it can go.
#[derive(Debug, PartialEq)]
pub struct Yours;

/// Why the clone stays.
#[derive(Clone, Debug, PartialEq)]
pub enum Theirs {
    /// It isn't where get.sh puts one.
    MadeByThem,
    /// Git doesn't work there, for that reason.
    NoGit(String),
    /// Such as this one, if git could tell.
    Files(Option<String>),
    Worktree,
    /// GitHub doesn't say what it has.
    Unasked,
    Commits,
}

/// The first file that isn't surely ours. `status`: what isn't committed, also where git ignores it. `flags`: all that git knows, as
/// `git ls-files -v` says it: with another letter than H, it was told not to show the changes of that one.
pub fn file_of_theirs(status: &str, flags: &str) -> Option<String> {
    let not_ours = status.lines().filter(|line| !line.strip_prefix("!! ").is_some_and(is_made_by_heel));
    let hidden = flags.lines().filter(|line| !line.starts_with("H "));
    let found = not_ours.filter_map(|line| line.get(3..)).chain(hidden.filter_map(|line| line.get(2..))).next()?;
    Some(found.chars().take(80).collect())
}

/// Whether git itself makes a file or folder of that name in `.git`. What is in the folders is looked at by other ways. Any other is of
/// another tool, such as git-lfs, or of work that isn't done, such as a merge. `modules` has whole repositories, also of submodules that
/// were taken out again.
pub fn is_gits(name: &str) -> bool {
    const ITS: [&str; 20] = [
        "HEAD",
        "ORIG_HEAD",
        "FETCH_HEAD",
        "COMMIT_EDITMSG",
        "branches",
        "config",
        "description",
        "gc.log",
        "gc.pid",
        "hooks",
        "index",
        "info",
        "logs",
        "objects",
        "packed-refs",
        "refs",
        "reftable",
        "rr-cache",
        "shallow",
        "worktrees",
    ];
    ITS.contains(&name) || name.starts_with("sharedindex.") || name.starts_with("fsmonitor--daemon")
}

/// Whether all in git's list of what it ignores only here is a comment, as at first.
pub fn is_untouched(exclude: &str) -> bool {
    exclude.lines().all(|line| line.trim().is_empty() || line.starts_with('#'))
}

/// Whether nothing is set there that a new clone hasn't, such as another remote or an alias.
pub fn is_of_a_clone(settings: &str) -> bool {
    let its = ["core.", "extensions.", "remote.origin.", "branch.main."];
    settings.lines().all(|name| its.iter().any(|begin| name.starts_with(begin)))
}

/// What the scripts and the program make in the clone.
fn is_made_by_heel(file: &str) -> bool {
    let Some(name) = file.strip_prefix("dashboard/bin/") else {
        return file == "dashboard/bin.new/unused"; // of an install.sh that was stopped, or below of two at the same moment
    };
    let is_key = |key: &str| key.len() == 12 && key.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'));
    let is_program =
        |name: &str| ["heel-", "heel-panes-", "settings-"].iter().any(|kind| name.strip_prefix(kind).is_some_and(is_key));
    match name.split_once('/') {
        // The last one is of a build that was stopped.
        None => is_program(name) || matches!(name, "tried" | "failed" | "unused") || is_temporary(name, "new."),
        // The folders of a download, and of an update, that were stopped before they could take them away.
        Some((folder, file)) if is_temporary(folder, "new.") => {
            matches!(file, "SHA256SUMS" | "problem") || file.strip_prefix("heel-").is_some_and(is_machine)
        }
        Some((folder, file)) if is_temporary(folder, "next.") => {
            file == "version.tar" || file.starts_with("dashboard/") || file.starts_with("agents/")
        }
        Some((folder, file)) => folder == "bin.new" && file == "unused",
    }
}

/// By a name as mktemp makes it, or the program: that of its process, and a number.
pub fn is_temporary(name: &str, begins: &str) -> bool {
    let Some(rest) = name.strip_prefix(begins) else { return false };
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit());
    rest.len() == 6 && rest.bytes().all(|c| c.is_ascii_alphanumeric())
        || rest.split_once('-').is_some_and(|(process, n)| is_number(process) && is_number(n))
}

fn is_machine(name: &str) -> bool {
    matches!(name, "macos-arm64" | "macos-x86_64" | "linux-arm64" | "linux-x86_64")
}

/// Whether it's the only worktree, by git's list of them.
pub fn is_alone(worktrees: &str) -> bool {
    worktrees.lines().filter(|line| line.starts_with("worktree ")).count() == 1
}

/// Whether GitHub has all these names too: a branch by its name, and a tag exactly as it is. Both lists have a commit and a name in each
/// line. Any other name is the user's, such as a stash.
pub fn are_at_github(refs: &str, github: &str) -> bool {
    let there: Vec<(&str, &str)> = pairs(github, '\t').collect();
    let is_there = |(id, name): (&str, &str)| match name {
        _ if name.starts_with("refs/remotes/origin/") => true,
        _ if name.starts_with("refs/heads/") => there.iter().any(|(_, its)| *its == name),
        _ if name.starts_with("refs/tags/") => there.contains(&(id, name)),
        _ => false,
    };
    pairs(refs, ' ').all(is_there)
}

/// What GitHub's names lead to, one in each line.
pub fn at_github(github: &str) -> String {
    pairs(github, '\t').map(|(id, _)| format!("{id}\n")).collect()
}

/// What the names of this clone lead to.
pub fn ids(refs: &str) -> Vec<&str> {
    pairs(refs, ' ').map(|(id, _)| id).collect()
}

fn pairs(list: &str, between: char) -> impl Iterator<Item = (&str, &str)> {
    list.lines().map(move |line| line.split_once(between).unwrap_or((line, "")))
}

/// The ones of `types` that lead to commits, by git's list of what each is.
pub fn commits(types: &str) -> Vec<&str> {
    pairs(types, ' ').filter(|(kind, _)| matches!(*kind, "commit" | "tag")).map(|(_, id)| id).collect()
}

/// The same of all that is in a repository. None if git can't read one of them: nobody knows then what that is.
pub fn all_commits(types: &str) -> Option<Vec<&str>> {
    (!types.lines().any(|line| line.ends_with(" missing"))).then(|| commits(types))
}

/// The names of the themes that an install links for a session that still has a fixed color.
pub fn is_fixed_color(name: &str) -> bool {
    let color = name.strip_prefix("heel-").and_then(|name| name.strip_suffix(".json"));
    let color = color.map(|color| color.strip_suffix("-light").unwrap_or(color));
    matches!(color, Some("blue" | "teal" | "purple" | "amber"))
}
