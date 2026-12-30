//! The table to change the settings in, without the files: what it shows, and what a key does.

use crate::pane::Screen;
use crate::press::{Press, Then};
use crate::settings::logic::commands::Told;
use crate::settings::logic::in_force::Project;
use crate::settings::logic::rows::{Choice, Content, Row};
use crate::settings::logic::table::{Facts, Job, Note, State, NOTHING, SEEN};
use crate::settings::view::{pane, print};
use crate::settings::Table;
use crate::ui::draw::{fit, paint_plain, pressed, s};
use crate::ui::theme::OWN;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// As settings.sh prints it, but shorter.
const TABLE: &str = "\
file\t/settings.md
project\twebsite
setting\tReview\tReview\t\tthorough\tskim\tskim\t\tCounts from the next review.\tnone, skim, thorough
place\t- Merge:\t- PRs:
choice\tnone\tnone\tHow agents check. none: they don't.
choice\tskim\tskim\tHow agents check. skim: a quick look.
choice\tthorough\tthorough\tHow agents check. thorough: a full one.
choice\t\t\tHow agents check.
setting\tMerge\tMerge\t\tme\t\tyou\talone\tCounts from the next pull request.\tyou or the coordinator
choice\tyou\tyou\tWho merges. you: on GitHub.
choice\tme\tthe coordinator\tWho merges. the coordinator: it does.
choice\t\t\tWho merges.
setting\tPRs\tPRs\t\t\t\tsingle\t\tCounts for new topics.\tsingle, stacked
choice\tsingle\tsingle\tOne.
choice\tstacked\tstacked\tMany.
choice\t\t\tSome.
setting\tLead tool\tLead\ttool\t\t\tClaude Code\t\t\t
choice\tClaude Code\tClaude Code\tThe only one that works so far.
setting\tLead model\tLead\tmodel\t\tfable\tdefault\trestart\tCounts for new leads.\ta model
type\ta model\tType a model.
choice\tdefault\tdefault\tThe model of leads.
choice\tfable\tfable\tThe model of leads.
choice\tsonnet\tsonnet\tThe model of leads.
choice\t\t\tThe model of leads.
setting\tLead effort\tLead\teffort\t\t\tdefault\t\tCounts for new leads.\tan effort
choice\tdefault\tdefault\tHow long leads think.
choice\thigh\thigh\tHow long leads think.
choice\t\t\tHow long leads think.
setting\tAnimations\tAnimations\t\t\t\ton\t\tCounts within seconds.\ton, off
choice\ton\ton\tWhether they move.
choice\toff\toff\tWhether they move.
choice\t\t\tWhether they move.
rule\tall\tWrite pull requests in English
rule\tproject\tRun npm ci first
end";

/// As it's read, from such lines.
fn content(text: &str) -> Content {
    let mut content = Content::default();
    let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
    let own = |parts: &[&str]| parts.iter().map(|part| (*part).to_owned()).collect::<Vec<_>>();
    for line in text.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        match (parts[0], &own(&parts[1..])[..], content.rows.last_mut()) {
            ("file", [path], _) => content.files.push(path.clone()),
            ("project", [name], _) => content.project = Some(name.clone()),
            ("setting", [key, label, part, own, shared, default, flags, when, values], _) => content.rows.push(Row {
                key: key.clone(),
                label: label.clone(),
                part: part.clone(),
                own: some(own),
                shared: some(shared),
                default: default.clone(),
                flags: flags.split_whitespace().map(str::to_owned).collect(),
                when: when.clone(),
                values: values.clone(),
                ..Row::default()
            }),
            ("place", [own, shared], Some(row)) => row.below = (own.clone(), shared.clone()),
            ("type", [what, help], Some(row)) => row.typed = Some((what.clone(), help.clone())),
            ("choice", [value, _, help], Some(row)) if value.is_empty() => row.help = help.clone(),
            ("choice", [value, shown, help], Some(row)) => {
                row.choices.push(Choice { value: value.clone(), shown: shown.clone(), help: help.clone() });
            }
            ("rule", [whose, rule], _) => content.rules.push((whose == "all", rule.clone())),
            ("end", ..) => {}
            _ => panic!("{line}"),
        }
    }
    content
}

