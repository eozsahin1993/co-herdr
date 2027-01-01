#!/usr/bin/env bash
# get.sh of 0.4.0 goes by this file to see whether a Heel has the key for herdr, so it stays. `heel key` does it.
exec "$(dirname "${BASH_SOURCE[0]}")/heel" key "$@"
