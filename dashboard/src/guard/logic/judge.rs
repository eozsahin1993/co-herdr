//! Says of one command what it changes.

use super::bytes::{after, assignment, ends_in, has, is_blank, is_letter_option, is_option, last_part, unescaped};
use super::paths::full;
use super::shell::{ReadBy, Reader, DEEPEST};
use super::{says_yourself, Commit, Text, UNKNOWN};

/// They run the command that comes after them.
const WRAPPERS: [&[u8]; 11] =
    [b"sudo", b"command", b"builtin", b"exec", b"env", b"nohup", b"nice", b"timeout", b"gtimeout", b"stdbuf", b"caffeinate"];
/// No path is longer, on a Mac or on Linux. Without this, `cd $(pwd)$(pwd)` a few times over is more than any computer has.
const LONGEST: usize = 4096;
const SHELLS: [&[u8]; 5] = [b"bash", b"sh", b"zsh", b"dash", b"ksh"];

/// The words of a command, of which the first is its name. One that isn't there is "".
#[derive(Clone, Copy)]
pub struct Words<'a>(pub &'a [Text]);

impl<'a> Words<'a> {
    fn at(self, at: usize) -> &'a [u8] {
        self.0.get(at).map_or(b"", |word| word)
    }

    fn args(self) -> &'a [Text] {
        self.0.get(1..).unwrap_or_default()
    }

    fn has(self, is_it: impl Fn(&[u8]) -> bool) -> bool {
        self.args().iter().any(|arg| is_it(arg))
    }

    fn has_one_of(self, all: &[&str]) -> bool {
        self.has(|arg| is_one_of(arg, all))
    }

    /// The arguments from there on that are no options.
    fn plain(self, from: usize) -> Vec<&'a [u8]> {
        let (mut is_rest, mut plain) = (false, Vec::new());
        for word in self.0.get(from..).unwrap_or_default() {
            if word == b"--" && !is_rest {
                is_rest = true;
            } else if is_rest || !is_option(word) {
                plain.push(&word[..]);
            }
        }
        plain
    }
}

fn is_one_of(word: &[u8], all: &[&str]) -> bool {
    all.iter().any(|one| one.as_bytes() == word)
}

/// What printf prints, as far as %s and %b go. It begins again while there are arguments left, but only the beginning of a message counts.
fn formatted(format: &[u8], args: &[Text]) -> Text {
    let (mut text, mut args) = (Text::new(), args.iter());
    loop {
        let (left, mut rest) = (args.len(), format);
        while let Some(at) = rest.iter().position(|&c| c == b'%') {
            text.extend(&rest[..at]);
            match rest.get(at + 1) {
                Some(b's' | b'b') => text.extend(args.next().into_iter().flatten()),
                Some(b'%') | None => text.push(b'%'),
                Some(&other) => text.extend([b'%', other]),
            }
            rest = rest.get(at + 2..).unwrap_or_default();
        }
        text.extend(rest);
        if args.len() == 0 || args.len() == left || text.len() > LONGEST {
            return text;
        }
    }
}

/// The value of `<name>=<value>` for an option such as --file.
fn value_of<'a>(word: &'a [u8], option: &str) -> Option<&'a [u8]> {
    word.strip_prefix(option.as_bytes())?.strip_prefix(b"=")
}

/// How many words come before the command that this one runs, or 0 if it runs none.
fn before_the_real_one(name: &[u8], words: Words) -> usize {
    let past = |is_skipped: &dyn Fn(&[u8]) -> bool, with_value: &[u8]| {
        let mut at = 1;
        while at < words.0.len() && is_skipped(words.at(at)) {
            at += if is_letter_option(words.at(at), with_value) { 2 } else { 1 };
        }
        at
    };
    match name {
        name if WRAPPERS.contains(&name) => {
            let at = past(&|word| word.starts_with(b"-") || assignment(word).is_some(), b"nugkS");
            at + usize::from(name.ends_with(b"timeout"))
        }
        b"xargs" => past(&|word| word.starts_with(b"-"), b"IJnPLsdEaR"),
        b"uv" | b"poetry" if words.at(1) == b"run" => 2,
        _ => 0,
    }
}