/// What settings.sh would be called with to save it.
fn args(job: &Job) -> Vec<String> {
    let mut args = if job.change.all { vec!["--shared"] } else { vec![] };
    if let Some(value) = &job.pick {
        args.extend(["pick", &job.change.parts[0].key, value]);
        args.extend(job.change.parts.iter().map(|part| part.below.as_str()));
    } else {
        args.push("back");
        args.extend(job.parts().into_iter().flat_map(|(key, now, before, below)| [key, now, before, below]));
    }
    args.into_iter().map(str::to_owned).collect()
}

fn state(text: &str) -> State {
    let content = content(text);
    State { facts: Facts { all: content.project.is_none(), content, ..Facts::default() }, ..State::default() }
}

fn shown(state: &State, cols: i64, rows: i64) -> Vec<String> {
    pane::frame(&state.facts, (cols, rows), &OWN).iter().map(|line| paint_plain(line, 500).trim_end().to_owned()).collect()
}

fn keys(state: &mut State, keys: &[Press]) {
    for &key in keys {
        state.press(key, Instant::now());
    }
}

/// Its value for this project and for all of them, as it would be written.
fn of<'a>(state: &'a State, key: &str) -> (Option<&'a str>, Option<&'a str>) {
    let row = state.facts.content.row(key).unwrap();
    (row.own.as_deref(), row.shared.as_deref())
}

/// What it says was saved.
fn noted(state: &State) -> String {
    if let Some(Note::Saved(done)) = &state.facts.note {
        pane::said(done)
    } else {
        panic!("{:?}", state.facts.note)
    }
}

/// The jobs are done, and nobody else changed anything.
fn done(state: &mut State) {
    while let Some(job) = state.jobs.pop_front() {
        state.busy = true;
        let content = state.facts.content.clone();
        state.saved(job, Ok(String::new()), Some(content), Instant::now());
    }
}

#[test]
fn it_says_what_counts_and_where_from() {
    let mut state = state(TABLE);
    state.facts.runs_as.insert(("Claude Code".to_owned(), "fable".to_owned()), ("fable".to_owned(), "medium".to_owned()));
    let table = "\
Settings for  website   all projects

▌ Review               ‹ thorough ›             this project · others: skim
  Merge                ‹ the coordinator ›      this project
  PRs                  ‹ single ›               default

  Lead         tool      Claude Code
               model   ‹ fable ›                all projects
               effort  ‹ default (medium) ›

  Animations           ‹ on ›                   default

  none  skim  thorough
  How agents check. thorough: a full one.
  Counts from the next review.


  ↑↓ choose   ←→ change   tab all projects   q done

rules
  Write pull requests in English                all projects
  Run npm ci first                              this project
  To change a rule, tell the coordinator.";
    assert_eq!(shown(&state, 110, 40).join("\n"), table);
    keys(&mut state, &[Press::Tab, Press::Down]);
    let all = shown(&state, 110, 40);
    assert_eq!(all[2], "  Review               ‹ skim ›                 all projects · website has its own: thorough");
    assert_eq!(all[3], "▌ Merge                  set in each project");
    assert_eq!(all[13], "  Who merges. It's set in each project, never for all at once.");
    assert!(!all.iter().any(|line| line.contains("npm ci") || line.contains("change   ")), "{all:#?}");
}

#[test]
fn it_fits_any_pane_and_the_chosen_row_is_there() {
    let long = "a-model-with-quite-a-name-that-no-column-has-room-for";
    for text in [TABLE.to_owned(), TABLE.replace("\t\tfable", &format!("\t{long}\tfable")).replace("website", &long.repeat(2))] {
        for (cols, rows) in (36..125).step_by(11).flat_map(|cols| (14..45).step_by(10).map(move |rows| (cols, rows))) {
            let mut state = state(&text);
            for at in 0..state.facts.content.rows.len() * 2 {
                keys(&mut state, &[Press::All(at % 2 == 1), Press::Row(at / 2)]);
                for typing in [None, Some(long.to_owned())] {
                    state.facts.typing = typing;
                    let lines = shown(&state, cols, rows);
                    let wide = lines.iter().find(|line| fit(line, i64::MAX).1 > cols);
                    assert_eq!(wide, None, "in {cols} columns");
                    assert!(lines.len() as i64 <= rows, "{} lines in {rows}", lines.len());
                    assert!(lines.iter().any(|line| line.starts_with('▌')), "{lines:#?}");
                }
            }
        }
    }
    // However small.
    for (cols, rows) in (1..40).flat_map(|cols| (1..14).map(move |rows| (cols, rows))) {
        assert!(pane::frame(&state(TABLE).facts, (cols, rows), &OWN).len() as i64 <= rows);
    }
}

