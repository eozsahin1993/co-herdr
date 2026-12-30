//! What only an agent's own file in agents/ knows, for one that already runs. The settings ask it for more: see settings/data/agents.rs.

use super::{run_on, Failed, Why};
use std::path::Path;

/// Whether that screen of an agent of that kind shows that a job of its own still runs: it can be idle meanwhile. In doubt it does,
/// as a job that is missed can get its worktree removed.
pub fn shows_job(kind: Option<&str>, screen: &str) -> bool {
    says_a_job(&crate::clone().join("skills/heel-watch/background-job.sh"), kind, screen)
}

/// Only the status 1 of the look itself is a no.
fn says_a_job(script: &Path, kind: Option<&str>, screen: &str) -> bool {
    let look = r#"source "$1" || exit 2; shows_background_job "$2""#;
    let words = ["-c", look, "bash", &script.to_string_lossy(), kind.unwrap_or("-")];
    !matches!(run_on(screen, "bash", &words), Err(Failed { why: Why::Ended(Some(1), _), .. }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The real script, and the look that Claude's own file has.
    #[test]
    fn only_a_look_that_finds_none_says_that_no_job_runs() {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../skills/heel-watch/background-job.sh");
        let screen = |footer: &str| format!("{}\n{}\n❯\n{0}\n{footer}\n", "─".repeat(80), "2 shells\n".repeat(20_000));
        for kind in [Some("claude"), Some("no-such-kind"), None] {
            assert!(says_a_job(&script, kind, &screen("auto mode on · 1 shell · ↓ to manage")), "{kind:?}");
            assert!(!says_a_job(&script, kind, &screen("auto mode on")), "{kind:?}");
        }
        assert!(says_a_job(Path::new("/no/such/script"), Some("claude"), &screen("auto mode on")));
        // Each kind has its own look, and an agent that herdr knows no kind of has "-".
        let script = std::env::temp_dir().join(format!("heel-look-{}", std::process::id()));
        std::fs::write(&script, "shows_background_job() { [ \"$1\" = codex ] || [ \"$1\" = - ]; }").unwrap();
        let said = [Some("codex"), None, Some("claude")].map(|kind| says_a_job(&script, kind, ""));
        std::fs::remove_file(script).unwrap();
        assert_eq!(said, [true, true, false]);
    }
}
