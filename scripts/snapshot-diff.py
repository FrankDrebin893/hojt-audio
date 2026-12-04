#!/usr/bin/env python3
"""Where a changed snapshot render differs from the one on HEAD (issue 551).

    python3 -I scripts/snapshot-diff.py <plugin> [<ref>]

For each PNG under plugins/<plugin>/tests/snapshots that differs from <ref> (default HEAD) in the working tree, prints its
path, the bounding box of the differing pixels, their count and the share of the image they cover. A render that is new
is said to be new, and one whose size changed is said to have changed size. It only reports: it exits 0 whatever it
finds, so the builder and the reviewer judge "differs elsewhere"; it exits 1 only when it cannot run (no PIL, no git).
"""
import io
import subprocess
import sys

try:
    from PIL import Image, ImageChops
except ImportError:
    print("snapshot-diff.py: PIL is not installed", file=sys.stderr)
    sys.exit(1)


def git(*args, binary=False):
    done = subprocess.run(["git", *args], capture_output=True, check=False)
    if done.returncode != 0:
        return None
    return done.stdout if binary else done.stdout.decode()


def main():
    if len(sys.argv) < 2:
        print("usage: snapshot-diff.py <plugin> [<ref>]", file=sys.stderr)
        return 1
    plugin = sys.argv[1]
    ref = sys.argv[2] if len(sys.argv) > 2 else "HEAD"
    root = git("rev-parse", "--show-toplevel")
    if root is None:
        print("snapshot-diff.py: not in a git checkout", file=sys.stderr)
        return 1
    root = root.strip()
    folder = f"plugins/{plugin}/tests/snapshots"
    changed = git("diff", "--name-only", ref, "--", folder) or ""
    untracked = git("ls-files", "--others", "--exclude-standard", "--", folder) or ""
    paths = sorted({p for p in (changed + untracked).splitlines() if p.endswith(".png")})
    if not paths:
        print(f"no changed render under {folder}")
        return 0
    print("path\tbox (left, top, right, bottom)\tpixels\tshare")
    for path in paths:
        old = git("show", f"{ref}:{path}", binary=True)
        try:
            new_image = Image.open(f"{root}/{path}").convert("RGBA")
        except OSError:
            print(f"{path}\tdeleted")
            continue
        if old is None:
            print(f"{path}\tnew")
            continue
        old_image = Image.open(io.BytesIO(old)).convert("RGBA")
        if old_image.size != new_image.size:
            print(f"{path}\tsize changed {old_image.size} to {new_image.size}")
            continue
        # The largest difference of any of the four channels (getbbox of an RGBA image reads only alpha)
        red, green, blue, alpha = ImageChops.difference(old_image, new_image).split()
        largest = ImageChops.lighter(ImageChops.lighter(red, green), ImageChops.lighter(blue, alpha))
        mask = largest.point(lambda value: 255 if value else 0)
        box = mask.getbbox()
        if box is None:
            print(f"{path}\tidentical pixels")
            continue
        count = mask.histogram()[255]
        share = 100.0 * count / (new_image.width * new_image.height)
        print(f"{path}\t{box}\t{count}\t{share:.2f}%")
    return 0


sys.exit(main())
