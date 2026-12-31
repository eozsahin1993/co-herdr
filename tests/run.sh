#!/usr/bin/env bash
# Every check of this repo: tests/run.sh, or only tests/run.sh <name>... tools/src/checks.rs says what else there is.
cd "$(dirname "$0")/.." && exec tools/run.sh test "$@"