/// What env makes of `env -S 'rm a' b`: that text is taken apart, and its words stand in its place. None without such a text.
fn split_by_env(words: Words) -> Option<Vec<Text>> {
    let mut at = 1;
    let (text, rest) = loop {
        let word = words.at(at);
        if let Some(text) = value_of(word, "--split-string") {
            break (text, at + 1);
        }
        if word == b"--split-string" {
            break (words.at(at + 1), at + 2);
        }
        match word.strip_prefix(b"-").map(|flags| after(flags, |c| b"0iv".contains(&c))) {
            Some([b'S']) => break (words.at(at + 1), at + 2),
            Some([b'S', text @ ..]) => break (text, at + 1),
            Some(_) => at += if is_letter_option(word, b"uCP") { 2 } else { 1 },
            None => return None,
        }
    };
    let rest = words.0.get(rest..).unwrap_or_default();
    Some([&words.0[..at], &words_of(text), rest].concat())
}

/// The words of a text, with quotes and \\ as in a shell, but nothing else of one: a > is a word too.
fn words_of(text: &[u8]) -> Vec<Text> {
    let (mut all, mut word, mut quote) = (vec![], None::<Text>, None);
    let mut text = text.iter().copied();
    while let Some(c) = text.next() {
        match (quote, c) {
            (None, c) if is_blank(c) => all.extend(word.take()),
            (None, b'\'' | b'"') => {
                quote = Some(c);
                word.get_or_insert_with(Vec::new);
            }
            (Some(end), c) if c == end => quote = None,
            (None | Some(b'"'), b'\\') => word.get_or_insert_with(Vec::new).extend(text.next()),
            _ => word.get_or_insert_with(Vec::new).push(c),
        }
    }
    all.extend(word);
    all
}

