//! The report: this repo's topics, from herdr, git and gh. data/ finds out what is known of them, logic/ what follows from it,
//! and view/ draws that.

mod data;
pub mod logic;
mod view;

use crate::herdr::Shown;
use crate::system::every;
use crate::text::clean;
use crate::time::now;
use crate::ui::draw::Line;
use crate::ui::live::Beat;
use crate::ui::theme::{self, Palette};
use crate::Screen;
use data::sidebar::Sidebar;
use data::topics::{listed_next, Looks};
use logic::facts::Trouble;
use logic::topics::Known;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub struct Report {
    pub project: String,
    /// The repo's git folder, if there is one.
    pub common: Option<String>,
    known: Mutex<Known>,
    /// Only the thread that asks herdr uses it.
    looks: Mutex<Looks>,
    /// Whether GitHub was asked since the last look at herdr.
    asked: AtomicBool,
    shown: Arc<Shown>,
}

impl Report {
    pub fn new(project: &str, common: Option<String>, shown: Arc<Shown>) -> Self {
        let project = clean(project);
        Report {
            known: Mutex::new(Known { repo: common.is_some(), ..Known::default() }),
            looks: Mutex::new(Looks::new(&project)),
            asked: AtomicBool::new(false),
            project,
            common,
            shown,
        }
    }

    pub fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Screen for Report {
    const RESTS: bool = false;
    const CLICKS: bool = true;

    fn once(&self) {
        if self.common.is_some() {
            self.ask_project(); // first: what git is asked of a branch depends on it
        }
        self.ask_herdr();
    }

    fn start(self: Arc<Self>) {
        self.looks.lock().unwrap_or_else(PoisonError::into_inner).keep = true;
        let report = Arc::clone(&self);
        every(&self.shown, 5, 5, move || {
            report.ask_herdr();
            // What was pushed is new to GitHub too: not only in two minutes.
            if !report.known().ahead.is_empty() {
                report.ask_project();
            }
        });
        if self.common.is_some() {
            let report = Arc::clone(&self);
            every(&self.shown, 120, 120, move || report.ask_project());
            Sidebar::start(self, view::side);
        }
    }

    fn chat(&self) -> Vec<String> {
        let listed = listed_next(&self.project);
        view::chat(&self.known().overview(&self.project), &listed, now())
    }

    fn frame(&self, cols: i64, rows: i64, p: &Palette, beat: Option<Beat>) -> Vec<Line> {
        let known = self.known();
        let mut overview = known.overview(&self.project);
        overview.troubles.extend(theme::unknown().map(|name| Trouble::NewTheme(clean(&name))));
        view::frame(&overview, (cols, rows), now(), p, beat)
    }
}

#[cfg(test)]
#[path = "tests/report.rs"]
mod in_a_world;

#[cfg(test)]
mod tests {
    use super::data::project::{Project, Pull, Work};
    use super::logic::facts::Stage::{Finished, Later, Now, Unknown, Unrun};
    use super::logic::facts::{Doing, Far, Turn};
    use super::logic::topics::{Topic, Wait};
    use super::view::{dots, need_you};
    use super::*;
    use crate::ui::draw::{changes, hit, length, paint, paint_plain, s, Rgb};
    use crate::ui::mouse::Target;
    use crate::ui::theme::OWN;
    use serde_json::{json, Value};
    use std::collections::{HashMap, HashSet};

    /// The color and the word in a topic's row.
    fn look(topic: &Topic, far: &Far) -> (Rgb, String) {
        let at = topic.at(far);
        (view::color(&at, &OWN), view::word(&at).to_owned())
    }

    fn word(turn: Turn) -> String {
        view::word(&logic::facts::At::Turn(turn)).to_owned()
    }

