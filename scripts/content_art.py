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

# Dry stalks grown flush into the rock. Their ribs run upright, unlike any slab.
REED = """
ktbcktbrktbcktbr
ktbcktbrktbcktbr
ktbckttrktbckttr
kttcktbrkttcktbr
ktbcktbrktbcktbr
krrrkrrrkrrrkrrr
kaaakaaakaaakaaa
ktbcktbrktbcktbr
ktbcktbrktbcktbr
ktbcktbrktbcktbr
kttckttrkttckttr
ktbcktbrktbcktbr
krrrkrrrkrrrkrrr
kaaakaaakaaakaaa
ktbcktbrktbcktbr
ktbcktbrktbcktbr
"""

# A worn stone block with one deep, tapering groove to press fibre into.
HEEL = """
llllllllllllllll
lmmmmmmmmmmmmmms
lmmmmmmmmmmmmmms
lmmkkkkkkkkkkmms
lmmkddddddddkmms
lmmskddddddksmms
lmmskddddddksmms
lmmmskddddksmmms
lmmmskddddksmmms
lmmmmskddksmmmms
lmmmmskddksmmmms
lmmmmmskksmmmmms
lmmmmmmssmmmmmms
lmmmmmmmmmmmmmms
lmmmmmmmmmmmmmms
ssssssssssssssss
"""

# A few loose knots of fibre, tied to nothing but themselves.
ROUGH_SCREEN = """
kkkkkkkkkkkkkkkk
kttbttttttbttttk
ktkkktkkkktkkktk
ktkkktkkkkttkktk
kbkkttkkkkktkkbk
kttttttttttttttk
ktkkktkkkktkkktk
ktkkktkkkktkkktk
kttkktkkkttkkktk
kktkktkkktkkkttk
kttttbttttttbttk
ktkkktkkkktkkktk
ktkkkttkkktkkktk
kbkkkktkkktkkkbk
kttttttbtttttttk
kkkkkkkkkkkkkkkk
"""

# An even, close weave in a clay frame.
SCREEN = """
kkkkkkkkkkkkkkkk
kccccccccccccrrk
kcktktktktktktrk
kctbtbtbtbtbtkrk
kcktktktktktktrk
kctbtbtbtbtbtkrk
kcktktktktktktrk
kctbtbtbtbtbtkrk
kcktktktktktktrk
kctbtbtbtbtbtkrk
kcktktktktktktrk
kctbtbtbtbtbtkrk
kcktktktktktktrk
kctbtbtbtbtbtkrk
krrrrrrrrrrrrrrk
kkkkkkkkkkkkkkkk
"""

# One long curl, pulled loose.
FIBRE = """
................
.........kkkk...
.......kkbbbtk..
......kbbtkkbtk.
.....kbtkk.kbtk.
....kbtk...kbtk.
....kbtk..kbtk..
...kbtk.kkbtk...
...kbtkkbbtk....
...kbbbbttk.....
...kttttkk......
..kbtkkk........
..kbtk..........
.kbtk...........
.kkk............
................
"""

# A small heap of sharp grains.
GRIT = """
................
................
................
................
.......kk.......
......kltk......
....kkklmkk.....
...kltkmmklk....
...klmmkkltmk...
..kkkmkltkmmkk..
.kltmkkllmkkltk.
.klmmmklmmmklmk.
.kmmmkkkmmkkmmk.
..kkk...kk..kk..
................
................
"""

# Fibre pressed hard and bound twice, thick at the back and thin at the edge.
WEDGE = """
................
................
..kkkkk.........
.kbbtttkk.......
.kbcrtttckk.....
.ktcrtttcrtkk...
.ktcrtttcrtttkk.
.ktcrtttcrttttk.
.ktcrtttcrttkk..
.kccrtttcrkk....
.kccrttckk......
..kkkkkk........
................
................
................
................
"""

SPRITES = {"block/reed": REED, "block/heel": HEEL, "block/rough_screen": ROUGH_SCREEN, "block/screen": SCREEN,
           "item/fibre": FIBRE, "item/grit": GRIT, "item/wedge": WEDGE, "item/nap": NAP}


def render() -> dict[str, bytes]:
    light = Canvas(16, 16)
    # Repeated across, so that the dust of a broken light has no holes.
    for x in range(0, 16, 4):
        light.sprite(x, 0, LIGHT_SIDE)
        light.sprite(x, 8, LIGHT_TOP)
        light.sprite(x, 12, LIGHT_BASE)
    drawn = {"block/light.png": light.png()}
    for name, sprite in SPRITES.items():
        canvas = Canvas(16, 16)
        canvas.sprite(0, 0, sprite)
        drawn[f"{name}.png"] = canvas.png()
    return drawn


if __name__ == "__main__":
    root = Path(__file__).resolve().parent.parent
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else root / "mods/underforge/assets/underforge/textures"
    for name, data in render().items():
        (out / name).parent.mkdir(parents=True, exist_ok=True)
        (out / name).write_bytes(data)
        print(f"{len(data):6} {name}")
