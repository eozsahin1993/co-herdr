//! The usage in a made-up world: the limits as a session's status line kept them, and the tokens from logs as Claude Code writes them. In a
//! real terminal it's in dashboard/tests/program/usage.rs.

use super::logic::Total;
use super::{bar, Usage};
use crate::agents::claude_logs::Tokens;
use crate::pane::Screen;
use crate::world::{World, BEGIN};
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// When the world begins, as Claude Code writes it.
const NOW: &str = "2026-03-10T00:00:00.000Z";

/// The limits, as they were told that many minutes ago.
fn limits(w: &World, ago: f64, all: Value) {
    w.write("heel/state/limits.json", &json!({"at": w.state().now - ago * 60.0, "rate_limits": all}).to_string());
}

/// One that is used that far, and begins anew in so many minutes.
fn used(percent: f64, minutes: f64) -> Value {
    json!({"used_percentage": percent, "resets_at": BEGIN + minutes * 60.0 + 30.0})
}

fn both(w: &World) {
    limits(w, 1.0, json!({"five_hour": used(42.0, 130.0), "seven_day": used(91.0, 3000.0)}));
}

/// Where the topics' worktrees of that project are.
fn trees(w: &World, project: &str) -> PathBuf {
    w.folder().join(".herdr/worktrees").join(project)
}

/// The log of a session that started in that folder.
struct Log(PathBuf);

impl Log {
    fn of(w: &World, started_in: &Path, session: &str) -> Self {
        let cwd = started_in.to_string_lossy();
        let folder: String = cwd.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        let log = Log(w.folder().join(".claude/projects").join(folder).join(format!("{session}.jsonl")));
        log.adds(&format!("{}\n", json!({"type": "user", "cwd": cwd, "message": {"content": "a secret plan"}})));
        log
    }

    /// Of that topic of the project app.
    fn in_topic(w: &World, name: &str) -> Self {
        Log::of(w, &trees(w, "app").join(name), "s1")
    }

    fn adds(&self, text: &str) {
        fs::create_dir_all(self.0.parent().unwrap()).unwrap();
        OpenOptions::new().create(true).append(true).open(&self.0).unwrap().write_all(text.as_bytes()).unwrap();
    }

    /// Of a message: what was read again, sent, kept for later, and written.
    fn says_at(&self, at: &str, id: &str, [again, sent, kept, written]: [u64; 4]) -> &Self {
        let usage = json!({"cache_read_input_tokens": again, "input_tokens": sent,
            "cache_creation_input_tokens": kept, "output_tokens": written});
        let message = json!({"id": id, "content": "a secret plan", "usage": usage});
        self.adds(&format!("{}\n", json!({"type": "assistant", "timestamp": at, "message": message})));
        self
    }

    fn says(&self, id: &str, tokens: [u64; 4]) -> &Self {
        self.says_at(NOW, id, tokens)
    }

    /// Another session's log that belongs to this one.
    fn of_a_subagent(&self) -> Self {
        Log(self.0.with_extension("").join("subagents/agent-1.jsonl"))
    }
}

fn of_app(w: &World) -> Arc<Usage> {
    Arc::new(Usage::new(Tokens::new(&trees(w, "app"), true), Arc::clone(&w.shown)))
}

/// `heel usage --once`, in a pane of that size.
fn shows(w: &mut World, cols: i64, rows: i64) {
    shows_of(w, &of_app(w), cols, rows);
}

fn shows_of(w: &mut World, usage: &Usage, cols: i64, rows: i64) {
    usage.follow();
    usage.once();
    w.shows(usage, cols, rows);
}

/// `heel usage --chat`, without what it says of its pane.
fn chats(w: &mut World) {
    let usage = of_app(w);
    usage.once();
    w.out = usage.chat().join("\n");
}

/// How many rows end with a count of thousands or more.
fn counted(w: &World) -> usize {
    let count = |line: &&str| line.ends_with(['k', 'M']) && line.contains(' ');
    w.out.lines().map(str::trim_end).filter(count).count()
}