    #[test]
    fn a_working_topics_stage_blinks_and_light_runs_along_it() {
        let stages = [Finished, Now, Later, Later, Later];
        let at = |step| dots(&stages, true, 8, &OWN, Some(Beat { step, runs: true }));
        assert_eq!(paint_plain(&at(0), 80), "●━━━━━━━◉━━━━━━━○───────○───────○");
        assert_eq!(paint_plain(&at(4), 80), "●━━━━━━━○━━━━━━━○───────○───────○");
        assert_ne!(paint(&at(5), 80), paint(&at(10), 80));
        // Without a beat, or with nothing at work, it always looks the same.
        let still = |beat| paint(&dots(&stages, false, 8, &OWN, beat), 80);
        assert_eq!(still(Some(Beat { step: 5, runs: true })), still(None));
    }

    #[test]
    fn a_stage_that_cannot_be_read_stands_out_and_is_no_wider() {
        let line = dots(&[Finished, Finished, Unknown, Later, Later], false, 2, &OWN, None);
        assert_eq!(paint_plain(&line, 80), "●━●─?─○─○");
        assert!(line.contains(&s("?", OWN.ink).bold().on(OWN.text)));
    }

    /// A topic with its lead's pane, or without a lead.
    fn open(name: &str, pane: Option<&str>, doing: &str) -> Topic {
        Topic {
            key: String::new(),
            review_key: String::new(),
            test_key: String::new(),
            place: None,
            name: name.to_owned(),
            status: pane.map(|_| "working".to_owned()),
            since: now(),
            reviewing: None,
            testing: None,
            workers: 1,
            helped: false,
            branch: name.to_owned(),
            head: String::new(),
            reviewed: String::new(),
            work: Work::Fresh,
            pushed: String::new(),
            checked: String::new(),
            yours: false,
            held: false,
            waits: None,
            queued: false,
            doing: Doing::Title(doing.to_owned()),
            stuck: false,
            asker: None,
            pane: pane.map(str::to_owned),
            worker_panes: vec![],
        }
    }

    fn pull(number: i64, branch: &str) -> Value {
        json!({"number": number, "headRefName": branch, "title": "a title", "url": format!("https://github.com/x/y/pull/{number}")})
    }

    fn report(topics: Vec<Topic>) -> Report {
        let report = Report::new("app", Some(String::new()), Arc::new(Shown::new()));
        let mut project = Project::default();
        project.pulls = Pull::list(&json!([pull(7, "a")]));
        project.merged = Pull::list(&json!([pull(5, "gone"), pull(4, "z")]));
        *report.known() = Known { repo: true, project, topics, herdr_ok: Some(true), ..Known::default() };
        report
    }

    /// The text of each row in a pane of that size, with where clicks go: at its start, past its end,
    /// and on each character of its number.
    fn clicks(report: &Report, cols: i64, rows: i64) -> Vec<(String, String)> {
        let name = |target: Option<&Target>| match target {
            Some(Target::Agent(pane)) => pane.clone(),
            Some(Target::Page(url)) => url.rsplit('/').next().unwrap_or_default().to_owned(),
            None => "-".to_owned(),
        };
        let one = |line: &Line| {
            let text = paint_plain(line, cols);
            let mut goes = vec![name(hit(line, 0)), name(hit(line, cols - 1))];
            if let Some(at) = text.find('#') {
                let (start, digits) = (length(&text[..at]), text[at + 1..].bytes().take_while(u8::is_ascii_digit).count());
                goes.extend((0..=digits as i64).map(|i| name(hit(line, start + i))));
                goes.push(name(hit(line, start - 1)));
            }
            (text, goes.join(" "))
        };
        report.frame(cols, rows, &OWN, None).iter().map(one).collect()
    }

    fn on(rows: &[(String, String)], text: &str) -> String {
        rows.iter().find(|(row, _)| row.contains(text)).map_or("not there", |(_, goes)| goes).to_owned()
    }

