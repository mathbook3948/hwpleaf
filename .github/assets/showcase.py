#!/usr/bin/env python3
"""Remake the README example: ParaHead.hwpx, its first-page picture, and its Markdown.

Run from the repository root:

    python3 .github/assets/showcase.py

ParaHead.hwpx is a test file of hwpxlib, taken unchanged from
https://github.com/neolord0/hwpxlib (testFile/tool/textextractor/, commit
5c41a49b6af6) under the Apache License 2.0.

The script writes showcase.png, which is the first-page preview that Hancom
Office stored inside the file as Preview/PrvImage.png, so the picture is
Hancom's own rendering of the page. It then prints the Markdown that the
`to_markdown` example gives for the document, without changes. Both READMEs
must hold that Markdown in their example cell, which `mise run check` checks,
so paste it in when it changes.
"""

import pathlib
import subprocess
import sys
import zipfile

ASSETS = pathlib.Path(__file__).resolve().parent
ROOT = ASSETS.parent.parent
HWPX = ROOT / "crates/hwpleaf/tests/corpus/hwpxlib/tool/textextractor/ParaHead.hwpx"
PNG = ASSETS / "showcase.png"
PREVIEW = "Preview/PrvImage.png"


def picture():
    with zipfile.ZipFile(HWPX) as package:
        PNG.write_bytes(package.read(PREVIEW))


def markdown():
    return subprocess.run(
        ["cargo", "run", "--quiet", "--release", "--package", "hwpleaf", "--example", "to_markdown", "--", str(HWPX)],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout


def main():
    picture()
    sys.stdout.write(markdown())


if __name__ == "__main__":
    main()
