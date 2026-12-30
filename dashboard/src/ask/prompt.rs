//! Whether a pane is free for us. herdr types a command there, with Enter: behind something that the user has typed, both would run
//! as one. And a pane that closes takes along all it shows and all that runs in it. So the rule is: a command goes only behind a
//! prompt that is surely empty, a pane is closed only if surely nothing in it is the user's, and in every doubt it stays as it is.
//!
//! For the scripts that haven't moved, bin/prompt.sh does the same. The tests below hold both to it.

use super::{json, output_within, run, Failed, Result, Why};
use crate::shared::prompt::{is_only, Empty, Rows};
use crate::time::now;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

const SHELLS: [&str; 11] = ["sh", "bash", "zsh", "fish", "dash", "ksh", "tcsh", "csh", "nu", "elvish", "xonsh"];
/// Between two looks at a pane.
const MOMENT: Duration = Duration::from_millis(250);
/// How long a new pane has until it's at rest, in seconds, and how long herdr has for each answer about one. It has them at once, or it
/// hangs, and then nothing is known of the pane.
const PATIENCE: f64 = 10.0;
const ANSWER: Duration = Duration::from_secs(5);

/// How an empty prompt looks in a pane, as far as it can be told: see learn.
#[derive(Debug, PartialEq)]
pub struct Learned {
    /// None if it can't be told. Then no prompt counts as empty.
    pub empty: Option<Empty>,
    pub ended: Ended,
    /// The pane that was opened for it, if it's still open, as someone may have used it meanwhile.
    pub left: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum Ended {
    AtRest,
    /// There was no room for another pane.
    NoRoom,
    /// The new pane never came to rest. Another one wouldn't either.
    Restless,
    /// herdr opened none, for another reason than the room. If it only took too long, one can still open later, which nobody closes.
    Failed(Failed),
}

/// A prompt can look like anything, so this types a letter in a pane of its own, as wide as that one, to see which line it's on, and
/// closes it again.
pub fn learn(pane: &str, folder: &str) -> Learned {
    let mut probe = match Opened::below(pane, folder) {
        Ok(probe) => probe,
        Err(failed) => {
            // It says no in the same way if it isn't there at all.
            let has_no_room = matches!(failed.why, Why::Ended(Some(_), _) | Why::Refused(..)) && look(pane).is_some();
            return Learned { empty: None, ended: if has_no_room { Ended::NoRoom } else { Ended::Failed(failed) }, left: None };
        }
    };
    let mut empty = None;
    let rests = probe.settles();
    if rests {
        let before = probe.screen.clone();
        probe.note_jobs();
        if run("herdr", &["pane", "send-text", &probe.pane, "x"]).is_ok() {
            // A shell can suggest the rest of the line a moment later.
            for _ in 0..6 {
                if !probe.settles() || probe.screen != before {
                    break;
                }
                pause();
            }
            probe.was_used |= probe.screen.has_run_since(&before);
            empty = Empty::learn(&before, &probe.screen);
        }
    }
    probe.look();
    let now = probe.screen.clone();
    Learned {
        empty: empty.filter(|_| !probe.was_used), // what stands there can be the user's
        ended: if rests { Ended::AtRest } else { Ended::Restless },
        left: probe.close_if_like(&now).err(),
    }
}

/// Whether a shell, and nothing else, is in front there.
pub fn is_at_prompt(pane: &str) -> bool {
    shell_in_front(pane).is_some()
}

/// The same, and nothing is typed.
pub fn is_empty(pane: &str, empty: &Empty) -> bool {
    is_at_prompt(pane) && latest(pane).is_some_and(|now| empty.is_in(&now))
}

/// Whether all there is in it comes from herdr, which typed that command there, and got that answer: nothing else in view, or out of
/// it. Nor may its shell have a child: a job in the background, or one that was stopped, shows nowhere else.
pub fn is_only_herdrs(pane: &str, command: &str, answer: &str, empty: Option<&Empty>) -> bool {
    let has_job = || shell_in_front(pane).and_then(children).is_none_or(|all| !all.is_empty());
    let is_all_in_view = || look(pane).is_some_and(|seen| seen["scroll"]["max_offset_from_bottom"] == 0 && is_at_end(&seen));
    !has_job() && is_all_in_view() && read(pane).is_some_and(|text| is_only(&text, command, answer, empty))
}

/// A pane that we have opened. Its shell has nothing of the user's in it. It opens without the focus, so nobody can type there before
/// it has that.
pub struct Opened {
    pub pane: String,
    /// Whether it had the focus at any look, or there was no telling. So each wait looks.
    pub was_used: bool,
    /// How it looked last, when it was waited for.
    pub screen: Rows,
    /// What its shell has started by itself, as some prompts do. None if that can't be told.
    own: Option<BTreeSet<i64>>,
}

impl Opened {
    /// Below that one, with half of its room, if it has enough.
    pub fn below(pane: &str, folder: &str) -> Result<Self> {
        let args = ["pane", "split", pane, "--direction", "down", "--ratio", "0.5", "--cwd", folder, "--no-focus"];
        let new = json("herdr", &args)?;
        let pane = new.pointer("/result/pane/pane_id").and_then(Value::as_str);
        let pane = pane.ok_or_else(|| Failed::new("herdr pane split", Why::Odd))?.to_owned();
        Ok(Opened { pane, was_used: false, screen: Rows::default(), own: None })
    }