#[test]
fn flips_go_round_and_are_one_change() {
    let mut state = state(TABLE);
    keys(&mut state, &[Press::Right, Press::Right, Press::Left]);
    assert_eq!(of(&state, "Review"), (Some("none"), Some("skim")));
    assert_eq!(state.jobs.len(), 1, "only the last one is still to be saved: {:?}", state.jobs);
    done(&mut state);
    assert_eq!(noted(&state), "Saved for website. It was thorough.");
    // The same as for all projects: it follows them again.
    keys(&mut state, &[Press::Right]);
    assert_eq!(of(&state, "Review"), (None, Some("skim")));
    done(&mut state);
    assert_eq!(noted(&state), "Saved: website follows all projects again. It was thorough.");
    keys(&mut state, &[Press::Char('u')]);
    assert_eq!(of(&state, "Review"), (Some("thorough"), Some("skim")));
    assert!(state.facts.changes.is_empty());
}

#[test]
fn undo_goes_back_one_change_after_another_wherever_it_was() {
    let mut state = state(TABLE);
    let before = state.facts.content.clone();
    keys(&mut state, &[Press::Flip(2, 1), Press::Tab, Press::Flip(0, 1), Press::Tab, Press::Down, Press::Flip(6, 1)]);
    assert_eq!(
        (of(&state, "PRs").0, of(&state, "Review").1, of(&state, "Animations").0),
        (Some("stacked"), Some("thorough"), Some("off"))
    );
    assert_eq!(state.facts.changes.len(), 3);
    keys(&mut state, &[Press::Char('u'), Press::Char('u')]);
    assert_eq!((state.facts.at, state.facts.all), (0, true), "it goes to where that was");
    assert_eq!(args(state.jobs.back().unwrap()), ["--shared", "back", "Review", "thorough", "skim", "- PRs:"]);
    keys(&mut state, &[Press::Char('u'), Press::Char('u')]);
    assert_eq!(state.facts.content, before);
    assert_eq!(args(state.jobs.back().unwrap()), ["back", "PRs", "stacked", "", ""], "there was no line, so it's taken out");
}

#[test]
fn a_change_that_comes_back_is_none() {
    let mut state = state(TABLE);
    keys(&mut state, &[Press::Down, Press::Right, Press::Right]);
    assert_eq!(of(&state, "Merge").0, Some("me"));
    assert!(state.facts.changes.is_empty());
    assert!(!shown(&state, 110, 40).join("\n").contains("undo"));
}

#[test]
fn a_model_can_be_typed_and_left() {
    let mut state = state(TABLE);
    keys(&mut state, &[Press::Row(4), Press::Enter, Press::Char('q'), Press::Char('u'), Press::Back, Press::Char('x')]);
    assert_eq!(state.facts.typing.as_deref(), Some("qx"));
    keys(&mut state, &[Press::Esc]);
    assert_eq!(of(&state, "Lead model"), (None, Some("fable")));
    keys(&mut state, &[Press::Type, Press::Char('x'), Press::Enter]);
    assert_eq!(of(&state, "Lead model"), (Some("x"), Some("fable")));
    assert!(shown(&state, 110, 40).contains(&"  default  fable  sonnet  x  other…".to_owned()));
    // Nothing typed changes nothing, and what is behind the typed one is the first.
    keys(&mut state, &[Press::Enter, Press::Enter, Press::Right]);
    assert_eq!(of(&state, "Lead model").0, Some("default"));
    // There is nothing to type elsewhere.
    keys(&mut state, &[Press::Row(2), Press::Enter]);
    assert_eq!((state.facts.typing.clone(), of(&state, "PRs").0), (None, Some("stacked")));
}

