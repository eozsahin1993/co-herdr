//! How the status line is written into a session's settings.

/// That path as a word for the shell that Claude Code runs it in, which expands the ~. By XDG_CONFIG_HOME the folder can be
/// elsewhere, or have a space in it.
pub fn word(path: &str, home: &str) -> String {
    let is_plain = |rest: &&str| rest.starts_with('/') && rest.bytes().all(|c| c.is_ascii_alphanumeric() || b"_./-".contains(&c));
    match path.strip_prefix(home).filter(is_plain) {
        Some(rest) => format!("~{rest}"),
        None => format!("'{}'", path.replace('\'', r"'\''")),
    }
}