    #[test]
    fn a_click_on_a_row_goes_to_its_lead_and_on_a_number_to_its_pull_request() {
        let report = report(vec![open("a", Some("p1"), "its title"), open("b", Some("p2"), ""), open("gone", None, "")]);
        // A wide pane, one without the row of stage names, a narrow one.
        for cols in [113, 80, 57] {
            let rows = clicks(&report, cols, 30);
            assert_eq!(on(&rows, "▌ ▸ a"), "p1 p1 7 7 p1", "{cols}");
            assert_eq!(on(&rows, "its title"), "p1 p1", "{cols}");
            assert_eq!(on(&rows, "▌ ▸ b"), "p2 p2", "{cols}");
            assert_eq!(on(&rows, "▌ · gone"), "5 5 5 5 5", "merged, and its lead is gone");
            assert_eq!(on(&rows, "✓ #4"), "4 4 4 4 4", "{cols}");
            let nothing =
                |(row, _): &&(String, String)| row.is_empty() || ["app", "merged", "     "].iter().any(|t| row.starts_with(t));
            assert!(rows.iter().filter(nothing).count() >= 4);
            assert!(rows.iter().filter(nothing).all(|(_, goes)| goes == "- -"), "{rows:?}");
        }
        // The number is cut off: all that is left of the row is the lead's.
        assert_eq!(on(&clicks(&report, 30, 30), "▌ ▸ a"), "p1 p1");
    }

    #[test]
    fn a_topics_mark_is_on_its_first_line_only() {
        let mut asks = open("a", Some("p1"), "asks: Which one?");
        asks.status = Some("blocked".to_owned());
        let report = report(vec![asks, open("b", Some("p2"), "its title")]);
        // Wide and narrow, without animations, and with them, bright and not.
        for cols in [113, 80, 57, 30] {
            for beat in [None, Some(Beat { step: 0, runs: true }), Some(Beat { step: 4, runs: true })] {
                let lines = report.frame(cols, 30, &OWN, beat);
                let row = |text: &str| lines.iter().position(|line| paint_plain(line, cols).contains(text)).unwrap();
                for (name, doing, color) in [(" a ", "asks: Which one?", OWN.red), (" b ", "its title", OWN.dim)] {
                    let at = row(name);
                    assert!(paint_plain(&lines[at], cols).starts_with("▌ "), "{cols} {beat:?}");
                    assert_eq!(paint_plain(&lines[at + 1], cols), format!("    {doing}"), "{cols} {beat:?}");
                    let goes = Target::Agent(if name == " a " { "p1" } else { "p2" }.to_owned());
                    assert!(lines[at + 1] == [s(format!("    {doing}"), color).to(Some(goes))], "{cols} {beat:?}");
                }
            }
        }
    }

    #[test]
    fn only_what_works_moves_and_has_no_link_for_herdr() {
        for (status, reviewing, moves) in [
            ("working", false, true),
            ("blocked", false, false),
            ("idle", false, false),
            ("done", true, true),
            ("blocked", true, false),
        ] {
            let mut topic = open("a", Some("p1"), "its title");
            (topic.status, topic.reviewing) = (Some(status.to_owned()), reviewing.then(now));
            let report = report(vec![topic]);
            let at = |step| report.frame(113, 30, &OWN, Some(Beat { step, runs: true }));
            // The count of those that need the user, in the title, stands still too.
            assert_eq!((1..12).any(|step| at(step) != at(0)), moves, "{status}");
            let linked = |lines: &[Line], number| {
                changes(lines, None, 113, 30).contains(&format!("\x1b]8;;https://github.com/x/y/pull/{number}\x1b"))
            };
            assert_eq!(linked(&at(0), 7), !moves, "{status}");
            assert!(linked(&at(0), 4), "the merged ones stand still");
            assert!(linked(&report.frame(113, 30, &OWN, None), 7), "{status}, without animations");
        }
    }