fn typed(state: &mut State, text: &str) {
    keys(state, &[Press::Type]);
    text.chars().for_each(|c| keys(state, &[Press::Char(c)]));
    keys(state, &[Press::Enter]);
}

#[test]
fn a_model_typed_with_an_effort_is_both_and_one_change() {
    let mut state = state(TABLE);
    let before = state.facts.content.clone();
    keys(&mut state, &[Press::Row(4)]);
    typed(&mut state, "  opus   xhigh ");
    assert_eq!((of(&state, "Lead model").0, of(&state, "Lead effort").0), (Some("opus"), Some("xhigh")));
    assert_eq!(args(&state.jobs[0]), ["pick", "Lead model", "opus xhigh", "", ""]);
    assert_eq!(state.facts.changes.len(), 1);
    // A flip before that is saved doesn't take the effort's place.
    keys(&mut state, &[Press::Right]);
    assert_eq!(state.jobs.len(), 2);
    keys(&mut state, &[Press::Char('u'), Press::Char('u')]);
    assert_eq!(state.facts.content, before);
    assert_eq!(args(state.jobs.back().unwrap()), ["back", "Lead effort", "xhigh", "", "", "Lead model", "opus", "", ""]);
    done(&mut state);
    assert_eq!(noted(&state), "Undone for website: it's fable and default again.");
    // The effort alone, and what is no pair: settings.sh says what's wrong with that.
    typed(&mut state, "fable high");
    assert_eq!((of(&state, "Lead model").0, of(&state, "Lead effort").0), (None, Some("high")));
    typed(&mut state, "opus max (claude)");
    assert_eq!(args(state.jobs.back().unwrap()), ["pick", "Lead model", "opus max", "", ""]);
    typed(&mut state, "sonnet for now");
    assert_eq!(args(state.jobs.back().unwrap()), ["pick", "Lead model", "sonnet for now", ""]);
}

#[test]
fn a_choice_can_be_typed_as_it_is_shown() {
    let text = TABLE
        .replace("choice\ton\ton\t", "type\ta word\tType it.\nchoice\ton\tvery much\t")
        .replace("\ton\t\tCounts", "\toff\t\tCounts");
    let mut state = state(&text);
    keys(&mut state, &[Press::Row(6)]);
    typed(&mut state, "very much");
    assert_eq!(of(&state, "Animations").0, Some("on"));
}

#[test]
fn a_line_that_says_more_stays() {
    let mut state = state(&TABLE.replace("thorough\tskim\tskim\t", "thorough\tskim\tskim\town-more"));
    keys(&mut state, &[Press::Left]);
    assert_eq!(of(&state, "Review"), (Some("skim"), Some("skim")));
    done(&mut state);
    assert_eq!(noted(&state), "Saved for website. It was thorough.");
}

#[test]
fn what_someone_else_changed_since_is_not_undone() {
    let mut state = state(TABLE);
    keys(&mut state, &[Press::Right]);
    done(&mut state);
    let mut theirs = state.facts.content.clone();
    theirs.put("Review", false, Some("skim".to_owned()));
    state.renew(theirs.clone());
    // Another flip is a change of its own then: what it takes back is theirs.
    keys(&mut state, &[Press::Right]);
    assert_eq!(
        state.facts.changes.iter().map(|change| change.parts[0].before.as_deref()).collect::<Vec<_>>(),
        [Some("thorough"), Some("skim")]
    );
    done(&mut state);
    keys(&mut state, &[Press::Char('u'), Press::Char('u'), Press::Char('q')]);
    state.jobs.pop_front();
    let job = state.jobs.pop_front().unwrap();
    assert_eq!(args(&job), ["back", "Review", "none", "thorough", "- Merge:"]);
    assert!(!state.saved(job, Ok("Review was changed".to_owned()), Some(theirs), Instant::now()));
    assert_eq!((of(&state, "Review").0, state.facts.changes.len()), (Some("skim"), 0));
    assert!(shown(&state, 110, 40).contains(&"  ✗ Not undone: Review was changed".to_owned()));
}

