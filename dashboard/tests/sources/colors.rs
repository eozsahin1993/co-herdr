//! Every color comes from herdr's theme, through dashboard/src/ui/theme.rs, so that one change in herdr's config changes them all. A
//! color written anywhere else wouldn't follow it. Only herdr's own config needs one that is fixed.

use crate::code::without_tests;
use crate::{files_in, root, text_of};
use std::fs;

/// The lines with a color of their own, without comments and without the tests of a Rust file.
fn colors_in(text: &str) -> Vec<String> {
    let text = without_tests(text);
    let lines = text.lines().filter(|line| !line.trim_start().starts_with('#') && !line.trim_start().starts_with("//"));
    lines.filter(|line| has_a_color(line)).map(str::to_owned).collect()
}

/// Whether there is #1a2b3c, (1, 2, 3), a terminal's code for one, or a character that brings its own.
fn has_a_color(line: &str) -> bool {
    let behind = |sign: &'static str| line.match_indices(sign).map(move |(at, _)| &line[at + sign.len()..]);
    let escapes = ["\\033[", "\\e[", "\\x1b[", "\\x1B[", "\\u{1b}["];
    behind("#").any(is_hex)
        || behind("(").any(is_three_numbers)
        || escapes.into_iter().any(|escape| behind(escape).any(colors))
        || ["setaf", "setab", "🟢", "🟡", "🔴", "🔵"].iter().any(|one| line.contains(one))
}

fn is_hex(text: &str) -> bool {
    let digits = text.chars().take_while(char::is_ascii_hexdigit).count();
    digits == 6 && !text[6..].starts_with(|next: char| next.is_ascii_alphanumeric())
}

fn is_three_numbers(text: &str) -> bool {
    let Some((inside, _)) = text.split_once(')') else { return false };
    let numbers: Vec<&str> = inside.split(',').collect();
    let is_number = |number: &&str| !number.is_empty() && number.bytes().all(|one| one.is_ascii_digit());
    numbers.len() == 3
        && is_number(&numbers[0])
        && numbers[1..].iter().all(|one| is_number(&one.strip_prefix(' ').unwrap_or(one)))
}

/// Whether one of the numbers up to the `m` is for a color: 31, 1;92, 38;5;9 or 48;2;1;2;3.
fn colors(text: &str) -> bool {
    let codes = text.split(|one: char| !one.is_ascii_digit() && one != ';').next().unwrap();
    let ends = text[codes.len()..].starts_with('m');
    let mut codes: Vec<u32> = codes.split(';').map(|code| code.parse().unwrap_or(0)).collect();
    codes.truncate(codes.len() - usize::from(!ends)); // the last one can go on behind what was put in
    let is_one = |code: &u32| matches!(code, 30..=37 | 40..=47 | 90..=97 | 100..=107);
    codes.iter().any(is_one) || codes.windows(3).any(|three| matches!(three, [38 | 48, 2 | 5, _]))
}

#[test]
fn only_the_theme_has_colors() {
    let named = |folder: &str, files: Vec<(String, String)>| {
        files.into_iter().map(|(name, text)| (format!("{folder}/{name}"), text)).collect::<Vec<_>>()
    };
    let mut files: Vec<_> =
        ["dashboard/src", "agents", "bin", "skills"].into_iter().flat_map(|folder| named(folder, files_in(folder))).collect();
    for one in fs::read_dir(root().join("dashboard")).unwrap().map(|one| one.unwrap().path()) {
        if one.extension().is_some_and(|end| end == "sh") {
            files.push((format!("dashboard/{}", one.file_name().unwrap().to_str().unwrap()), text_of(&one)));
        }
    }
    files.push(("install.sh".to_owned(), text_of(&root().join("install.sh"))));
    files.retain(|(name, _)| !name.ends_with(".md") && name != "dashboard/src/ui/theme.rs");
    let begin = |begin: &str| files.iter().filter(|(name, _)| name.starts_with(begin)).count();
    assert!(begin("dashboard/src/") > 100 && begin("agents/") > 2 && begin("bin/") > 2 && begin("skills/") > 2, "too few files");
    let found: Vec<String> =
        files.iter().flat_map(|(name, text)| colors_in(text).into_iter().map(move |line| format!("{name}: {line}"))).collect();
    // But for one line of herdr's own config, which takes no color of its theme there.
    let stuck = r###"dashboard/src/herdr_config/logic/sidebar.rs: pub const STUCK: &str = r##"  [{ token = "$stuck", fg = "#e64553" }],"##;"###;
    assert_eq!(found, [stuck]);
}

#[test]
fn what_is_no_text_is_read_too() {
    let folder = std::env::temp_dir().join(format!("heel-sources-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("any"), b"\xff\xfe\x00\ntput setaf 1\n\xc3").unwrap();
    let files = files_in(folder.to_str().unwrap());
    fs::remove_dir_all(&folder).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(colors_in(&files[0].1), ["tput setaf 1"]);
}

#[test]
fn a_color_of_its_own_is_found() {
    for line in [
        "let red = (243, 139, 168);",
        "let red = (243,139,168);",
        r##"fg = "#f38ba8""##,
        r"printf '\033[31mno'",
        r"printf '\033[31;1mno'",
        r"printf '\e[1;38;5;9mno'",
        r"printf '\e[48;2;1;2;3m'",
        r#"echo -e "\x1b[1;92mno""#,
        r#"print!("\u{1b}[104mno")"#,
        "tput setaf 1",
        "tput setab 1",
        "echo 🔴",
    ] {
        assert_eq!(colors_in(line), [line]);
    }
    let none = [
        "# like #f38ba8",
        "  // (1, 2, 3)",
        r"printf '\033[1mbold\033[0m'",
        r"printf '\033[2;%sm'",
        r"printf '\033[38;2;%sm'",
        "see #123456789",
        "see #12345",
        "at (1, 2), (1, 2, 3, 4) and (1, 2, x)",
        "#[cfg(test)]",
        "mod tests {",
        "let red = (243, 139, 168);",
        "}",
    ];
    assert_eq!(colors_in(&none.join("\n")), [""; 0]);
    // What stands behind the tests, or behind another line that is only for them, is part of the program.
    for before in ["#[cfg(test)]\npub use pane::dots;", "#[cfg(test)]\nmod tests {\n}"] {
        assert_eq!(colors_in(&format!("{before}\nlet red = (243, 139, 168);")), ["let red = (243, 139, 168);"]);
    }
}
