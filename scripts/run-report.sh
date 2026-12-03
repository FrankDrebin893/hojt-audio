#!/usr/bin/env bash
# Runs a command that takes minutes (an ignored report: `eq_report`, `fingerprint_report`, ...) with its whole
# output in a log that `scripts/wait-check.sh` waits for (issue 554). Start it in the background:
#
#   scripts/run-report.sh <log> <command...>
#   scripts/wait-check.sh <log>
#
# The log ends with `CHECK DONE rc=<exit code of the command>`, the line wait-check.sh waits for, so a report is
# waited on like a gate and never with `sleep`. Exits with the command's own code (2 and 3 are wait-check's, so a
# usage error here is 64).
set -uo pipefail

if [[ $# -lt 2 ]]; then
    echo "usage: scripts/run-report.sh <log> <command...>" >&2
    exit 64
fi

log="$1"
shift

"$@" > "$log" 2>&1
rc=$?
echo "CHECK DONE rc=$rc" >> "$log"
exit "$rc"
