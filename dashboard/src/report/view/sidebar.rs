//! The words for herdr's own sidebar.

use super::{dot, mark};
use crate::report::logic::facts::{Need, Side, Turn};
use crate::ui::draw::{fit, span};

/// The columns of a row in the agents list that no name has: its edges, the dot, herdr's " · ", and the bar that a
/// long list scrolls by.
const AROUND: i64 = 8;
/// What the project has at least, so that it's still known beside a long name.
const LEAST: i64 = 4;

pub fn side(what: &Side) -> String {
    match what {
        Side::Far(status, far) => {
            let dots: Vec<&str> = far.stages.iter().map(|&stage| dot(stage)).collect();
            format!("{} {}{}", mark(*status), dots.join("─"), if far.turn == Some(Turn::You) { " YOUR REVIEW" } else { "" })
        }
        // Short enough for a narrow sidebar.
        Side::Need(Need::Worker) => "worker waits on you".to_owned(),
        Side::Need(Need::Question) => "asks you a question".to_owned(),
        Side::Need(Need::Answer) => "waits on you".to_owned(),
        Side::Need(Need::Review(pull)) => numbered(*pull, "for your review"),
        Side::Ready(pull) => numbered(*pull, "ready"),
        Side::Stuck(pull) => numbered(*pull, "stuck"),
        // By the minute: so its line changes once a minute at most.
        Side::Working(age) => {
            if *age < 60.0 {
                "working".to_owned()
            } else {
                format!("working · {}", span(*age))
            }
        }
        Side::Project { project, name, width } => beside(name, project, *width),
    }
}

fn numbered(pull: Option<i64>, words: &str) -> String {
    pull.map_or_else(|| words.to_owned(), |pull| format!("#{pull} {words}"))
}

/// The project's name, in what a lead's own leaves of the sidebar. herdr cuts all names of a row alike, so it
/// would shorten the lead's for it.
fn beside(name: &str, project: &str, width: i64) -> String {
    let room = (width - AROUND - fit(name, i64::MAX).1).max(LEAST);
    if fit(project, room).0 == project {
        return project.to_owned();
    }
    format!("{}…", fit(project, room - 1).0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_project_has_what_the_leads_name_leaves() {
        assert_eq!(beside("fix-login-timeout", "website", 32), "website");
        assert_eq!(beside("fix-login-timeout", "website", 31), "websi…");
        assert_eq!(beside("fix-login-timeout", "website", 28), "web…");
        assert_eq!(beside("fix-a-much-longer-name", "website", 32), "web…");
        assert_eq!(beside("fix-a-much-longer-name", "shop", 32), "shop");
        assert_eq!(beside("fix-login-timeout", "日本語日本語", 31), "日本…");
    }
}