    #[test]
    fn agents_at_it_are_yellow_and_only_a_failed_check_is_red() {
        for (status, reviewing, ci, color, says) in [
            ("done", true, "SUCCESS", OWN.yellow, "reviewing"),
            ("working", false, "FAILURE", OWN.yellow, "fixing CI"),
            ("done", false, "", OWN.yellow, "CI running"),
            ("done", false, "FAILURE", OWN.red, "CI failed"),
            ("done", false, "CANCELLED", OWN.dim, "CI not run"),
            ("idle", false, "CANCELLED", OWN.dim, "CI not run"),
            ("working", false, "CANCELLED", OWN.yellow, "working"),
            ("done", false, "SUCCESS", OWN.dim, "to check"),
            ("idle", false, "SUCCESS", OWN.dim, "to check"),
        ] {
            let mut topic = open("a", Some("p1"), "");
            (topic.status, topic.reviewing) = (Some(status.to_owned()), reviewing.then(now));
            let mut pull = pull(7, "a");
            pull["statusCheckRollup"] = json!([{"conclusion": ci}]);
            let report = report(vec![topic]);
            let mut facts = report.known();
            facts.project.pulls = Pull::list(&json!([pull]));
            if ci == "CANCELLED" {
                facts.project.pulls[0].checks = Unrun; // as Pull::settle() finds it
            }
            let topic = &facts.topics[0];
            assert!(look(topic, &facts.far(topic)) == (color, says.to_owned()), "{says}");
            assert!(need_you(&facts.overview("app")).is_none());
        }
    }

    /// Its lead is done and CI is green: then the row always says who goes on.
    #[test]
    fn a_finished_topic_says_whose_turn_it_is() {
        use Turn::{Check, Held, Merge, You};
        for (checked, yours, held, review, turn) in [
            ("", true, false, "", Check),
            ("", false, false, "", Check),
            ("old", true, false, "", Check), // there's a new commit since
            ("old", false, false, "", Check),
            ("new", true, false, "", You),
            ("new", true, false, "APPROVED", You), // it's theirs to merge
            ("new", true, false, "CHANGES_REQUESTED", Check),
            ("new", false, false, "CHANGES_REQUESTED", Check),
            ("new", false, false, "", Merge),
            ("new", true, true, "", Held),
        ] {
            for status in ["done", "idle"] {
                let mut topic = open("a", Some("p1"), "");
                (topic.status, topic.head, topic.checked) = (Some(status.to_owned()), "new".to_owned(), checked.to_owned());
                (topic.yours, topic.held) = (yours, held);
                let mut pull = pull(7, "a");
                pull["statusCheckRollup"] = json!([{"conclusion": "SUCCESS"}]);
                (pull["headRefOid"], pull["reviewDecision"]) = (json!("new"), json!(review));
                let report = report(vec![topic]);
                let mut facts = report.known();
                facts.project.pulls = Pull::list(&json!([pull]));
                let topic = &facts.topics[0];
                assert_eq!(facts.far(topic).turn, Some(turn), "{checked} {yours} {held} {review}");
                assert_eq!(look(topic, &facts.far(topic)).1, word(turn));
                // What still runs in the background hides nothing that is checked.
                facts.topics[0].testing = Some(now());
                let says = if checked == "new" { word(turn) } else { "running tests".to_owned() };
                assert_eq!(look(&facts.topics[0], &facts.far(&facts.topics[0])).1, says, "{checked} {yours} {held}");
                facts.topics[0].testing = None;
                // But a worker that is at it can still change something.
                facts.topics[0].helped = true;
                assert_eq!(look(&facts.topics[0], &facts.far(&facts.topics[0])), (OWN.yellow, "working".to_owned()));
                facts.topics[0].helped = false;
                // Pushed since GitHub was read: what it said of CI is about another commit.
                facts.ahead = HashSet::from(["a".to_owned()]);
                assert_eq!(look(&facts.topics[0], &facts.far(&facts.topics[0])).1, "CI running");
            }
        }
    }

