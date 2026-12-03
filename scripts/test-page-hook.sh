#!/usr/bin/env bash
# Tests that `scripts/page-check.sh hook` judges the work tree named by the hook input's `cwd` (issue 541), on
# temporary repositories: a main checkout holding a changed plugins/ file, and a clean worktree beside it. The
# hook run from the main checkout's script with the worktree as `cwd` stays silent; with the dirty tree as `cwd`
# it asks for /page.
#
#   scripts/test-page-hook.sh
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

if command -v shellcheck > /dev/null; then
    shellcheck "$root/scripts/test-page-hook.sh"
else
    echo "shellcheck is not installed: skipped (CI runs it)"
fi

main="$tmp/main"
mkdir -p "$main/scripts" "$main/plugins/x" "$main/site"
cp "$root/scripts/page-check.sh" "$main/scripts/"
git -C "$main" init -q -b main
git -C "$main" config user.email t@example.com
git -C "$main" config user.name t
git -C "$main" config commit.gpgsign false
echo a > "$main/plugins/x/lib.rs"
git -C "$main" add -A
git -C "$main" commit -q -m base
git -C "$main" update-ref refs/remotes/origin/main HEAD
git -C "$main" worktree add -q -b work "$tmp/wt"

# The main checkout has a change the page may describe; the worktree has none
echo b >> "$main/plugins/x/lib.rs"

hook() { printf '{"cwd": "%s"}' "$1" | bash "$main/scripts/page-check.sh" hook; }

out="$(hook "$tmp/wt")"
[[ -z "$out" ]] || fail "the hook asked for /page in a clean worktree: $out"

out="$(hook "$main")"
[[ "$out" == *'"decision": "block"'* ]] || fail "the hook did not ask for /page in the changed tree: $out"

# A change in the worktree asks for it, whatever the main checkout holds
git -C "$main" checkout -q -- plugins/x/lib.rs
echo c >> "$tmp/wt/plugins/x/lib.rs"
out="$(hook "$tmp/wt")"
[[ "$out" == *'"decision": "block"'* ]] || fail "the hook did not ask for /page in the changed worktree: $out"
out="$(hook "$main")"
[[ -z "$out" ]] || fail "the hook asked for /page in a clean main checkout: $out"

echo "scripts/test-page-hook.sh: all good"