#[test]
fn undo_goes_back_to_what_was_saved_if_a_later_flip_was_not() {
    let mut state = state(TABLE);
    keys(&mut state, &[Press::Right]);
    let (job, one) = (state.jobs.pop_front().unwrap(), state.facts.content.clone());
    state.busy = true;
    keys(&mut state, &[Press::Right]);
    state.saved(job, Ok(String::new()), Some(one.clone()), Instant::now());
    let job = state.jobs.pop_front().unwrap();
    state.saved(job, Err("no".to_owned()), Some(one), Instant::now());
    keys(&mut state, &[Press::Char('u')]);
    assert_eq!(args(&state.jobs[0]), ["back", "Review", "none", "thorough", "- Merge:"]);
}

#[test]
fn what_was_not_saved_is_said_and_shown_as_it_is() {
    let mut state = state(TABLE);
    let before = state.facts.content.clone();
    keys(&mut state, &[Press::Right, Press::Char('q')]);
    assert_eq!(state.ending, Some(false));
    let job = state.jobs.pop_front().unwrap();
    let ends = state.saved(job, Err("can't write it".to_owned()), Some(before.clone()), Instant::now());
    assert!(!ends, "the user has to see it");
    assert_eq!((&state.facts.content, state.facts.changes.len()), (&before, 0));
    assert!(shown(&state, 110, 40).contains(&"  ✗ Not saved: Review: can't write it".to_owned()));
}

#[test]
fn what_was_not_saved_is_said_although_more_is_on_its_way() {
    let mut state = state(TABLE);
    let before = state.facts.content.clone();
    keys(&mut state, &[Press::Right, Press::Row(2), Press::Right, Press::Char('q')]);
    assert_eq!((state.jobs.len(), state.facts.changes.len()), (2, 2));
    let job = state.jobs.pop_front().unwrap();
    assert!(!state.saved(job, Err("can't write it".to_owned()), Some(before.clone()), Instant::now()));
    assert_eq!(state.facts.changes.iter().map(|change| change.parts[0].key.as_str()).collect::<Vec<_>>(), ["PRs"]);
    done(&mut state);
    assert!(shown(&state, 110, 40).contains(&"  ✗ Not saved: Review: can't write it".to_owned()));
    // An undo that failed can be tried again.
    keys(&mut state, &[Press::Char('u')]);
    let job = state.jobs.pop_front().unwrap();
    state.saved(job, Err("PRs: no".to_owned()), None, Instant::now());
    assert_eq!(state.facts.changes.len(), 1);
    assert!(shown(&state, 110, 40).contains(&"  ✗ Not undone: PRs: no".to_owned()));
}

#[test]
fn at_the_first_start_enter_goes_on_and_q_does_not() {
    let start = || {
        let mut state = state(TABLE);
        state.facts.start = true;
        state
    };
    let mut state = start();
    assert_eq!((state.press(Press::Char('q'), Instant::now()), state.went_on), (Then::End, false));
    assert_eq!((state.press(Press::Enter, Instant::now()), state.went_on), (Then::End, true));
    // With a change on its way, once that is saved, and not if it couldn't be.
    for (said, goes) in [(Ok(String::new()), true), (Err("no".to_owned()), false)] {
        let mut state = start();
        keys(&mut state, &[Press::Right]);
        assert_eq!((state.press(Press::Enter, Instant::now()), state.went_on), (Then::Draw, false));
        let (job, content) = (state.jobs.pop_front().unwrap(), state.facts.content.clone());
        assert_eq!((state.saved(job, said, Some(content), Instant::now()), state.went_on), (goes, goes));
    }
    // An enter that was on its way when it failed doesn't go on. Once that could be read, it does.
    let mut state = start();
    state.facts.failed = Some(("no".to_owned(), Instant::now()));
    assert_eq!((state.press(Press::Enter, Instant::now()), state.went_on), (Then::Draw, false));
    state.facts.failed = Some(("no".to_owned(), Instant::now().checked_sub(SEEN * 2).unwrap()));
    assert_eq!((state.press(Press::Enter, Instant::now()), state.went_on), (Then::End, true));
    // A typed model has its own enter.
    let mut state = start();
    keys(&mut state, &[Press::Row(4), Press::Char('t'), Press::Char('x'), Press::Enter]);
    assert_eq!((of(&state, "Lead model").0, state.ending), (Some("x"), None));
    let lines = shown(&state, 110, 40);
    assert_eq!(lines[1], "This is how it will work here. Change what you like now, or later with heel settings.");
    assert!(lines.contains(&"  Counts from the start.".to_owned()), "{lines:#?}");
    let last = "  enter start   ↑↓ choose   ←→ change   t type a model   u undo   tab all projects   q start nothing";
    assert!(lines.contains(&last.to_owned()), "{lines:#?}");
}