#[track_caller]
fn tokens(w: &World, topic: &str, count: &str) {
    assert!(w.row(topic).trim_end().ends_with(&format!(" {count}")), "{topic} isn't at {count}\n{}", w.out);
}

// --- The limits ---

#[test]
fn both_limits_show_with_their_age_and_reset() {
    let mut w = World::new();
    limits(&w, 4.0, json!({"five_hour": used(42.4, 130.0), "seven_day": used(91.0, 3000.0)}));
    shows(&mut w, 113, 22);
    w.in_order(&["updated 4m ago", "5 hours", "42%", "resets in 2h 10m", "week", "91%", "resets in 2d 2h"]);
}

#[test]
fn each_limit_is_one_row() {
    let mut w = World::new();
    both(&w);
    for (cols, all) in [(113, true), (60, false)] {
        shows(&mut w, cols, 22);
        w.row_ends("5 hours", "█  42%  resets in 2h 10m");
        if all {
            w.row_ends("week", "█  91%  resets in 2d 2h");
            assert_eq!(w.out.lines().filter(|line| line.contains("resets in") || line.trim_start().starts_with('█')).count(), 2);
        }
    }
}

#[test]
fn an_absent_limit_is_said_not_shown_as_zero() {
    let mut w = World::new();
    limits(&w, 1.0, json!({"seven_day": used(13.0, 60.0)}));
    shows(&mut w, 113, 22);
    w.in_order(&["5 hours", "not reported by Claude Code", "week", "13%"]);
    w.lacks(" 0%");
}

/// Nothing that was told makes a bar longer than its row, or begins anew in 1970.
#[test]
fn odd_numbers_stay_within_their_row() {
    let mut w = World::new();
    limits(&w, 1.0, json!({"five_hour": used(104.0, 60.0), "seven_day": {"used_percentage": 13, "resets_at": 0}}));
    shows(&mut w, 113, 22);
    w.in_order(&["5 hours", "100%  resets in 1h 00m", "week", " 13%"]);
    w.lacks("104");
    w.lacks("reset ");
}

#[test]
fn a_limit_past_its_reset_has_no_number() {
    let mut w = World::new();
    limits(&w, 90.0, json!({"five_hour": used(80.0, -30.0)}));
    shows(&mut w, 113, 22);
    w.in_order(&["updated 1h 30m ago", "5 hours", "ago, and no new number since"]);
    w.lacks("80%");
    w.lacks(" 0%");
}

#[test]
fn without_any_numbers_it_says_when_they_come() {
    let mut w = World::new();
    shows(&mut w, 113, 22);
    for text in ["waiting for the first numbers", "An API key has no plan limits", "none yet"] {
        w.has(text);
    }
    w.lacks("%");
}

#[test]
fn herdrs_bar_has_the_limits_instead() {
    let mut w = World::new();
    limits(&w, 1.0, json!({"five_hour": used(37.0, 149.0), "seven_day": used(91.0, 3000.0)}));
    assert_eq!(bar(), "🟢 5h ▰▰▰▰▱▱▱▱▱▱ 37% · 2h 29m left   🔴 week ▰▰▰▰▰▰▰▰▰▱ 91% · 2d 2h left");
    // A narrow window: short, so that the tabs keep their room.
    w.list("panes").push(json!({"pane_id": "p1", "tab_id": "t1", "rect": {"x": 0, "y": 0, "width": 90, "height": 40}}));
    w.state().sets.insert("HERDR_ACTIVE_PANE_ID", "p1".to_owned());
    assert_eq!(bar(), "🟢 37% 2h 29m   🔴 91% 2d 2h");
    let config = ".config/herdr/config.toml";
    w.write(config, "# command = \"~/.local/bin/heel bar\"\n");
    shows(&mut w, 113, 22);
    w.has("Claude limits");
    w.write(config, "tab_bar_right = [{ type = \"command\", command = \"~/.local/bin/heel bar\" }]\n");
    shows(&mut w, 113, 22);
    w.lacks("Claude limits");
    w.lacks("37%");
    w.has("tokens today");
    // An empty bar can't say why.
    fs::remove_file(w.folder().join("heel/state/limits.json")).unwrap();
    shows(&mut w, 113, 22);
    w.has("An API key has no plan limits");
    assert_eq!(bar(), "");
}

