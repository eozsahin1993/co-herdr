#!/usr/bin/env bash
# The quick checks of a commit before it's pushed: tests/before-push.sh [<commit> [<since>]]. With --install, git runs them before
# each push of Claude's. tools/src/before_push.rs says how.
cd "$(dirname "$0")/.." && exec tools/run.sh before-push "$@"