    /// It stands still for a reason: then the row gives that, instead of idle, done or a turn that isn't due yet.
    /// But what is a fact, or the user's, comes first.
    #[test]
    fn a_topic_that_waits_for_another_says_so_while_nothing_else_goes_on() {
        let wait = Wait { branch: "a".to_owned(), other: "feat/b".to_owned(), at: String::new() };
        for (status, ci, checked, yours, held, word, below) in [
            (Some("idle"), None, false, false, false, "waiting", "for feat-b"),
            (Some("done"), None, false, false, false, "waiting", "for feat-b"),
            (None, None, false, false, false, "waiting", "for feat-b"), // its lead is gone
            (Some("working"), None, false, false, false, "working", "its title"),
            (Some("blocked"), None, false, false, false, "needs you", "its title"),
            (Some("done"), Some("SUCCESS"), false, false, false, "waiting", "for feat-b"),
            (Some("done"), Some("SUCCESS"), true, false, false, "waiting", "for feat-b"),
            (Some("done"), Some("SUCCESS"), true, true, false, "your review", "its title"),
            (Some("done"), Some("SUCCESS"), true, false, true, "on hold", "its title"),
            (Some("done"), Some("FAILURE"), false, false, false, "CI failed", "its title"),
            (Some("done"), Some(""), false, false, false, "CI running", "its title"),
        ] {
            let mut topic = open("a", Some("p1"), "its title");
            (topic.status, topic.head) = (status.map(str::to_owned), "new".to_owned());
            (topic.yours, topic.held, topic.waits) = (yours, held, Some(wait.clone()));
            topic.checked = if checked { "new".to_owned() } else { String::new() };
            let report = report(vec![topic]);
            let mut facts = report.known();
            let mut pull = pull(7, "a");
            (pull["statusCheckRollup"], pull["headRefOid"]) = (json!([{"conclusion": ci}]), json!("new"));
            facts.project.pulls = if ci.is_some() { Pull::list(&json!([pull])) } else { vec![] };
            let says = |facts: &Known| {
                let far = facts.far(&facts.topics[0]);
                (look(&facts.topics[0], &far), view::why(&facts.why(&facts.topics[0], &far)))
            };
            let ((color, said), why) = says(&facts);
            assert_eq!((said.as_str(), why.as_str()), (word, below), "{status:?} {ci:?}");
            assert!(word != "waiting" || color == OWN.dim);
            // It ends with the merge, whoever knows of it.
            for state in ["merged", "over"] {
                facts.waits = HashMap::from([(wait.clone(), ("feat/b".to_owned(), state.to_owned()))]);
                let ((_, said), why) = says(&facts);
                assert_ne!(said, "waiting", "{status:?} {ci:?} {state}");
                let stands = ci.is_none() && !matches!(status, Some("working" | "blocked"));
                let goes_on = if stands && state == "merged" { "feat-b is merged, so it can go on" } else { "its title" };
                assert_eq!(why, goes_on, "{status:?} {ci:?} {state}");
            }
        }
    }

    #[test]
    fn in_a_long_list_each_row_goes_to_what_it_shows() {
        let topics = |doing| (10..50).map(|i| open(&format!("t{i}"), Some(&format!("p{i}")), doing)).collect();
        for (doing, rows) in [("", 12), ("", 60), ("doing", 12), ("doing", 100)] {
            let drawn = clicks(&report(topics(doing)), 100, rows);
            let mut leads = 0;
            for (row, goes) in &drawn {
                if let Some(name) = row.strip_prefix("▌ ▸ t") {
                    assert_eq!(goes, &format!("p{0} p{0}", &name[..2]));
                    leads += 1;
                } else if row.contains(" more:") {
                    assert_eq!(goes, "- -");
                }
            }
            assert_eq!(leads, if rows == 12 { 8 } else { 40 }, "{drawn:?}");
        }
    }

    #[test]
    fn without_a_page_a_number_is_only_part_of_its_row() {
        let report = report(vec![open("a", Some("p1"), "")]);
        report.known().project.pulls = Pull::list(&json!([{"number": 7, "headRefName": "a", "url": "file:///x/pull/7"}]));
        assert_eq!(on(&clicks(&report, 100, 30), "▌ ▸ a"), "p1 p1 p1 p1 p1");
    }
}