#[test]
fn hidden_it_looks_only_now_and_then() {
    let mut w = World::new();
    limits(&w, 0.0, json!({"five_hour": used(55.0, 130.0)}));
    let usage = of_app(&w);
    Arc::clone(&usage).start();
    w.passes(1);
    w.shown.set(false);
    limits(&w, 0.0, json!({"five_hour": used(66.0, 130.0)}));
    w.passes(590);
    w.shows(&*usage, 113, 22);
    w.has("55%");
    w.passes(20);
    w.shows(&*usage, 113, 22);
    w.has("66%");
    w.shown.set(true);
    limits(&w, 0.0, json!({"five_hour": used(77.0, 130.0)}));
    w.passes(60);
    w.shows(&*usage, 113, 22);
    w.has("77%");
}

// --- The tokens ---

#[test]
fn todays_tokens_are_counted_per_topic() {
    let mut w = World::new();
    Log::in_topic(&w, "feat-x").says("m1", [1_000_000, 10, 20_000, 5000]).says("m2", [2_000_000, 10, 0, 4980]);
    Log::in_topic(&w, "fix-y").says("m3", [0, 400, 0, 100]);
    shows(&mut w, 113, 22);
    tokens(&w, " x ", "3.0M");
    tokens(&w, " y ", "500");
    w.in_order(&[" x ", " y "]);
    w.lacks("secret");
}

#[test]
fn a_message_logged_in_parts_counts_once() {
    let mut w = World::new();
    let whole = [0, 1000, 0, 2000];
    Log::in_topic(&w, "feat-x").says("m1", [0, 1000, 0, 10]).says("m1", [0, 1000, 0, 500]).says("m1", whole);
    Log::of(&w, &trees(&w, "app").join("feat-x"), "resumed").says("m1", whole);
    shows(&mut w, 113, 22);
    tokens(&w, " x ", "3k");
}

#[test]
fn subagents_count_for_their_topic() {
    let mut w = World::new();
    Log::in_topic(&w, "feat-x").says("m1", [0, 1000, 0, 0]).of_a_subagent().says("m2", [0, 4000, 0, 0]);
    shows(&mut w, 113, 22);
    tokens(&w, " x ", "5k");
}

#[test]
fn other_days_and_broken_lines_do_not_count() {
    let mut w = World::new();
    let log = Log::in_topic(&w, "feat-x");
    log.says_at("2020-01-01T00:00:00.000Z", "m1", [0, 9000, 0, 0]);
    log.adds("{\"type\": \"assistant\", \"usage\"\n[\"usage\"]\n{\"type\":\"assistant\",\"message\":{\"usage\":null}}\n");
    log.says("m2", [0, 1000, 0, 0]);
    log.adds("{\"type\":\"assistant\",\"usage");
    shows(&mut w, 113, 22);
    tokens(&w, " x ", "1k");
}

#[test]
fn a_project_named_app_does_not_count_app_two() {
    let mut w = World::new();
    Log::in_topic(&w, "feat-x").says("m1", [0, 1000, 0, 0]);
    Log::of(&w, &trees(&w, "app-two").join("feat-x"), "s1").says("m2", [0, 2000, 0, 0]);
    // Claude Code gives these two one log folder: only the logs tell them apart.
    Log::of(&w, &trees(&w, "app-two").join("x"), "theirs").says("m3", [0, 4000, 0, 0]);
    Log::in_topic(&w, "two-x").says("m4", [0, 8000, 0, 0]);
    Log::of(&w, Path::new(&w.main()), "s1").says("m5", [0, 16_000, 0, 0]);
    shows(&mut w, 113, 22);
    tokens(&w, " x ", "1k");
    tokens(&w, "two-x", "8k");
    assert_eq!(counted(&w), 2, "{}", w.out);
}

