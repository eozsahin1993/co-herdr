//! Which settings of a git repository can't have git run a program: a short list of those that clones have from git itself or from agents.
//! It has no others, as git gets new ones that name a program now and then, and a file can bring in the settings of another one.

/// By section, whatever is between the two. "*" is all of them. Hooks and the fsmonitor are programs, but each call turns those off,
/// and none of them opens an editor.
const KNOWN: [(&str, &str); 28] = [
    ("core", "repositoryformatversion filemode bare logallrefupdates ignorecase precomposeunicode symlinks worktree"),
    ("core", "autocrlf eol longpaths sparsecheckout sparsecheckoutcone untrackedcache fsync hookspath fsmonitor"),
    ("core", "sharedrepository quotepath editor"),
    ("index", "skiphash sparse"),
    ("extensions", "objectformat compatobjectformat refstorage worktreeconfig relativeworktrees partialclone"),
    ("remote", "url pushurl fetch push tagopt prune mirror promisor partialclonefilter followremotehead gh-resolved"),
    ("branch", "*"),
    ("submodule", "url active update recurse alternatelocation alternateerrorstrategy"),
    ("user", "name email signingkey"),
    ("author", "name email"),
    ("committer", "name email"),
    ("commit", "gpgsign"),
    ("tag", "gpgsign"),
    ("gpg", "format"),
    ("init", "defaultbranch"),
    ("advice", "*"),
    ("fetch", "prune parallel"),
    ("http", "postbuffer"),
    ("pull", "rebase ff"),
    ("push", "default autosetupremote"),
    ("gc", "auto"),
    ("maintenance", "auto"),
    ("rerere", "enabled"),
    // Each call says itself that nothing is fetched.
    ("protocol", "allow"),
    ("receive", "denycurrentbranch denynonfastforwards"),
    ("uploadpack", "allowfilter allowanysha1inwant"),
    ("lfs", "repositoryformatversion access locksverify"),
    // Heel's own: which queue a repository's topics wait in.
    ("coord", "queue"),
];

/// The first one in such a file that isn't one of those, or the line that it can't be told of. Only plain lines are read, as git writes them:
/// each is a comment, a section or one setting, and none goes on in the next one. So git can't see anything else in there.
pub fn odd_one(text: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(text);
    let mut section = None;
    text.split('\n').enumerate().find_map(|(n, line)| {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let is_plain = !line.ends_with('\\') && !line.contains(|c: char| c.is_control() && c != '\t');
        let line = line.trim_matches([' ', '\t']);
        let odd = || Some(format!("line {}", n + 1));
        if !is_plain {
            return odd();
        }
        if line.is_empty() || line.starts_with(['#', ';']) {
            return None;
        }
        if let Some(its) = line.strip_prefix('[') {
            section = its.strip_suffix(']').and_then(named);
            return if section.is_some() { None } else { odd() };
        }
        let name = line.split(['=', ' ', '\t']).next().unwrap_or_default();
        let is_setting =
            is_name(name) && matches!(line[name.len()..].trim_start_matches([' ', '\t']).chars().next(), None | Some('='));
        let Some((section, between)) = section.as_ref().filter(|_| is_setting) else { return odd() };
        let name = name.to_ascii_lowercase();
        let is_known =
            KNOWN.iter().any(|(one, names)| one == section && (*names == "*" || names.split(' ').any(|one| one == name)));
        // These can also be "!<a command>", or a folder elsewhere.
        let value = line.split_once('=').map_or("", |(_, value)| value.trim());
        let is_word = is_name(value) || !["update", "refstorage"].contains(&name.as_str());
        (!is_known || !is_word).then(|| format!("{section}.{between}{name}"))
    })
}