    /// Whether it has the focus now.
    pub fn look(&mut self) {
        self.was_used |= look(&self.pane).is_none_or(|seen| seen["focused"] != false);
    }

    /// Waits until a shell is in front there and draws nothing anymore, for ten seconds, or the one look longer that it's at by then. One
    /// that has just opened first starts its shell.
    pub fn settles(&mut self) -> bool {
        let mut before = Rows::default();
        let until = now() + PATIENCE;
        // The clock can be set back meanwhile, but there are never more looks than fit into that time.
        for _ in 0..40 {
            if now() >= until {
                break;
            }
            self.look();
            self.screen = latest(&self.pane).unwrap_or_default();
            if !self.screen.is_blank() && self.screen == before && is_at_prompt(&self.pane) {
                return true;
            }
            before = self.screen.clone();
            pause();
        }
        false
    }

    /// Notes what its shell has started by itself. If that is another one at each look, it can't be told.
    pub fn note_jobs(&mut self) {
        let mut before = None;
        for _ in 0..5 {
            self.look();
            self.own = self.jobs();
            if self.own.is_none() || self.own == before {
                return;
            }
            before = self.own.take();
            pause();
        }
    }

    fn jobs(&self) -> Option<BTreeSet<i64>> {
        children(front(&self.pane)?["shell_pid"].as_i64()?)
    }

    /// Whether it still looks like that, and nobody has been there. Then a command can go in.
    pub fn is_untouched(&self, screen: &Rows) -> bool {
        !screen.is_blank() && !self.was_used && is_at_prompt(&self.pane) && latest(&self.pane).as_ref() == Some(screen)
    }

    /// Whether nothing has come since its jobs were noted.
    pub fn has_no_job(&self) -> bool {
        let new = |own: &BTreeSet<i64>| Some(self.jobs()?.is_subset(own));
        self.own.as_ref().and_then(new) == Some(true)
    }