#[test]
fn without_a_repository_the_folder_itself_counts() {
    let mut w = World::new();
    let desk = w.folder().join("desk");
    Log::of(&w, &desk, "s1").says("m1", [0, 1000, 0, 0]);
    Log::of(&w, &w.folder().join("desk-two"), "s1").says("m2", [0, 2000, 0, 0]);
    Log::of(&w, &desk.join("two"), "s1").says("m3", [0, 4000, 0, 0]);
    let usage = Usage::new(Tokens::new(&desk, false), Arc::clone(&w.shown));
    shows_of(&mut w, &usage, 113, 22);
    tokens(&w, "desk", "1k");
    assert_eq!(counted(&w), 1, "{}", w.out);
}

#[test]
fn a_small_pane_keeps_the_limits_and_adds_up_the_rest() {
    let mut w = World::new();
    both(&w);
    for n in 1..=9 {
        Log::in_topic(&w, &format!("feat-t{n}")).says(&format!("m{n}"), [0, n * 1000, 0, 0]);
    }
    shows(&mut w, 100, 11);
    w.in_order(&["42%", "91%", "tokens today", " t9 ", " t8 ", " t7 ", " t6 ", "5 others", "15k", "active"]);
    assert_eq!(w.out.lines().count(), 10);
    shows(&mut w, 100, 5);
    w.in_order(&["42%", "91%", "tokens today 45k"]);
    shows(&mut w, 100, 4);
    w.in_order(&["42%", "91%"]);
}

#[test]
fn two_topics_of_one_name_keep_their_type() {
    let mut w = World::new();
    Log::in_topic(&w, "feat-x").says("m1", [0, 2000, 0, 0]);
    Log::in_topic(&w, "fix-x").says("m2", [0, 1000, 0, 0]);
    Log::in_topic(&w, "web-coord").says("m3", [0, 500, 0, 0]);
    shows(&mut w, 113, 22);
    tokens(&w, "feat-x", "2k");
    tokens(&w, "fix-x", "1k");
    tokens(&w, "web-coord", "500");
}

/// A folder's name can't color the pane, or move in it.
#[test]
fn a_name_has_no_codes_for_the_terminal() {
    let of = |topic: &str| Total { topic: topic.to_owned(), again: 1.0, new: 0.0, last: 0.0 };
    let named = super::data::named(vec![of("feat-\x1b[2Jx\ny")]);
    assert!(!named[0].topic.contains(char::is_control), "{named:?}");
}

#[test]
fn the_legend_fits_a_narrow_pane() {
    let mut w = World::new();
    Log::in_topic(&w, "feat-x").says("m1", [0, 1000, 0, 0]);
    shows(&mut w, 56, 22);
    w.has("chat re-read (cheap)   █ new and written   ● active");
    shows(&mut w, 40, 22);
    w.has("██ re-read  █ new  ● active");
}

#[test]
fn the_chat_gets_the_same_as_a_list() {
    let mut w = World::new();
    limits(&w, 4.0, json!({"five_hour": used(42.4, 130.0)}));
    Log::in_topic(&w, "feat-x").says("m1", [1_000_000, 0, 0, 500_000]);
    chats(&mut w);
    w.in_order(&[
        "**Claude limits** · updated 4m ago",
        "- 5 hours: 42%, resets in 2h 10m",
        "- week: not reported by Claude Code",
    ]);
    w.in_order(&["- week", "**Tokens today**", "- x: 1.5M"]);
    fs::remove_file(w.folder().join("heel/state/limits.json")).unwrap();
    chats(&mut w);
    w.in_order(&["no numbers yet", "An API key has no plan limits"]);
    w.lacks("%");
}
