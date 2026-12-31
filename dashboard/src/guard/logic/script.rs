//! What a script in Python, JavaScript, Ruby or Perl writes, by the paths in it.

use super::bytes::{after, begins_name, has, is_in_name, is_quote, name, split};
use super::paths::full;
use super::shell::Reader;
use super::Text;
use std::collections::HashMap;

/// What writes or removes the file it's given, and what a path has that does.
const WRITERS: [&[u8]; 13] = [
    b"open",
    b"openSync",
    b"writeFile",
    b"writeFileSync",
    b"appendFile",
    b"appendFileSync",
    b"createWriteStream",
    b"Path",
    b"remove",
    b"unlink",
    b"unlinkSync",
    b"rmtree",
    b"rmSync",
];
const METHODS: [&[u8]; 3] = [b"write_text", b"write_bytes", b"unlink"];

impl Reader<'_> {
    /// Refuses it if it writes a file where a coordinator may not. If it names none, a free one anywhere in it is taken for the
    /// one. Its arguments are in quotes.
    pub fn script(&mut self, script: &[u8], args: &[u8]) {
        if !writes(script) {
            return;
        }
        let known = known(script);
        let mut has_file = false;
        for call in calls(script) {
            let path = match call.file {
                File::Path(path) => path,
                File::Name(name) => match known.get(name) {
                    Some(path) => path,
                    None => continue,
                },
            };
            let is_other = match call.name {
                b"open" => !call.rest_is_mode(),
                b"Path" => !call.is_written(),
                _ => false,
            };
            if !is_other && !path.iter().any(|c| b"${".contains(c)) {
                self.change(&self.in_home(path), b"a script that writes");
                has_file = true;
            }
        }
        if has_file || has(script, &["tempfile", "mkdtemp", "TMPDIR", "tmpdir"]) {
            return;
        }
        let all = [args, b"\n", script].concat();
        let is_free = |path: &[u8]| {
            let is_path = path.starts_with(b"~") || path.starts_with(b"/");
            is_path && full(&self.in_home(path), &self.folder).is_some_and(|path| self.places.has(&path))
        };
        if !texts(&all).any(is_free) {
            self.refuse("a script that writes files");
        }
    }

    fn in_home(&self, path: &[u8]) -> Text {
        path.strip_prefix(b"~").map_or_else(|| path.to_vec(), |rest| [&self.places.home[..], rest].concat())
    }
}

/// What is in quotes at the beginning, on one line, and what comes after it.
fn in_quotes(text: &[u8]) -> Option<(&[u8], &[u8])> {
    let inside = text.strip_prefix(b"'").or(text.strip_prefix(b"\""))?;
    let (inside, rest) = split(inside, |c| !is_quote(c) && c != b'\n');
    (!inside.is_empty() && rest.first().is_some_and(|&c| is_quote(c))).then(|| (inside, &rest[1..]))
}

/// The same with a letter before it, as in f'...'.
fn with_letter(text: &[u8]) -> Option<(&[u8], &[u8])> {
    let is_letter = text.first().is_some_and(|c| b"rbuf".contains(c)) && text.get(1).is_some_and(|&c| is_quote(c));
    in_quotes(if is_letter { &text[1..] } else { text })
}

/// All that is in quotes.
fn texts(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = text;
    std::iter::from_fn(move || loop {
        rest = after(rest, |c| !is_quote(c));
        if rest.is_empty() {
            return None;
        }
        if let Some((inside, after)) = in_quotes(rest) {
            rest = after;
            return Some(inside);
        }
        rest = &rest[1..];
    })
}

fn no_blanks(text: &[u8]) -> &[u8] {
    after(text, |c| c == b' ')
}

/// The names that a path is given, as in `p = 'a.md'` and `p = Path('a.md')`.
fn known(script: &[u8]) -> HashMap<&[u8], &[u8]> {
    let mut known = HashMap::new();
    let mut rest = script;
    while !rest.is_empty() {
        let Some((name, after_name)) = name(rest) else {
            rest = &rest[1..];
            continue;
        };
        let value = no_blanks(after_name).strip_prefix(b"=").and_then(|value| {
            let value = after(no_blanks(value), |c| c.is_ascii_alphabetic() || c == b'_' || c == b'.');
            value.strip_prefix(b"(").map_or_else(|| in_quotes(value), with_letter)
        });
        rest = after_name;
        if let Some((value, after_value)) = value {
            known.insert(name, value);
            rest = after_value;
        }
    }
    known
}

/// One of those that write a file.
struct Call<'a> {
    name: &'a [u8],
    file: File<'a>,
    rest: &'a [u8],
}