#[test]
fn it_says_when_no_project_was_found() {
    let mut state = state(TABLE);
    state.facts.lost = true;
    let lines = shown(&state, 110, 40);
    assert_eq!(lines[1], "No project was found here, so this is only what counts for all projects.");
}

#[test]
fn ctrl_c_starts_nothing_even_after_enter() {
    let mut state = state(TABLE);
    state.facts.start = true;
    keys(&mut state, &[Press::Right, Press::Enter]);
    let (job, content) = (state.jobs.pop_front().unwrap(), state.facts.content.clone());
    state.busy = true;
    let table = Arc::new(Table { state: Mutex::new(state), news: Condvar::new(), project: Project::named("website") });
    let saves = Arc::clone(&table);
    let saving = thread::spawn(move || {
        thread::sleep(Duration::from_millis(100));
        assert!(saves.lock().saved(job, Ok(String::new()), Some(content), Instant::now()));
        saves.news.notify_all();
    });
    assert_eq!(table.leave(), (None, NOTHING));
    saving.join().unwrap();
    table.lock().went_on = true;
    assert_eq!(table.leave(), (None, 0));
}

#[test]
fn it_ends_once_all_is_saved() {
    let mut state = state(TABLE);
    assert_eq!(state.press(Press::Char('q'), Instant::now()), Then::End);
    keys(&mut state, &[Press::Right]);
    assert_eq!(state.press(Press::Char('q'), Instant::now()), Then::Draw);
    let (job, content) = (state.jobs.pop_front().unwrap(), state.facts.content.clone());
    assert!(state.saved(job, Ok(String::new()), Some(content), Instant::now()));
}

#[test]
fn saved_is_said_only_where_it_was_changed() {
    let mut state = state(TABLE);
    keys(&mut state, &[Press::Right, Press::Down]);
    done(&mut state);
    let lines = shown(&state, 110, 40);
    assert!(!lines.iter().any(|line| line.contains('✓')), "{lines:#?}");
}

#[test]
fn a_wrong_value_is_red_and_says_what_it_can_be() {
    let state = state(&TABLE.replace("thorough\tskim\tskim\t", "deep\tskim\tskim\town-wrong"));
    let frame = pane::frame(&state.facts, (110, 40), &OWN);
    assert!(frame[2].contains(&s("deep", OWN.red).bold().on(OWN.track)), "{:?}", frame[2]);
    assert!(shown(&state, 110, 40).contains(&"  deep is wrong here. It can be none, skim, thorough.".to_owned()));
}

#[test]
fn what_looks_clickable_is() {
    let state = state(TABLE);
    let frame = pane::frame(&state.facts, (110, 40), &OWN);
    let at = |row: usize, text: &str| {
        let line = paint_plain(&frame[row], 200);
        let start = line.find(text).unwrap_or_else(|| panic!("{text} isn't in {line}"));
        pressed(&frame[row], line[..start].chars().count() as i64)
    };
    assert_eq!(at(0, "all projects"), Some(Press::All(true)));
    assert_eq!((at(3, "‹"), at(3, "›")), (Some(Press::Flip(1, -1)), Some(Press::Flip(1, 1))));
    assert_eq!((at(3, "Merge"), at(3, "this project")), (Some(Press::Row(1)), Some(Press::Row(1))));
    assert_eq!(at(12, "skim"), Some(Press::Pick(1)));
    assert_eq!((at(17, "tab"), at(17, "done")), (Some(Press::Tab), Some(Press::Char('q'))));
}

#[test]
fn it_prints_all_that_it_shows() {
    assert_eq!(print::text(&Told::Table(content(TABLE)), false), TABLE);
}