/// As in `remote "origin"`: the section, and what is between it and the name of a setting.
fn named(its: &str) -> Option<(String, String)> {
    let (section, between) = match its.split_once(" \"") {
        Some((section, between)) => {
            (section, format!("{}.", between.strip_suffix('"').filter(|its| !its.contains(['"', '\\']))?))
        }
        None => (its, String::new()),
    };
    is_name(section).then(|| (section.to_ascii_lowercase(), between))
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

#[cfg(test)]
mod tests {
    use super::odd_one;

    #[test]
    fn what_git_and_agents_write_into_a_clone_is_harmless() {
        for its in [
            "",
            "[core]\n\trepositoryformatversion = 1\n\tfilemode = true\n\tbare = false\n\tlogallrefupdates = true\n\tignorecase = true\n",
            "[core]\r\n\tworktree = ../../../lib\r\n\thooksPath = .husky/_\r\n",
            "[remote \"origin\"]\n\turl = git@example.com:app.git\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n\tpromisor = true\n",
            "[branch \"feat/x.y\"]\n\tremote = origin\n\tmerge = refs/heads/feat/x.y\n\tcoordReviewed = 1\n",
            "[extensions]\n\tworktreeConfig = true\n\tobjectformat = sha256\n# a word\n; another \" one\n\n",
            "[submodule \"lib\"]\n\turl = /a b/lib\n\tactive = true\n[user]\n\tname = A # B\n\temail=a@example.com\n",
            "[submodule \"lib\"]\n\tupdate = rebase\n[extensions]\n\trefStorage = reftable\n[protocol \"file\"]\n\tallow = always\n",
            "[core]\n\teditor = code --wait\n[http]\n\tpostBuffer = 524288000\n[fetch]\n\tparallel = 8\n",
            "[commit]\n gpgSign\n[lfs]\n\trepositoryformatversion = 0\n[lfs \"https://example.com/a.git/info/lfs\"]\n\taccess = basic\n",
        ] {
            assert_eq!(odd_one(its.as_bytes()), None, "{its}");
        }
    }

    #[test]
    fn any_other_one_is_named() {
        for (its, odd) in [
            ("[filter \"x\"]\n\tclean = ./x", "filter.x.clean"),
            ("[core]\n\tbare = false\n[Filter \"X\"]\n\tPROCESS = ./x", "filter.X.process"),
            ("[include]\n\tpath = more", "include.path"),
            ("[includeIf \"gitdir:/\"]\n\tpath = more", "includeif.gitdir:/.path"),
            ("[gpg]\n\tprogram = ./x", "gpg.program"),
            ("[gpg \"ssh\"]\n\tprogram = ./x", "gpg.ssh.program"),
            ("[core]\n\tsshCommand = ./x", "core.sshcommand"),
            ("[remote \"origin\"]\n\tuploadpack = ./x", "remote.origin.uploadpack"),
            ("[submodule \"lib\"]\n\tupdate = !./x", "submodule.lib.update"),
            ("[submodule \"lib\"]\n\tupdate = \"!./x\"", "submodule.lib.update"),
            ("[extensions]\n\trefStorage = files:///a", "extensions.refstorage"),
            ("[extensions]\n\tobjectStorage = files:///a", "extensions.objectstorage"),
            ("[lfs \"extension.x\"]\n\tclean = ./x", "lfs.extension.x.clean"),
            ("[hook \"x\"]\n\tcommand = ./x", "hook.x.command"),
            ("[url \"/a\"]\n\tinsteadOf = b:", "url./a.insteadof"),
            // What git reads in another way than it looks.
            ("[core] sshCommand = ./x", "line 1"),
            ("[filter.x]\n\tclean = ./x", "line 1"),
            ("[branch \"a\\\"]\n[filter \\\"x\"]\n\tclean = ./x", "line 1"),
            ("[branch \"a\" ]\n", "line 1"),
            ("[user]\n\tname = a \\\n[user]\n", "line 2"),
            ("[user]\n\tname = a\r[filter \"x\"]\r\tclean = ./x", "line 2"),
            ("[user]\n\tname a = b", "line 2"),
            ("name = a", "line 1"),
            ("\u{feff}[user]\n\tname = a", "line 1"),
            ("[user]\n\tname = a\0", "line 2"),
        ] {
            assert_eq!(odd_one(its.as_bytes()).as_deref(), Some(odd), "{its}");
        }
    }
}