impl Reader<'_> {
    /// With the here-document and the <<< that it reads.
    pub fn judge(&mut self, mut words: Vec<Text>, document: Option<usize>, input: &[u8]) {
        let mut from = 0;
        let name = loop {
            let name = last_part(&words[from]).to_vec();
            if name == b"xargs" {
                words.push(vec![UNKNOWN]);
            }
            if name == b"env" {
                while let Some(split) = split_by_env(Words(&words[from..])) {
                    words.splice(from.., split);
                }
            }
            match before_the_real_one(&name, Words(&words[from..])) {
                0 => break name,
                before if from + before >= words.len() => return,
                before => from += before,
            }
        };
        let words = Words(&words[from..]);
        let (name, is_shell) = (&name[..], SHELLS.contains(&&name[..]));
        // Lifting the guard is the user's: not by giving it a message, nor by typing one in a pane.
        let is_guard = |word: &[u8]| last_part(word) == b"guard.sh";
        let is_ours = name == b"heel" || name.starts_with(b"heel-") || name.starts_with(b"settings-"); // that is a link to it
        let is_program = is_ours && words.at(1) == b"guard";
        if is_guard(name) || is_program || (is_shell || is_one_of(name, &[".", "source"])) && words.has(is_guard) {
            return self.refuse("the guard is not yours to run");
        }
        match name {
            // Only a text that begins with it: a brief may talk about it. pane run joins its arguments, so it can be in two.
            b"herdr" => {
                let some: Vec<_> = words.args().iter().filter(|word| !word.iter().all(|&c| is_blank(c))).collect();
                let next = |at: usize| some.get(at + 1).map_or(&b""[..], |word| word);
                if some.iter().enumerate().any(|(at, word)| says_yourself(&[word, &b" "[..], next(at)].concat())) {
                    self.refuse("only the user types /heel yourself");
                }
            }
            b"echo" | b"printf" => {
                let mut at = 1;
                while words.at(at) == b"--" || ends_in(words.at(at), |c| b"neE".contains(&c), b"neE") {
                    at += 1;
                }
                let args = words.0.get(at..).unwrap_or_default();
                let said =
                    if name == b"printf" { formatted(words.at(at), args.get(1..).unwrap_or_default()) } else { args.join(&b' ') };
                self.prints(&unescaped(&said));
            }
            b"cat" if words.has(|arg| !is_one_of(arg, &["-", "/dev/null"])) => self.prints_a_file(),
            b"cat" if document.is_none() => self.prints(input),
            b"cat" => self.prints_later(document),
            b"find" => self.find(words),
            b"cd" | b"pushd" => {
                let to = words.plain(1);
                self.folder = match to.first() {
                    Some(to) => full(to, &self.folder).filter(|to| to.len() <= LONGEST).unwrap_or_else(|| vec![UNKNOWN]),
                    None => self.places.home.clone(),
                };
            }
            b"export" | b"local" | b"declare" | b"typeset" | b"readonly" => {
                for (name, value) in words.args().iter().filter_map(|arg| assignment(arg)) {
                    self.set(name, value.to_vec());
                }
            }
            b"read" => words.plain(1).into_iter().for_each(|name| self.set(name, vec![UNKNOWN])),
            b"mktemp" => {
                let is_named = words.has(|arg| arg.starts_with(b"/"));
                self.output = if is_named { words.at(words.0.len() - 1).to_vec() } else { b"/tmp/mktemp".to_vec() };
            }
            b"pwd" => self.output = self.folder.clone(),
            b"eval" => self.queue(words.args().join(&b' ')),
            _ if is_shell => self.shell(words, document, input),
            b"rm" | b"unlink" | b"shred" | b"truncate" | b"touch" | b"tee" | b"sponge" => {
                words.plain(1).into_iter().for_each(|file| self.change(file, name));
            }
            b"cp" | b"ln" | b"install" | b"rsync" | b"mv" => self.copy(name, words),
            b"dd" => words.args().iter().filter_map(|arg| value_of(arg, "of")).for_each(|file| self.change(file, b"dd")),
            b"patch" if !words.has_one_of(&["--dry-run", "-C"]) => self.change_surely(b".", b"patch"),
            b"sed" | b"gsed" => self.sed(words),
            b"awk" | b"gawk" if words.at(1) == b"-i" && words.at(2) == b"inplace" => {
                words.plain(4).into_iter().for_each(|file| self.change_surely(file, b"awk -i inplace"));
            }
            b"git" => self.git(words),
            b"gh" => self.gh(words),
            b"node" | b"ruby" | b"perl" | b"php" | b"bun" => self.run_script(name, words, document, input),
            name if name.strip_prefix(b"python").is_some_and(|version| version.iter().all(|c| b"0123456789.".contains(c))) => {
                self.run_script(name, words, document, input);
            }
            _ => {}
        }
    }

    fn find(&mut self, words: Words) {
        let into = if words.at(1).starts_with(b"-") { b"." } else { words.at(1) };
        let runs = |word: &Text| is_one_of(word, &["-exec", "-execdir", "-ok", "-okdir"]);
        let mut rest = words.args();
        while let Some(at) = rest.iter().position(runs) {
            rest = &rest[at + 1..];
            let (command, after) = rest.split_at(rest.iter().take_while(|word| *word != b";" && *word != b"+").count());
            rest = after;
            let command: Vec<Text> =
                command.iter().map(|word| if word == b"{}" { self.fill_in(into) } else { word.clone() }).collect();
            if !command.is_empty() && self.depth < DEEPEST {
                let was = self.folder.clone(); // a cd is only for that
                self.depth += 1;
                self.judge(command, None, b"");
                self.depth -= 1;
                self.folder = was;
            }
        }
        if words.has_one_of(&["-delete"]) {
            self.change(into, b"find -delete");
        }
    }

    fn copy(&mut self, name: &[u8], words: Words) {
        let (mut into, mut all) = (&b""[..], words.0.to_vec());
        for at in 1..all.len().saturating_sub(1) {
            if all[at] == b"-t" {
                into = words.at(at + 1);
                all[at + 1] = b"-".to_vec();
            }
        }
        let long = all.iter().skip(1).filter_map(|arg| value_of(arg, "--target-directory")).next_back();
        let into = long.unwrap_or(into).to_vec();
        let mut files = Words(&all).plain(1);
        if !into.is_empty() {
            self.change(&into, name);
        } else if files.len() > 1 {
            let last = files.pop().unwrap_or_default();
            // rsync's can be on another computer.
            if !(name == b"rsync" && after(last, |c| c != b'/' && c != b':').starts_with(b":")) {
                self.change(last, name);
            }
        } else {
            files.clear();
        }
        if name == b"mv" {
            files.into_iter().filter(|file| *file != b"-").for_each(|file| self.change(file, name));
        }
    }

    fn sed(&mut self, words: Words) {
        let (mut in_place, mut has_script, mut files) = (false, false, Vec::new());
        let is_flag = |c| b"nErsuz".contains(&c);
        let mut at = 1;
        while at < words.0.len() {
            let word = words.at(at);
            let flags = word.strip_prefix(b"-").map(|flags| after(flags, is_flag)).unwrap_or_default();
            if flags.starts_with(b"i") || word.starts_with(b"--in-place") {
                in_place = true;
                // BSD's -i ''
                let is_ending = |word: &[u8]| {
                    let letters = word.strip_prefix(b".").filter(|letters| !letters.is_empty());
                    word.is_empty() || letters.is_some_and(|all| all.iter().all(|&c| c.is_ascii_alphabetic() || c == b'~'))
                };
                at += usize::from(word.ends_with(b"i") && is_ending(words.at(at + 1)));
            } else if ends_in(word, is_flag, b"ef") || is_one_of(word, &["--expression", "--file"]) {
                has_script = true;
                at += 1;
            } else if [&b"-e"[..], b"-f", b"--expression=", b"--file="].iter().any(|option| word.starts_with(option)) {
                has_script = true;
            } else if !is_option(word) {
                files.push(word);
            }
            at += 1;
        }
        if in_place {
            files.into_iter().skip(usize::from(!has_script)).for_each(|file| self.change_surely(file, b"sed -i"));
        }
    }

    fn git(&mut self, words: Words) {
        let was = self.folder.clone();
        let mut at = 1;
        while words.at(at).starts_with(b"-") {
            if words.at(at) == b"-C" {
                at += 1;
                self.folder = full(words.at(at), &self.folder).unwrap_or_else(|| vec![UNKNOWN]);
            } else if is_one_of(words.at(at), &["-c", "--git-dir", "--work-tree", "--namespace"]) {
                at += 1;
            }
            at += 1;
        }
        let does_nothing = ["--abort", "--quit", "--skip", "--dry-run", "--check", "--stat", "--numstat", "--summary"];
        match words.at(at) {
            what @ (b"commit" | b"am" | b"cherry-pick" | b"revert" | b"apply" | b"rm" | b"mv") => {
                if !words.has_one_of(&does_nothing) && !self.places.has(&self.folder) {
                    self.refuse([b"git ", what].concat());
                }
            }
            b"push" if !words.has_one_of(&["-d", "-n", "--delete", "--dry-run"]) => {
                // Taking a branch away and publishing a version's tag change no file.
                let plain = words.plain(at + 1);
                let (what, mut fine) = (plain.get(1..).unwrap_or_default(), 0);
                let mut at = 0;
                while at < what.len() {
                    if what[at] == b"tag" && at + 1 < what.len() {
                        fine += 2; // git push origin tag <name>
                        at += 1;
                    } else if is_no_branch(what[at]) {
                        fine += 1;
                    }
                    at += 1;
                }
                if fine < what.len() || fine == 0 && !words.has_one_of(&["--tags"]) {
                    self.refuse("git push");
                }
            }
            b"rev-parse" if words.has_one_of(&["--show-toplevel"]) => self.output = self.folder.clone(),
            _ => {}
        }
        self.folder = was;
    }

    /// A merge on GitHub: whether each of these commits may be is looked up if nothing else is refused.
    fn gh(&mut self, words: Words) {
        // gh pr -R o/r merge is the same as gh pr merge -R o/r.
        let mut all = words.0.iter();
        let mut words: Vec<Text> = all.next().into_iter().cloned().collect(); // its name stays, whatever it looks like
        while let Some(word) = all.next() {
            if is_one_of(word, &["-R", "--repo"]) {
                all.next();
            } else if value_of(word, "--repo").is_none() && !word.starts_with(b"-R") {
                words.push(word.clone());
            }
        }
        let words = Words(&words);
        let last = words.0.len() - 1;
        let (mut merges, mut commit) = (false, Commit::None);
        let named = |word: &[u8]| {
            let is_whole = word.len() == 40 && word.iter().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c));
            if is_whole {
                Commit::Named(String::from_utf8_lossy(word).into_owned())
            } else {
                Commit::None
            }
        };
        for at in 1..last {
            match (words.at(at), words.at(at + 1)) {
                (b"pr", b"merge") => merges = true,
                (b"stack", b"merge") => (merges, commit) = (true, Commit::Any), // it names none
                (b"--match-head-commit", word) => commit = named(word),
                _ => {}
            }
        }
        let is_put = |word: &[u8]| {
            let word = word.strip_prefix(b"-X").or(word.strip_prefix(b"--method")).unwrap_or(word);
            word.strip_prefix(b"=").unwrap_or(word) == b"PUT"
        };
        let is_api = words.at(1) == b"api";
        let is_rest = is_api && words.has(is_put);
        let is_graphql = is_api && words.has_one_of(&["graphql"]);
        for word in words.args() {
            if let Some(word) = value_of(word, "--match-head-commit") {
                commit = named(word);
            }
            let parts: Vec<&[u8]> = word.rsplit(|&c| c == b'/').take(4).collect();
            merges |= is_rest && matches!(parts[..], [b"merge", _, b"pulls", _]);
            merges |= is_graphql
                && !is_variable(word)
                && has(word, &["mutation"])
                && has(word, &["mergePullRequest", "enablePullRequestAutoMerge", "enqueuePullRequest"]);
        }
        if merges && !words.has_one_of(&["--help", "-h", "--disable-auto"]) {
            self.merges(commit); // and the rest is read all the same
        }
    }

    fn shell(&mut self, words: Words, document: Option<usize>, input: &[u8]) {
        for (at, word) in words.0.iter().enumerate().skip(1) {
            if ends_in(word, |c| c.is_ascii_lowercase(), b"c") {
                return self.queue(words.at(at + 1).to_vec());
            }
            if word == b"-s" {
                break;
            }
            if !word.starts_with(b"-") && !word.starts_with(b"+") {
                return; // a script in a file
            }
        }
        self.reads(document, ReadBy::Shell);
        self.queue(input.to_vec());
    }

    pub fn reads(&mut self, document: Option<usize>, by: ReadBy) {
        if let Some(document) = document.and_then(|at| self.documents.get_mut(at)) {
            document.read_by = by;
        }
    }

    /// Python and the like.
    fn run_script(&mut self, name: &[u8], words: Words, document: Option<usize>, input: &[u8]) {
        let quoted = |from: usize| -> Text {
            words.0.get(from..).unwrap_or_default().iter().flat_map(|arg| [b" '", &arg[..], b"'"].concat()).collect()
        };
        let is_code = |word: &[u8]| ends_in(word, |c| c.is_ascii_alphanumeric(), b"eE");
        let mut at = 1;
        while at < words.0.len() {
            let word = words.at(at);
            let flags = word.strip_prefix(b"-").map(|flags| after(flags, |c| b"pnlaws".contains(&c) || c.is_ascii_digit()));
            if name == b"perl" && flags.is_some_and(|rest| rest.starts_with(b"i")) {
                return self.perl_in_place(&words.0[at..], is_code);
            }
            if is_code(word) || is_one_of(word, &["-c", "-r", "-p", "-pe", "--eval", "--print"]) {
                return self.script(words.at(at + 1), &quoted(at + 2));
            }
            if word == b"-" {
                break;
            }
            if !word.starts_with(b"-") {
                return; // a script in a file
            }
            at += 1;
        }
        let args = quoted(at + 1);
        if !input.is_empty() {
            self.script(input, &args);
        }
        self.reads(document, ReadBy::Script(args));
    }

    fn perl_in_place(&mut self, args: &[Text], is_code: impl Fn(&[u8]) -> bool) {
        let mut has_script = false;
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if is_code(arg) {
                args.next();
                has_script = true;
            } else if !arg.starts_with(b"-") {
                if has_script {
                    self.change_surely(arg, b"perl -i");
                }
                has_script = true;
            }
        }
    }
}

