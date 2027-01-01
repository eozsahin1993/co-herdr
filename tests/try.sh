#!/usr/bin/env bash
# All checks of a commit at GitHub before it's pushed: tests/try.sh [<commit> [<remote>]]. tools/src/at_github.rs says how.
cd "$(dirname "$0")/.." && exec tools/run.sh try "$@"
