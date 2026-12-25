#!/usr/bin/env python3
"""Draws the textures of Underforge's blocks and items. Python standard library only.

Every pixel comes from this file, so it is the origin of the textures. Style rules:
docs/design/visual-identity.md. Usage: python scripts/content_art.py [output folder]
"""
from __future__ import annotations

import sys
from pathlib import Path

from art_samples import Canvas

# One face of the light: a lit wick in a bound fibre cup. The model shows 4 by 8 pixels of it.
LIGHT_SIDE = """
kyyk
yyoo
yooo
ooaa
kaak
kcrk
ccrr
kkkk
"""

LIGHT_TOP = """
kyyk
yyoo
yooa
koak
"""

LIGHT_BASE = """
kcck
ccrr
ccrr
krrk
"""

# A soft pad of raised threads, still on the backing it was pulled from.
NAP = """
................
......kk..k.....
....kkbbkkbk....
...kbbtbbbtbk...
..kbtbbtbbbbtk..
..kbbbbbbtbbbk..
.kbtbbtbbbbtbbk.
.kbbbbbbbtbbbtk.
.kttbbtbbbbbttk.
..kttbbbbtbttk..
..kctttttttcck..
...kcctcctccrk..
....kkcccrrkk...
......kkkkk.....
................
................
"""


def render() -> dict[str, bytes]:
    light, nap = Canvas(16, 16), Canvas(16, 16)
    # Repeated across, so that the dust of a broken light has no holes.
    for x in range(0, 16, 4):
        light.sprite(x, 0, LIGHT_SIDE)
        light.sprite(x, 8, LIGHT_TOP)
        light.sprite(x, 12, LIGHT_BASE)
    nap.sprite(0, 0, NAP)
    return {"block/light.png": light.png(), "item/nap.png": nap.png()}


if __name__ == "__main__":
    root = Path(__file__).resolve().parent.parent
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else root / "mods/underforge/assets/underforge/textures"
    for name, data in render().items():
        (out / name).parent.mkdir(parents=True, exist_ok=True)
        (out / name).write_bytes(data)
        print(f"{len(data):6} {name}")