enum File<'a> {
    Path(&'a [u8]),
    /// The name of a variable.
    Name(&'a [u8]),
}

impl Call<'_> {
    /// Of `open(file`: whether a mode comes next that writes.
    fn rest_is_mode(&self) -> bool {
        no_blanks(self.rest).strip_prefix(b",").and_then(after_mode).is_some()
    }

    /// Of `Path(file`: whether it's written right there.
    fn is_written(&self) -> bool {
        let Some(rest) = self.rest.strip_prefix(b").") else { return false };
        let is_opened = rest.strip_prefix(b"open(").is_some_and(|mode| mode.get(1) == Some(&b'w'));
        is_opened || [&b"write_"[..], b"unlink", b"touch"].iter().any(|how| rest.starts_with(how))
    }
}

/// Past `'w` or `mode='w`, where it writes.
fn after_mode(text: &[u8]) -> Option<&[u8]> {
    let text = no_blanks(text);
    let mode = text.strip_prefix(b"mode").and_then(|rest| no_blanks(rest).strip_prefix(b"=")).map_or(text, no_blanks);
    let mode = mode.strip_prefix(b"'").or(mode.strip_prefix(b"\""))?;
    let mode = after(mode, |c| b"rbt".contains(&c));
    mode.first().is_some_and(|c| b"wax+".contains(c)).then(|| &mode[1..])
}

fn calls(script: &[u8]) -> Vec<Call<'_>> {
    let mut calls = Vec::new();
    let (mut at, mut end) = (0, 0);
    while at < script.len() {
        let here = &script[at..];
        if at >= end && begins_name(here) {
            end = at + split(here, is_in_name).0.len();
        }
        let method = |rest: &'_ [u8]| -> Option<usize> {
            let rest = rest.strip_prefix(b".")?;
            METHODS
                .iter()
                .find(|method| rest.strip_prefix(**method).is_some_and(|rest| rest.starts_with(b"(")))
                .map(|method| method.len() + 2)
        };
        let call = if let Some(length) = method(&script[end.max(at)..]).filter(|_| begins_name(here)) {
            Some(Call { name: b"", file: File::Name(&script[at..end]), rest: &script[end + length..] })
        } else {
            WRITERS.iter().find_map(|name| {
                let given = no_blanks(here.strip_prefix(*name)?.strip_prefix(b"(")?);
                let path = with_letter(given).map(|(path, rest)| (File::Path(path), rest));
                let (file, rest) = path.or_else(|| self::name(given).map(|(name, rest)| (File::Name(name), rest)))?;
                Some(Call { name, file, rest })
            })
        };
        at = call.as_ref().map_or(at + 1, |call| script.len() - call.rest.len());
        calls.extend(call);
    }
    calls
}

/// Whether there is anything in it that writes, moves or removes a file.
fn writes(script: &[u8]) -> bool {
    let after_a_comma = |text: &[u8], opens: &[&str], is_it: &dyn Fn(&[u8]) -> bool| {
        let from = opens.iter().filter_map(|open| memchr::memmem::find(text, open.as_bytes()).map(|at| at + open.len())).min();
        from.is_some_and(|from| text[from..].split(|&c| c == b',').skip(1).any(is_it))
    };
    // open(a, 'w')
    let is_mode = |text: &[u8]| {
        after_mode(text).is_some_and(|rest| after(rest, |c| b"bt+".contains(&c)).first().is_some_and(|&c| is_quote(c)))
    };
    // Perl's open(my $f, '>', a)
    let is_arrow = |text: &[u8]| {
        let text = no_blanks(text);
        let arrow = text.strip_prefix(b"'").or(text.strip_prefix(b"\"")).unwrap_or_default();
        arrow.strip_prefix(b"+").unwrap_or(arrow).starts_with(b">")
    };
    let names = [
        ".write_text(",
        ".write_bytes(",
        "os.remove(",
        "os.unlink(",
        "os.rename(",
        "os.replace(",
        "shutil.copy",
        "shutil.move",
        "shutil.rmtree",
        "writeFile",
        "appendFile",
        "createWriteStream",
        "unlinkSync(",
        "renameSync(",
        "rmSync(",
        "copyFileSync(",
        "cpSync(",
        "File.write",
        "File.delete",
        "File.rename",
        "FileUtils.",
    ];
    has(script, &names)
        || script.split(|&c| c == b'\n').any(|line| after_a_comma(line, &["open("], &is_mode))
        || script.split(|&c| c == b'\n' || c == b';').any(|part| after_a_comma(part, &["open(", "open "], &is_arrow))
}
