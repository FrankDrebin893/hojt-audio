#!/usr/bin/env bash
# Tests `scripts/check.sh edit-hook` (issue 512): a heredoc rewrite of a tracked file is refused with exit 2, every
# other command passes with exit 0. Uses a temporary git repository and the tool's JSON on stdin.
#
#   scripts/test-edit-hook.sh
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

if command -v shellcheck > /dev/null; then
    shellcheck "$root/scripts/test-edit-hook.sh"
else
    echo "shellcheck is not installed: skipped (CI runs it)"
fi

command -v jq > /dev/null || {
    echo "jq is not installed: skipped (the hook itself exits 0 without it)"
    exit 0
}

repo="$tmp/repo"
mkdir -p "$repo/src" "$tmp/scratch"
git -C "$repo" init -q
echo "x" > "$repo/src/lib.rs"
git -C "$repo" add src/lib.rs

# call <command>: runs the hook with that command as the tool call made in the repo; exit code in $code, stderr in $err
call() {
    local json
    json="$(jq -n --arg c "$1" --arg d "$repo" '{tool_name: "Bash", cwd: $d, tool_input: {command: $c}}')"
    code=0
    err="$(bash "$root/scripts/check.sh" edit-hook <<< "$json" 2>&1 > /dev/null)" || code=$?
}

expect() { # <exit code> <command> <label>
    call "$2"
    [[ "$code" == "$1" ]] || fail "$3: exit $code, not $1: $err"
}

nl=$'\n'
expect 2 "python3 - <<'PY'${nl}from pathlib import Path${nl}Path('src/lib.rs').write_text('y')${nl}PY" "python heredoc writing a tracked file"
[[ "$err" == *"Edit or Write"* ]] || fail "the refusal does not name Edit or Write: $err"
expect 2 "python3 <<'PY'${nl}open('src/lib.rs', 'w').write('y')${nl}PY" "python heredoc with open(w)"
expect 0 "python3 - <<'PY'${nl}open('$tmp/scratch/out.txt', 'w').write('y')${nl}PY" "python heredoc writing an untracked file"
expect 0 "python3 - <<'PY'${nl}print(open('src/lib.rs').read())${nl}PY" "python heredoc that only reads"
expect 2 "cat > src/lib.rs <<'E'${nl}y${nl}E" "cat > a tracked file"
expect 2 "cat >> src/lib.rs <<'E'${nl}y${nl}E" "cat >> a tracked file"
expect 2 "tee src/lib.rs <<'E'${nl}y${nl}E" "tee a tracked file"
expect 0 "cat > $tmp/scratch/x.txt <<'E'${nl}y${nl}E" "cat > an untracked file"
expect 0 "cat > src/new.rs <<'E'${nl}y${nl}E" "cat > an untracked file in the repo"
expect 0 "git commit -m \"\$(cat <<'E'${nl}message about src/lib.rs${nl}E${nl})\"" "git commit with a heredoc message"
expect 0 "git status" "another command"

code=0
bash "$root/scripts/check.sh" edit-hook < /dev/null || code=$?
[[ "$code" == 0 ]] || fail "empty stdin exits $code, not 0"

echo "scripts/test-edit-hook.sh: all good"
