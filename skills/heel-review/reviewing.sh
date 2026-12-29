#!/usr/bin/env bash
# Only for sessions that started before review.sh was there, and still run this around a review. Nobody
# has to say any more that one runs: the reviewer reads the change with review.sh, and that says it.
here=$(cd -P "$(dirname "${BASH_SOURCE[0]}")" && pwd)
if [[ ${1:-} == end ]]; then echo "This does nothing any more: review.sh, which the reviewer runs, keeps what was reviewed."; exit 0; fi
echo "This does nothing any more. Tell the reviewer to read the change with this, which also shows it in the report and keeps the commit:"
echo "  a lead's reviewer: $here/review.sh diff <branch>"
echo "  the coordinator's final check: $here/review.sh check <branch>. Without it, may-merge.sh says no"
