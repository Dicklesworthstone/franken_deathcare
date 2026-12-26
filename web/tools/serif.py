"""Build web/media/fonts/serif-italic.woff2, the italic serif of the green headline words, from Source Serif 4.

The page uses this face only for `em.g`, the one green word of a headline, so it needs letters, digits and the
punctuation of a headline, not the 336 glyphs of the latin file: 130 KB becomes 76 KB on every first visit. The
subset keeps each kept glyph's outlines, its weight and optical-size variations, and the layout features a browser
applies by default (kerning, ligatures), so the words draw exactly as before.

Source Serif 4 reserves the font name 'Source' (OFL 1.1, clause 3), and a subset is a Modified Version, so the
subset is named FDC Serif. Its copyright, trademark and license records are kept, and the build ships the OFL
beside it. web/src/check.ts fails the build if a green word uses a character this subset lacks: add it to TEXT
and run this again.

Input: node_modules/@fontsource-variable/source-serif-4/files/source-serif-4-latin-opsz-italic.woff2 (5.2.9)
Output: media/fonts/serif-italic.woff2, and media/fonts/serif-italic.json with its characters and digest.

Run: uvx --from 'fonttools[woff]==4.69.1' --with 'brotli==1.2.1' python -I tools/serif.py
"""

import hashlib
import io
import json
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

WEB = Path(__file__).resolve().parent.parent
SOURCE = WEB / "node_modules/@fontsource-variable/source-serif-4/files/source-serif-4-latin-opsz-italic.woff2"
PIN = "96e6393209728ab93c334ae739af8a040cd2006c82e8614d6465a8084db88f89"
OUT = WEB / "media" / "fonts" / "serif-italic.woff2"
FAMILY = "FDC Serif"

# Every letter and digit, and the punctuation a headline word can carry.
TEXT = (
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
    "abcdefghijklmnopqrstuvwxyz"
    "0123456789"
    " \u00a0!&',-./:?\u2013\u2014\u2018\u2019\u201c\u201d"
)

# Copyright (0), trademark (7) and the license (13, 14) stay as they are; every other record is renamed, the
# named instances' PostScript names included.
KEPT = {0, 7, 13, 14}


def require(ok, message):
    if not ok:
        raise SystemExit(f"serif: {message}")


def main():
    raw = SOURCE.read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    require(digest == PIN, f"{SOURCE.name} is {digest}, not the pinned 5.2.9 file")
    font = TTFont(io.BytesIO(raw), recalcTimestamp=False)
    cmap = font.getBestCmap()
    missing = [c for c in TEXT if ord(c) not in cmap]
    require(not missing, f"the source has no glyph for {missing!r}")

    options = subset.Options()
    options.flavor = "woff2"
    options.name_IDs = ["*"]
    options.name_languages = ["*"]
    options.notdef_outline = True
    subsetter = subset.Subsetter(options)
    subsetter.populate(text=TEXT)
    subsetter.subset(font)

    for record in font["name"].names:
        if record.nameID not in KEPT:
            text = record.toUnicode()
            text = text.replace("Source Serif 4", FAMILY).replace("SourceSerif4", FAMILY.replace(" ", ""))
            record.string = text
    left = [
        (r.nameID, r.toUnicode())
        for r in font["name"].names
        if r.nameID not in KEPT and "Source" in r.toUnicode()
    ]
    require(not left, f"records still name the reserved font: {left}")

    out = io.BytesIO()
    font.flavor = "woff2"
    font.save(out)
    data = out.getvalue()
    kept = TTFont(io.BytesIO(data)).getBestCmap()
    require(all(ord(c) in kept for c in TEXT), "the subset lost a character it was asked to keep")

    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(data)
    OUT.with_suffix(".json").write_text(
        json.dumps({"text": TEXT, "sha256": hashlib.sha256(data).hexdigest(), "source_sha256": PIN}, ensure_ascii=False, indent=1) + "\n"
    )
    print(f"serif: {len(raw)} -> {len(data)} bytes, {len(kept)} characters, {OUT.relative_to(WEB)}")


if __name__ == "__main__":
    sys.exit(main())
