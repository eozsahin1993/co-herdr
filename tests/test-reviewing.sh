#!/usr/bin/env bash
# skills/coh-review/reviewing.sh
# shellcheck source=tests/lib.sh
source "$(dirname "$0")/lib.sh"

reviewing="$root/skills/coh-review/reviewing.sh"
# label: the one that the lead's pane has.
# self <status>: the lead in the pane w1.
self() { agent w1 feat-x "$1"; jq -c '{pane_id, cwd}' "$FAKE/agents" >"$FAKE/panes"; }
label() { jq -r '.tokens.stage // "none"' "$FAKE/agents"; }

a_lead_says_it_for_itself() {
  self working
  HERDR_PANE_ID=w1 passes "$reviewing" start
  has "reviewing, for 30 minutes at most"; has "$reviewing end"
  equals "$(label)" reviewing
  called "herdr pane report-metadata w1 --source co-herdr-review --token stage=reviewing --ttl-ms 1800000"
  HERDR_PANE_ID=w1 passes "$reviewing" end
  equals "$(label)" none
}

a_coordinator_says_it_for_its_lead() {
  agent w1 feat-x "done"
  HERDR_PANE_ID=w9 passes "$reviewing" start feat-x
  has "$reviewing end feat-x"
  equals "$(label)" reviewing
  HERDR_PANE_ID=w9 passes "$reviewing" end feat-x
  equals "$(label)" none
}

the_reports_own_labels_stay() {
  self working
  jq -c '.tokens = {working: "working · 5m"}' "$FAKE/agents" >"$T/agents"; mv "$T/agents" "$FAKE/agents"
  HERDR_PANE_ID=w1 passes "$reviewing" start
  equals "$(jq -c .tokens "$FAKE/agents")" '{"working":"working · 5m","stage":"reviewing"}'
  HERDR_PANE_ID=w1 passes "$reviewing" end
  equals "$(jq -c .tokens "$FAKE/agents")" '{"working":"working · 5m"}'
}

a_review_goes_on_where_it_cannot_be_shown() {
  passes "$reviewing" start; has "isn't a herdr pane"
  passes "$reviewing" start feat-gone; has "no agent named feat-gone"
  HERDR_PANE_ID=w8 passes "$reviewing" start; has "doesn't know this pane"
  self working; touch "$FAKE/no-labels"   # a herdr from before it had them
  HERDR_PANE_ID=w1 passes "$reviewing" start; has "didn't take the label"
}

it_says_how_it_is_used() {
  exits 2 "$reviewing"; exits 2 "$reviewing" stop; exits 2 "$reviewing" start feat-x more
  not_called herdr
}

# leads <status>: the lead of feat/x, in its worktree.
leads() { worktree feat/x; (cd "$path" && agent w1 feat-x "$1"); jq -c '{pane_id, cwd}' "$FAKE/agents" >"$FAKE/panes"; }
mark() { git config --get "branch.feat/x.$1" || echo none; }

the_reviewed_commit_is_kept() {
  leads working
  commit "$path"; local first; first=$(git rev-parse feat/x)
  HERDR_PANE_ID=w1 passes "$reviewing" start
  equals "$(mark coordReviewed)" none      # not before it's over
  commit "$path"                           # made meanwhile, so nobody has looked at it
  cd "$T" || exit 1                        # wherever the lead's shell is by now
  HERDR_PANE_ID=w1 passes "$reviewing" end
  cd "$repo" || exit 1
  equals "$(mark coordReviewed)" "$first"
  equals "$(mark coordReviewing)" none
  # The coordinator, for the lead.
  HERDR_PANE_ID=w9 passes "$reviewing" start feat-x; HERDR_PANE_ID=w9 passes "$reviewing" end feat-x
  equals "$(mark coordReviewed)" "$(git rev-parse feat/x)"
}

a_coordinator_has_only_seen_what_was_pushed() {
  leads "done"
  commit "$path"; git -C "$path" push -q origin feat/x; local pushed; pushed=$(git rev-parse feat/x)
  commit "$path"
  HERDR_PANE_ID=w9 passes "$reviewing" start feat-x; HERDR_PANE_ID=w9 passes "$reviewing" end feat-x
  equals "$(mark coordReviewed)" "$pushed"
  HERDR_PANE_ID=w1 passes "$reviewing" start; HERDR_PANE_ID=w1 passes "$reviewing" end   # the lead's reviewer has it all
  equals "$(mark coordReviewed)" "$(git rev-parse feat/x)"
}

without_a_start_nothing_counts_as_reviewed() {
  leads working; commit "$path"
  HERDR_PANE_ID=w1 passes "$reviewing" end
  equals "$(mark coordReviewed)" none
}

with_review_none_it_stays_the_users() {
  leads "done"; commit "$path"
  "$root/skills/coh-settings/settings.sh" --project app set Review none >/dev/null
  passes "$reviewing" start feat-x; equals "$(label)" reviewing
  passes "$reviewing" end feat-x
  equals "$(mark coordReviewed)" none; equals "$(mark coordReviewing)" none
}

the_commit_is_kept_without_labels_too() {
  leads working; commit "$path"; touch "$FAKE/no-labels"
  HERDR_PANE_ID=w1 passes "$reviewing" start; HERDR_PANE_ID=w1 passes "$reviewing" end
  equals "$(mark coordReviewed)" "$(git rev-parse feat/x)"
}

check a_lead_says_it_for_itself
check a_coordinator_says_it_for_its_lead
check the_reports_own_labels_stay
check a_review_goes_on_where_it_cannot_be_shown
check the_reviewed_commit_is_kept
check a_coordinator_has_only_seen_what_was_pushed
check without_a_start_nothing_counts_as_reviewed
check with_review_none_it_stays_the_users
check the_commit_is_kept_without_labels_too
check it_says_how_it_is_used
finish
