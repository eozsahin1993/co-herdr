//! What only an agent's own file in agents/ knows, for one that already runs. The settings ask it for more: see settings/data/agents.rs.

use super::{run, Failed, Why};

/// Whether that screen of an agent of that kind shows that a job of its own still runs: it can be idle meanwhile. In doubt it does,
/// as a job that is missed can get its worktree removed.
pub fn shows_job(kind: Option<&str>, screen: &str) -> bool {
    let script = crate::clone().join("skills/heel-watch/background-job.sh");
    let words = [
        "-c",
        r#"source "$1" && shows_background_job "$2" <<<"$3""#,
        "bash",
        &script.to_string_lossy(),
        kind.unwrap_or("-"),
        screen,
    ];
    !matches!(run("bash", &words), Err(Failed { why: Why::Ended(Some(1), _), .. }))
}