/// Whether that is a variable for graphql, as `body=...` after -f: what it does is only in `query=...`, so a text there merges nothing.
fn is_variable(word: &[u8]) -> bool {
    let long = value_of(word, "--raw-field").or(value_of(word, "--field"));
    let field = long.or(word.strip_prefix(b"-f")).or(word.strip_prefix(b"-F")).unwrap_or(word);
    assignment(field).is_some_and(|(name, _)| name != b"query")
}

/// Of what is pushed: `:<branch>`, which takes one away, or a tag, by its place or by its name, such as app-v1.0.0-rc.8.
fn is_no_branch(what: &[u8]) -> bool {
    let (before, number) = what.split_at(after_word(what));
    let before = before.strip_suffix(b"v").filter(|before| before.is_empty() || before.ends_with(b"-")).unwrap_or(before);
    let is_version =
        after(number, |c| c.is_ascii_digit()).strip_prefix(b".").is_some_and(|c| c.first().is_some_and(u8::is_ascii_digit));
    what.len() > 1 && what[0] == b':'
        || what.starts_with(b"refs/tags/")
        || is_version && number[0].is_ascii_digit() && (before.is_empty() || before.len() > 1 && before.ends_with(b"-"))
}

/// How many letters and - there are at the beginning.
fn after_word(text: &[u8]) -> usize {
    text.len() - after(text, |c| c.is_ascii_alphabetic() || c == b'-').len()
}