    /// Closes it if it still looks like that, and surely nothing is in it. Else it stays: that is the pane.
    pub fn close_if_like(self, screen: &Rows) -> std::result::Result<(), String> {
        let closes = self.is_untouched(screen) && self.has_no_job() && run("herdr", &["pane", "close", &self.pane]).is_ok();
        if closes {
            Ok(())
        } else {
            Err(self.pane)
        }
    }
}

/// Its answer about a pane, None if there is none soon.
fn asked(args: &[&str]) -> Option<Value> {
    serde_json::from_slice(&output_within(ANSWER, "herdr", args).ok()?).ok()
}

/// What herdr says of a pane, such as its focus and how far it's scrolled up.
fn look(pane: &str) -> Option<Value> {
    asked(&["pane", "get", pane])?.pointer_mut("/result/pane").map(Value::take)
}

fn is_at_end(seen: &Value) -> bool {
    seen["scroll"]["offset_from_bottom"] == 0
}

/// Its latest lines. One that goes over several rows is one line, as what is typed can end like a prompt in the last of them.
fn read(pane: &str) -> Option<String> {
    let text = output_within(ANSWER, "herdr", &["pane", "read", pane, "--source", "recent-unwrapped", "--lines", "60"]).ok()?;
    Some(String::from_utf8_lossy(&text).into_owned())
}

/// None if it's scrolled up: then someone is reading there.
fn latest(pane: &str) -> Option<Rows> {
    look(pane).filter(is_at_end)?;
    read(pane).map(|text| Rows::new(&text))
}

/// What runs there.
fn front(pane: &str) -> Option<Value> {
    asked(&["pane", "process-info", "--pane", pane])?.pointer_mut("/result/process_info").map(Value::take)
}

/// The shell there, if it and nothing else is in front.
fn shell_in_front(pane: &str) -> Option<i64> {
    let front = front(pane)?;
    let shell = front["shell_pid"].as_i64()?;
    let [one] = front["foreground_processes"].as_array()?.as_slice() else { return None };
    let is_it = front["foreground_process_group_id"] == shell && one["pid"] == shell;
    (is_it && SHELLS.contains(&one["name"].as_str()?)).then_some(shell)
}

/// What that shell has started and what still runs, also in the background or stopped: that shows nowhere else. None if there is no
/// such shell, or it can't be told.
fn children(shell: i64) -> Option<BTreeSet<i64>> {
    let all = parents()?;
    let is_there = all.iter().any(|(process, _)| *process == shell);
    is_there.then(|| all.iter().filter(|(_, parent)| *parent == shell).map(|(process, _)| *process).collect())
}

/// Each process and its parent. Linux has them in files, and a small one has no ps.
fn parents() -> Option<Vec<(i64, i64)>> {
    let files = proc();
    if fs::read(files.join("self/status")).is_err() {
        let list = run("ps", &["-axo", "pid=,ppid="]).ok()?;
        return Some(list.lines().filter_map(|line| pair(line.split_whitespace())).collect());
    }
    let is_process = |name: &str| name.starts_with(|c: char| c.is_ascii_digit());
    let its = |entry: fs::DirEntry| {
        // One can end while this reads.
        let status = entry
            .file_name()
            .to_str()
            .filter(|name| is_process(name))
            .and_then(|_| fs::read(entry.path().join("status")).ok())?;
        let status = String::from_utf8_lossy(&status);
        let value = |name: &str| status.lines().find_map(|line| line.strip_prefix(name)).map(str::trim);
        pair([value("Pid:")?, value("PPid:")?].into_iter())
    };
    Some(fs::read_dir(files).ok()?.flatten().filter_map(its).collect())
}

fn pair<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<(i64, i64)> {
    Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
}

/// The shell's tests have one of their own.
fn proc() -> PathBuf {
    #[cfg(test)]
    if let Some(home) = crate::world::home() {
        return home.join("proc");
    }
    std::env::var_os("HEEL_PROC").filter(|folder| !folder.is_empty()).map_or_else(|| "/proc".into(), PathBuf::from)
}

fn pause() {
    super::pause(MOMENT);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{shell, Files, World};
    use serde_json::json;

    /// A world with the pane p1, in the folder of a topic. The next one that opens is p2.
    fn world(prompt: &str) -> World {
        let w = World::new();
        w.says("prompt", prompt);
        w.list("panes").push(json!({"pane_id": "p1", "workspace_id": "w1", "tab_id": "w1:t1", "cwd": "/app", "runs": ""}));
        w
    }

    /// More about that pane.
    fn change(files: &mut Files, pane: &str, more: &Value) {
        files.change("panes", |panes| {
            for one in panes.iter_mut().filter(|one| one["pane_id"] == pane) {
                one.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            }
        });
    }

    /// From the first moment that p2 is there it's like that, and from the second one like that.
    fn someone_does(w: &World, first: Value, then: Value) {
        let mut next = vec![then, first];
        w.meanwhile(move |files| {
            if files.list("panes").len() > 1 {
                change(files, "p2", next.last().unwrap());
                next.truncate(next.len().max(2) - 1);
            }
        });
    }

    /// The x is typed.
    fn has_x(files: &Files) -> bool {
        files.text("calls").is_some_and(|calls| calls.contains("herdr pane send-text p2 x"))
    }

    fn learned() -> Learned {
        learn("p1", "/app")
    }

    /// The functions of bin/prompt.sh, with a herdr whose new pane shows $shows, and $later once something is typed there.
    const IN_SHELL: &str = r#"source "$(dirname "$0")/../bin/prompt.sh"; proc=/nowhere
        herdr() {
          case "$1 $2" in
            "pane get") echo '{"result": {"pane": {"focused": false, "scroll": {"offset_from_bottom": 0, "max_offset_from_bottom": 0}}}}' ;;
            "pane process-info") echo '{"result": {"process_info": {"shell_pid": 100, "foreground_process_group_id": 100,
              "foreground_processes": [{"pid": 100, "name": "zsh"}]}}}' ;;
            "pane split") echo '{"result": {"pane": {"pane_id": "p2"}}}' ;;
            "pane read") printf '%s\n' "$shows" ;;
            "pane send-text") shows=$later ;;
          esac
        }
        ps() { echo "100 1"; }
        sleep() { :; }
        "#;

    /// What that prints in shell for each of these, whose texts are $1 and on.
    fn each_in_shell(script: &str, all: &[&[&str]]) -> Vec<String> {
        let args = all.concat();
        let script = format!("{IN_SHELL} while (($#)); do {script}; printf '\\036'; shift {}; done", all[0].len());
        let (_, out) = shell(&script, &args, "");
        let said: Vec<String> = out.split_terminator('\u{1e}').map(str::to_owned).collect();
        assert_eq!(said.len(), all.len(), "it ended before the last one: {out}");
        said
    }

    #[test]
    fn a_prompt_can_look_like_anything() {
        // What a new pane shows, what it shows with an x typed, and what of that is an empty prompt.
        let all: [[&str; 3]; 16] = [
            ["me@mac app % ", "me@mac app % x", "me@mac app %"],
            ["app on main\n❯ \n-- INSERT -- 10:05", "app on main\n❯ x\n-- INSERT -- 10:06", "❯\n-- INSERT -- 0:0"],
            ["app %       main 09:41", "app % x     main 09:41", "app % main 0:0"],
            ["\nHello.\n\nmac:app me$ ", "\nHello.\n\nmac:app me$ x", "mac:app me$"],
            ["09:59 $", "10:00 $ x", "0:0 $"],
            ["max $ ", "max $ x", "max $"],
            ["ä \u{1f980}❯ \t ", "ä \u{1f980}❯ xargs rm", "ä \u{1f980}❯"], // the shell suggests the rest
            ["$ \n\n \n", "$ x\n", "$"],
            ["❯\u{a0}", "❯\u{a0}x", "❯\u{a0}"],
            // Like a line that goes on.
            ["> ", "> x", ""],
            // Nothing shows, or something else.
            ["$ ", "$ ", ""],
            ["$ ", "$ y", ""],
            ["a % ", "b % x", ""],
            // More than one line has changed.
            ["$ \na", "$ x\nb", ""],
            ["\n$ ", "a\n$ x", ""],
            ["$ ", "$ x\nmore", ""],
        ];
        let sames =
            each_in_shell(r#"shows=$1 later=$2; learn_prompt p1 /; echo "$probe:$empty""#, &all.each_ref().map(|one| &one[..]));
        for ([before, with_x, empty], same) in all.into_iter().zip(sames) {
            let w = world("");
            w.says("screen-p2", before);
            w.meanwhile(|files| {
                if has_x(files) {
                    files.put("screen-p2", with_x);
                }
            });
            let learned = learned();
            assert_eq!(learned.empty.map(|empty| empty.text()).unwrap_or_default(), empty, "{before:?}");
            assert_eq!((learned.ended, learned.left), (Ended::AtRest, None));
            assert_eq!(same.trim_end_matches('\n'), format!(":{empty}"), "in shell: {before:?}");
        }
    }

    #[test]
    fn only_one_with_nothing_typed_is_empty() {
        let two = ["app on main\n❯ \n-- INSERT -- 10:05", "app on main\n❯ x\n-- INSERT -- 10:05"];
        let right = ["app %       main 09:41", "app % x     main 09:41"];
        let all = [
            (two, "bye\napp on main took 2h\n❯\n-- INSERT -- 09:41\n\n", true),
            (two, "❯   \n--  INSERT -- 9:41", true),
            (two, "app on main\n❯ make deploy\n-- INSERT -- 09:41", false),
            (two, "app on main\n❯\n-- NORMAL -- 09:41", false),
            (two, "app on main\n❯ \u{a0}\n-- INSERT -- 09:41", false),
            (two, "app on main\n➜\n-- INSERT -- 09:41", false),
            (two, "-- INSERT -- 09:41", false),
            (two, "", false),
            (two, "❯\n-- INSERT -- 09:41\nbye", false),
            (right, "app %   main 09:41", true),
            (right, "app % ls   main 09:41", false),
        ];
        let words: Vec<_> = all.iter().map(|([before, with_x], now, _)| [*before, *with_x, *now]).collect();
        let script = "shows=$1 later=$2; learn_prompt p1 /; shows=$3; if is_empty p1; then echo true; else echo false; fi";
        let sames = each_in_shell(script, &words.iter().map(|one| &one[..]).collect::<Vec<_>>());
        for (([before, with_x], now, is), same) in all.into_iter().zip(sames) {
            let empty = Empty::learn(&Rows::new(before), &Rows::new(with_x)).unwrap();
            let w = world("");
            w.says("screen-p1", now);
            assert_eq!(is_empty("p1", &empty), is, "{now:?}");
            assert_eq!(same.trim_end(), is.to_string(), "in shell: {now:?}");
            assert_eq!(Empty::of(&empty.text()).unwrap().is_in(&Rows::new(now)), is, "passed on: {now:?}");
        }
    }

    #[test]
    fn nothing_goes_where_something_can_be() {
        let w = world("DIR % {}");
        let empty = learned().empty.unwrap();
        assert!(is_at_prompt("p1") && is_empty("p1", &empty));
        for (more, is_prompt) in [
            (json!({"typed": "make deploy"}), true),
            (json!({"typed": "", "scrolled": 5}), true),
            (json!({"scrolled": 0, "runs": "vim"}), false),
        ] {
            change(&mut w.files(), "p1", &more);
            assert_eq!((is_at_prompt("p1"), is_empty("p1", &empty)), (is_prompt, false), "{more}");
        }
        change(&mut w.files(), "p1", &json!({"runs": ""}));
        assert!(is_empty("p1", &empty) && !is_empty("p9", &empty));
        w.with("herdr-down");
        assert!(!is_at_prompt("p1") && !is_empty("p1", &empty) && !is_only_herdrs("p1", "a", "b", Some(&empty)));
        let Ended::Failed(failed) = learned().ended else { panic!("it's no matter of the room") };
        assert_eq!(failed.what, "herdr pane split");
        w.without("herdr-down");
        w.says("split-fails", "2"); // the second that it hears of
        assert_eq!(learned(), Learned { empty: None, ended: Ended::NoRoom, left: None });
    }

    /// Each question would wait for as long as any command may take, and there are many.
    #[test]
    fn a_herdr_that_hangs_isnt_waited_for() {
        for (from, most) in [("pane split", 30.0), ("pane get", 40.0), ("pane process-info", 40.0)] {
            let w = world("DIR % {}");
            w.says("herdr-hangs", from);
            let before = w.state().now;
            let learned = learned();
            let took = w.state().now - before;
            assert!(took <= most, "{from}: {took} seconds");
            if from == "pane split" {
                assert!(matches!(learned.ended, Ended::Failed(Failed { why: Why::TooLong(_), .. })), "{learned:?}");
            } else {
                assert_eq!(learned, Learned { empty: None, ended: Ended::Restless, left: Some("p2".to_owned()) }, "{from}");
            }
        }
    }

    #[test]
    fn the_new_pane_is_as_wide_and_closes_again() {
        let w = world("DIR % {}");
        assert_eq!(learned(), Learned { empty: Empty::of("app %"), ended: Ended::AtRest, left: None });
        let does = |call: &String| !["pane get", "pane read", "process-info", "ps "].iter().any(|asks| call.contains(asks));
        let calls: Vec<String> = w.calls().into_iter().filter(does).collect();
        let split = "herdr pane split p1 --direction down --ratio 0.5 --cwd /app --no-focus";
        assert_eq!(calls, [split, "herdr pane send-text p2 x", "herdr pane close p2"]);
        assert_eq!(w.list("panes").len(), 1);
    }

    #[test]
    fn it_stays_if_someone_uses_it() {
        let used = |first: Value, then: Value| {
            let w = world("DIR % {}");
            someone_does(&w, first, then);
            assert_eq!(learned(), Learned { empty: None, ended: Ended::AtRest, left: Some("p2".to_owned()) });
            assert_eq!(w.called("herdr pane close"), 0);
        };
        used(json!({"focused": true, "typed": "xrm -r build"}), json!({}));
        // Also if they have left it again: nothing but the focus tells it from a prompt.
        used(json!({"focused": true, "typed": "rm -rf build"}), json!({"focused": false}));
        // Or it got the focus by itself.
        used(json!({"focused": true}), json!({"focused": false}));

        // Without the focus at any look, something has run there: the prompt is below it.
        let w = world("");
        w.says("screen-p2", "$ ");
        w.meanwhile(|files| {
            if has_x(files) {
                files.put("screen-p2", "$ x\nx: not found\n$ ");
            }
        });
        assert_eq!(learned(), Learned { empty: None, ended: Ended::AtRest, left: Some("p2".to_owned()) });

        // And with a program in front, it doesn't come to rest.
        let w = world("DIR % {}");
        someone_does(&w, json!({"focused": true, "runs": "vim notes"}), json!({}));
        assert_eq!(learned(), Learned { empty: None, ended: Ended::Restless, left: Some("p2".to_owned()) });
        assert_eq!(w.called("herdr pane send-text"), 0);
    }

    #[test]
    fn one_that_never_rests_is_no_help() {
        let w = world("a {}");
        w.meanwhile(|files| {
            let other = if files.text("prompt").unwrap().starts_with('a') { "b {}" } else { "a {}" };
            files.put("prompt", other);
        });
        let before = w.state().now;
        assert_eq!(learned(), Learned { empty: None, ended: Ended::Restless, left: Some("p2".to_owned()) });
        let took = w.state().now - before;
        assert_eq!((took, w.called("herdr pane send-text")), (10.0, 0));
    }

    /// Some prompts start something of their own, which is there from the beginning. What comes later can be the user's.
    #[test]
    fn a_job_keeps_it_open() {
        let left = |w: &World| {
            let learned = learned();
            assert_eq!(learned.empty, Empty::of("app %"), "what runs there doesn't matter for that");
            assert_eq!(w.called("herdr pane close"), usize::from(learned.left.is_none()));
            learned.left.is_some()
        };
        let w = world("DIR % {}");
        w.says("children", "4700\n");
        assert!(!left(&w));

        let w = world("DIR % {}");
        w.says("children", "4700\n");
        w.meanwhile(|files| {
            if has_x(files) {
                files.put("children", "4700\n4711\n");
            }
        });
        assert!(left(&w));

        for doubt in ["children-change", "no-ps"] {
            let w = world("DIR % {}");
            w.with(doubt);
            assert!(left(&w), "{doubt}");
        }
    }

    /// As in a container. What runs is only in /proc then.
    #[test]
    fn without_ps_the_jobs_are_found_too() {
        let small = |w: &World, process: i64, parent: i64| {
            let status = format!("Name:\tzsh (a) b\nState:\tS\nPid:\t{process}\nPPid:\t{parent}\nTracerPid:\t7\n");
            w.write(&format!("proc/{process}/status"), &status);
        };
        let w = world("DIR % {}");
        w.with("no-ps");
        w.write("proc/self/status", "");
        small(&w, 100, 1);
        assert_eq!((learned().left, children(100)), (None, Some(BTreeSet::new())));
        small(&w, 4711, 100);
        w.write("proc/4712/stat", "one that has just ended");
        assert_eq!((children(100), children(99)), (Some(BTreeSet::from([4711])), None));
        assert_eq!(w.called("ps"), 0);
    }

    /// Of the real processes here, as this machine says it.
    #[test]
    fn the_jobs_of_a_real_process_are_found() {
        let mut job = std::process::Command::new("sleep").arg("60").spawn().unwrap();
        let its = children(std::process::id().into());
        job.kill().and_then(|()| job.wait()).unwrap();
        assert!(its.unwrap().contains(&job.id().into()));
        assert_eq!(children(99_999_999), None);
    }

    #[test]
    fn a_pane_with_only_herdrs_own_in_it() {
        let greeted = ["\nHello 1.\nmac app % ", "\nHello 1.\nmac app % x"];
        let two = ["on main\n❯ ", "on main\n❯ x"];
        let none = ["> ", "> x"];
        let all = [
            (none, "mac app % go --back c9\nnot there\nmac app %\n\n", true),
            (none, "go --back c9\nmac app % go --back c9\nnot there\nmac app %", true), // it was typed before the prompt was there
            (none, "on main\n❯ go --back c9\nnot there\non main\n❯", true),
            (greeted, "\nHello 22.\nmac app % go --back c9\nnot there\nmac app %", true),
            (two, "on main\n❯ go --back c9\nnot there\non main\n❯", true),
            (none, "\nHello 1.\nmac app % go --back c9\nnot there\nmac app %", false),
            (greeted, "\nCall them.\nmac app % go --back c9\nnot there\nmac app %", false),
            (greeted, "\nHello 1.\nCall them.\nmac app % go --back c9\nnot there\nmac app %", false),
            (greeted, "Hello 1.\nmac app % go --back c9\nnot there\nmac app %", false),
            // Symbols that a Mac takes for the same when it sorts.
            (none, "❯ go --back c9\nnot there\n➜", false),
            (none, "❯go --back c9\nnot there\n❯", true),
            (none, "mac app % go --back c9\nnot there\nmac app % \u{a0}", false),
            (none, "mac app % go --back c9\nnot there\nmac app % ls", false),
            (none, "mac app % go --back c9\nnot there\nls\nmac app %", false),
            (none, "mac app % go --back c9\nnot here\nmac app %", false),
            (none, "mac app % go --back c9\nnot there", false),
            (none, "mac app % go --back c9", false),
            (none, "mac app % go --back\nnot there\nmac app %", false),
            (none, "go --back c9\nnot there\nmac app %", false),
            (none, "go --back c9\ngo --back c9\nnot there\n", false),
            (none, "", false),
        ];
        let words: Vec<_> = all.iter().map(|([before, with_x], now, _)| [*before, *with_x, *now]).collect();
        let script = "shows=$1 later=$2; learn_prompt p1 /; shows=$3
            if only_herdrs p1 'go --back c9' 'not there'; then echo true; else echo false; fi";
        let sames = each_in_shell(script, &words.iter().map(|one| &one[..]).collect::<Vec<_>>());
        let is_it = |empty: Option<&Empty>| is_only_herdrs("p1", "go --back c9", "not there", empty);
        for (([before, with_x], now, is), same) in all.into_iter().zip(sames) {
            let empty = Empty::learn(&Rows::new(before), &Rows::new(with_x));
            let w = world("");
            w.says("screen-p1", now);
            assert_eq!(is_it(empty.as_ref()), is, "{now:?}");
            assert_eq!(same.trim_end(), is.to_string(), "in shell: {now:?}");
        }
        // Nor is it with a job, out of view, or with something else in front.
        let w = world("");
        w.says("screen-p1", all[0].1);
        assert!(is_it(None));
        w.says("children", "4711\n");
        assert!(!is_it(None));
        w.with("no-ps");
        assert!(!is_it(None));
        w.without("no-ps");
        w.says("children", "");
        for more in [
            json!({"scrollback": 3}),
            json!({"scrollback": 3, "scrolled": 3}),
            json!({"scrollback": 0, "scrolled": 0, "runs": "vim"}),
        ] {
            change(&mut w.files(), "p1", &more);
            assert!(!is_it(None), "{more}");
        }
    }
}
