#!/usr/bin/env bash
# Tests scripts/run-report.sh (issue 554): a passing and a failing command, and that scripts/wait-check.sh reads
# their logs as it reads a gate's.
#
#   scripts/test-run-report.sh
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

if command -v shellcheck > /dev/null; then
    shellcheck "$root/scripts/run-report.sh" "$root/scripts/test-run-report.sh"
else
    echo "shellcheck is not installed: skipped (CI runs it)"
fi

export WAIT_CHECK_POLL=1

code=0
bash "$root/scripts/run-report.sh" "$tmp/pass.log" bash -c 'echo table; echo to-stderr >&2' || code=$?
[[ "$code" == 0 ]] || fail "a passing command exits $code, not 0"
[[ "$(tail -n 1 "$tmp/pass.log")" == "CHECK DONE rc=0" ]] || fail "the last line of a pass is not CHECK DONE rc=0"
grep -q '^table$' "$tmp/pass.log" || fail "the output of the command is not in the log"
grep -q '^to-stderr$' "$tmp/pass.log" || fail "the error output of the command is not in the log"
code=0
bash "$root/scripts/wait-check.sh" "$tmp/pass.log" 3 > /dev/null || code=$?
[[ "$code" == 0 ]] || fail "wait-check.sh exits $code on a passing report, not 0"

code=0
bash "$root/scripts/run-report.sh" "$tmp/fail.log" bash -c 'echo broken; exit 7' || code=$?
[[ "$code" == 7 ]] || fail "a failing command exits $code, not its own 7"
[[ "$(tail -n 1 "$tmp/fail.log")" == "CHECK DONE rc=7" ]] || fail "the last line of a failure is not CHECK DONE rc=7"
code=0
bash "$root/scripts/wait-check.sh" "$tmp/fail.log" 3 > /dev/null || code=$?
[[ "$code" == 1 ]] || fail "wait-check.sh exits $code on a failing report, not 1"

code=0
bash "$root/scripts/run-report.sh" "$tmp/none.log" 2> /dev/null || code=$?
[[ "$code" == 64 ]] || fail "no command exits $code, not 64"

echo "scripts/test-run-report.sh: all good"
