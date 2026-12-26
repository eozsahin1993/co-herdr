# shellcheck shell=bash
# Sourced by wait-agent.sh, quiet.sh and the coh-cleanup skill's sweep.sh, so all
# three agree on what a running background job looks like.

# shows_background_job: whether the Claude Code screen on stdin shows a
# background job still running: an agent can be idle while its long job runs.
# Only what's below the input box counts, as in
# "auto mode on · 1 shell · ↓ to manage", with or without empty lines before it.
# The same words higher up may be a test, a diff, or an earlier turn's "done"
# line, long out of date. In doubt it says yes, as a missed job can get its
# worktree removed: with nothing below an input box, the whole screen counts.
shows_background_job() {
  awk '
    { screen = screen $0 "\n" }
    index($0, "──────────") == 1 { footer = ""; text = 0; next }
    { footer = footer $0 "\n" }
    /[^[:space:]]/ { text = 1 }
    END { printf "%s", text ? footer : screen }' |
    grep -E '(^ *|· |, )[0-9]+ (shell|monitor|MCP task|background)' >/dev/null
}
