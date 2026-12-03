#!/usr/bin/env bash
# Tests scripts/snapshot-diff.py (issue 551): in a scratch repository, a render changed in one 4 by 4 corner reports
# that box and 16 pixels, an unchanged one is not listed, and a new one is called new.
#
#   scripts/test-snapshot-diff.sh
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

if command -v shellcheck > /dev/null; then
    shellcheck "$root/scripts/test-snapshot-diff.sh"
else
    echo "shellcheck is not installed: skipped (CI runs it)"
fi

if ! python3 -c 'import PIL' 2> /dev/null; then
    echo "PIL is not installed: skipped"
    exit 0
fi

folder="$tmp/plugins/demo/tests/snapshots"
mkdir -p "$folder"
python3 -I - "$folder" << 'PY'
import sys
from PIL import Image
folder = sys.argv[1]
Image.new("RGBA", (40, 40), (10, 20, 30, 255)).save(f"{folder}/same.png")
Image.new("RGBA", (40, 40), (10, 20, 30, 255)).save(f"{folder}/moved.png")
PY
git -C "$tmp" init -q
git -C "$tmp" add -A
git -C "$tmp" -c user.email=t@example.com -c user.name=t commit -q -m base
python3 -I - "$folder" << 'PY'
import sys
from PIL import Image
folder = sys.argv[1]
image = Image.open(f"{folder}/moved.png")
for x in range(4):
    for y in range(4):
        image.putpixel((x, y), (200, 0, 0, 255))
image.save(f"{folder}/moved.png")
Image.new("RGBA", (8, 8), (1, 2, 3, 255)).save(f"{folder}/fresh.png")
PY

out="$(cd "$tmp" && python3 -I "$root/scripts/snapshot-diff.py" demo)"
[[ "$out" == *"moved.png"*"(0, 0, 4, 4)"*"16"* ]] || fail "the moved render is not reported with its box and count: $out"
[[ "$out" == *"fresh.png"*"new"* ]] || fail "the new render is not called new: $out"
[[ "$out" != *"same.png"* ]] || fail "an unchanged render is listed: $out"

echo "scripts/test-snapshot-diff.sh: all good"
