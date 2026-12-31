# shellcheck shell=bash
# Only for a wait-agent.sh that began before an update and still waits: it reads this file at each look, and without it would take
# a job as running for ever. All else about Claude Code is in the .rs files here. It can go with the next release.

# agent_shows_background_job: as shows_job in claude.rs, for the screen on stdin.
agent_shows_background_job() {
  awk '
    { screen = screen $0 "\n" }
    index($0, "──────────") == 1 { footer = ""; text = 0; next }
    { footer = footer $0 "\n" }
    /[^[:space:]]/ { text = 1 }
    END { printf "%s", text ? footer : screen }' |
    grep -E '(^ *|· |, )[0-9]+ (shell|monitor|MCP task|background)' >/dev/null
}
