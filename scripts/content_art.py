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
kkkkkkkkkkkkkkkk
kttttttttttttttk
ktllllllllllllmk
ktlkkkkkkkkkklmk
ktlkddddddddklmk
ktlmkddddddkmlmk
ktlmkddddddkmlmk
ktllmkddddkmllmk
ktllmkddddkmllmk
ktlllmkddkmlllmk
ktlllmkddkmlllmk
ktllllmkkmllllmk
ktlllllmmlllllmk
ktllllllllllllmk
ktmmmmmmmmmmmmmk
kkkkkkkkkkkkkkkk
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

# A mat of bound stalks. Pale nap stands on it in rows, and a rolled lip below keeps it from falling.
BED = """
kkkkkkkkkkkkkkkk
krcrrrcrrcrrrcrk
kkkkkkkkkkkkkkkk
kbbkkbbbkkbbkkbk
kbtbkbttbkbtbkbk
kttckttckkttckck
krckkrckrrkckrrk
kkbbkkkbbbkkbbkk
kbttbkbbttbkbttk
kttcckttcckkttck
krrckkrrckrrkrrk
kkkkkkkkkkkkkkkk
kbtbtkbtbtkbtbtk
kttcckttcckttcck
kccrrkccrrkccrrk
kkkkkkkkkkkkkkkk
"""

# A clay table with a woven pad to work on. Four pegs hold the pad, and a comb lies in its rail.
BENCH_TOP = """
kkkkkkkkkkkkkkkk
kcccccccccccccrk
kckkkkkkkkkkkkrk
kckbtbtbtbtbbkrk
kckttkttkttktkrk
kckbtbtbtbtbtkrk
kcktkttkttkttkrk
kckbtbtbtbtbtkrk
kckttkttkttktkrk
kckbtbtbtbtbtkrk
kckkkkkkkkkkkkrk
kclllllllllllcrk
kclmkmkmkmkmlcrk
kcckckckckckccrk
krrrrrrrrrrrrrrk
kkkkkkkkkkkkkkkk
"""

# The upper five rows are the edge of the table, the rest are its legs.
BENCH_SIDE = """
kkkkkkkkkkkkkkkk
kcccccccccccccck
kcckbbkcckbbkcck
krrkttkrrkttkrrk
kkkkkkkkkkkkkkkk
kcrkcccccccckcrk
kcrkrrrrrrrrkcrk
kcrkkkkkkkkkkcrk
kbtkkkkkkkkkkbtk
kttkkkkkkkkkkttk
kcrkkkkkkkkkkcrk
kcrkkkkkkkkkkcrk
kcrkcccccccckcrk
kcrkrrrrrrrrkcrk
kcrkkkkkkkkkkcrk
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

# A plate on a hinge, with three square lamps that count rows.
TREADLE_TOP = """
kkkkkkkkkkkkkkkk
kcccccccccccccrk
kcttttttttttttrk
kckkkkkkkkkkkkrk
kctcctcctcctccrk
kctcctcctcctccrk
kctcctcctcctccrk
kctcctcctcctccrk
kckkkkkkkkkkkkrk
kcssssssssssssrk
kcskkkskkkskkksk
kcskokskokskoksk
kcskkkskkkskkksk
kcssssssssssssrk
krrrrrrrrrrrrrrk
kkkkkkkkkkkkkkkk
"""

TREADLE_SIDE = """
kkkkkkkkkkkkkkkk
kcccccccccccccrk
kkkkkkkkkkkkkkkk
kmmkssssssssksmk
kmskssssssssksmk
kkkkkkkkkkkkkkkk
"""

# A square iron-hard edge on a short bound handle.
SHOE = """
................
..kkkkkkkk......
..kllllllmk.....
..kltttttmk.....
..kltkkktmk.....
..kltkoktmk.....
..kltkkktmk.....
..kltttttmkk....
..kmmmmmmskck...
..kkkkkkkkcccrk.
.........kccrrk.
..........krrkck
...........kkccr
............kcrk
.............kk.
................
"""

# A knotted loop with round beads that hold the beat.
CORD = """
................
.....kkkkk......
...kkttbttkk....
..kttkkkkkttk...
..ktk.....ktkk..
.ktk......kwwuk.
.ktk......kwuuk.
.kttk.....kuiik.
..ktk....kkkkk..
..kttk..kttk....
...kttkkttk.....
....kbtttk......
....kttktbkk....
...ktbk.kwuk....
...kkk..kuik....
.........kk.....
"""

# An iron plate that hugs the rock, and in its middle the square end of the bar that the beat strikes. The top two rows
# are the bar's long side.
CATCH = """
kttlkttlkaaokkkk
kllmkllmkaaakkkk
..kkkkkkkkkkkk..
..kllllllllllk..
..klcmmmmmmcsk..
..klmkkkkkkmsk..
..klmktttlkmsk..
..klmktoolkmsk..
..klmktoalkmsk..
..klmklllskmsk..
..klmkkkkkkmsk..
..klcmmmmmmcsk..
..kssssssssssk..
..kkkkkkkkkkkk..
................
................
"""

# A square bar in short lengths, each held to the next by a clay band.
TIE = """
ttkcckttttkccktt
llkcrklaalkcrkll
mmkcrkmaamkcrkmm
sskrrksssskrrkss
kkkkkkkkkkkkkkkk
kkkkkkkkkkkkkkkk
ttkcckttttkccktt
llkcrklaalkcrkll
mmkcrkmaamkcrkmm
sskrrksssskrrkss
kkkkkkkkkkkkkkkk
kkkkkkkkkkkkkkkk
ttkcckttttkccktt
llkcrklaalkcrkll
mmkcrkmaamkcrkmm
sskrrksssskrrkss
"""

# A flat spring wound in right angles inside a frame. Its inner end is the only lit part.
COIL = """
kkkkkkkkkkkkkkkk
kccccccccccccrrk
kckkkkkkkkkkkkrk
kcktttttttttlkrk
kcktkkkkkkkklkrk
kcktktttttlklkrk
kcktktkkkklklkrk
kcktktkoyklklkrk
kcktktkooklklkrk
kcktktklkklklkrk
kcktktkllllklkrk
kcktklkkkkkklkrk
kcktklllllllmkrk
kckkkkkkkkkkkkrk
krrrrrrrrrrrrrrk
kkkkkkkkkkkkkkkk
"""

SPRITES = {"block/reed": REED, "block/heel": HEEL, "block/rough_screen": ROUGH_SCREEN, "block/screen": SCREEN,
           "block/catch": CATCH, "block/tie": TIE, "block/coil": COIL,
           "block/bed": BED, "block/bench_top": BENCH_TOP, "block/bench_side": BENCH_SIDE,
           "item/shoe": SHOE, "item/cord": CORD, "item/fibre": FIBRE, "item/grit": GRIT, "item/wedge": WEDGE, "item/nap": NAP}

# Rock: for each column how far its slabs are pushed up, the rows of the gaps between slabs, and the colours of a
# slab from its upper edge down; the last but one goes on as far as the slab does, the last is its shaded lower edge.
# The deeper the layer, the tighter the bend and the darker the rock.
ROCK = {
    "loose_leaf": ("0000001111112222", (2, 8, 12), "tlm"),
    "bowed_leaf": ("0011223333221100", (4, 12), "llllms"),
    "folded_leaf": ("0123456776543210", (1, 6, 12), "lms"),
    "folded_band": ("0123456776543210", (1, 6, 12), "lms"),
    "footing": ("0000000000000000", (0, 8), "lms"),
}


def rock(name: str) -> Canvas:
    """One face of a rock block. The gaps go round from bottom to top, so that faces join."""
    canvas = Canvas(16, 16)
    shifts, gaps, (*lit, body, shade) = ROCK[name]
    for x, shift in enumerate(shifts):
        for y in range(16):
            row = (y + int(shift)) % 16
            above = min((row - gap) % 16 for gap in gaps)
            below = min((gap - row) % 16 for gap in gaps)
            colour = "k" if not above else shade if below == 1 else (*lit, body)[min(above - 1, len(lit))]
            if name == "folded_band" and 6 < row < 12:  # the pale fold between two dark ones
                colour = "tbbtl"[row - 7]
            canvas.rect(x, y, 1, 1, colour)
    if name == "footing":  # two courses held by wedges: the only rock that somebody has worked
        for x, y in ((3, 1), (11, 9)):
            canvas.rect(x, y, 1, 7, "k")
            canvas.rect(x + 1, y, 2, 4, "c")
            canvas.rect(x + 1, y + 4, 2, 1, "r")
    return canvas


def seam(look: str) -> Canvas:
    """Rock under pressure: bowed leaf with a pair of grooves. The lip across it rises, then slips."""
    canvas = rock("bowed_leaf")
    # A step lighter than the leaf around it, because the face of a bay is often in shade.
    canvas.rows = [[{"m": "l", "s": "m"}.get(colour, colour) for colour in row] for row in canvas.rows]
    for x in (4, 11):
        canvas.rect(x - 1, 0, 1, 16, "m")
        canvas.rect(x, 0, 1, 16, "k")
        canvas.rect(x + 1, 0, 1, 16, "t")
    for x in range(0, 16, 4):
        if look == "raised":
            y = 6
        elif look == "jammed":  # broken into four, each piece at another height
            y = (4, 7, 5, 8)[x // 4]
        else:
            break
        canvas.rect(x, y, 4, 2, "b")
        canvas.rect(x, y + 2, 4, 1, "t")
        canvas.rect(x, y + 3, 4, 1, "s")
        canvas.rect(x, y + 4, 4, 1, "k")
        if look == "jammed":
            canvas.rect(x, y, 1, 5, "k")
    return canvas


def anchor() -> Canvas:
    """Loose rock with a square socket between four corner marks."""
    canvas = rock("loose_leaf")
    canvas.rect(5, 5, 6, 6, "k")
    canvas.rect(6, 6, 4, 4, "d")
    for x, y, dx, dy in ((2, 2, 0, 0), (11, 2, 2, 0), (2, 13, 0, -2), (11, 13, 2, -2)):
        canvas.rect(x, min(y, y + dy), 3, 3, "k")
        canvas.rect(x, y, 3, 1, "b")
        canvas.rect(x + dx, y + dy, 1, 3, "b")
    return canvas


def brace() -> Canvas:
    """The same rock with a bound prop wedged into the socket."""
    canvas = rock("loose_leaf")
    canvas.rect(4, 0, 8, 16, "k")
    canvas.rect(5, 0, 4, 16, "c")
    canvas.rect(9, 0, 2, 16, "r")
    for y in (2, 11):
        canvas.rect(3, y, 10, 4, "k")
        canvas.rect(4, y + 1, 8, 1, "b")
        canvas.rect(4, y + 2, 8, 1, "t")
    return canvas


def fluid_face(kind: str, fluid: str) -> Canvas:
    """A stamped drop for dew or twin salt bars for brine, visible on every face."""
    face = Canvas(16, 16, "k")
    if kind == "pipe":
        # A six-pixel bore. The middle six columns also form the open ends.
        for y, colour in enumerate("ltmdss", 5):
            face.rect(0, y, 16, 1, colour)
        for x in (1, 12):
            face.rect(x, 5, 3, 6, "k")
            face.rect(x + 1, 5, 1, 6, "c")
            face.rect(x + 1, 9, 1, 2, "r")
        face.rect(5, 5, 6, 6, "k")
        face.sprite(6, 6, ".ww.\nwuui\nwuui\n.ii." if fluid == "dew" else "yyyy\noooo\nkkkk\noooo")
        # Repeat above and below so that breaking a pipe gives coloured dust.
        face.rows[:5] = [row[:] for row in face.rows[6:11]]
        face.rows[11:] = [row[:] for row in face.rows[5:10]]
        return face
    face.plate(0, 0, 16, 16)
    if kind == "tank":
        # The dark inset is a stamp, not a fill indicator.
        face.rect(3, 2, 10, 12, "k")
        face.rect(4, 3, 8, 10, "d")
        for y in (2, 12):
            face.rect(1, y, 14, 2, "r")
            face.rect(1, y, 14, 1, "c")
            for x in (2, 12):
                face.rect(x, y, 2, 1, "t")
        for y in (5, 7, 9):
            face.rect(4, y, 1, 1, "l")
    else:
        # Paired piston rods under a broad pressure head with a bolted foot.
        for x in (2, 11):
            face.rect(x, 2, 3, 12, "k")
            face.rect(x + 1, 3, 1, 9, "t")
            face.rect(x, 9, 3, 4, "r")
            face.rect(x, 9, 2, 3, "c")
        face.rect(1, 2, 14, 3, "k")
        face.rect(2, 2, 12, 1, "t")
        face.rect(2, 3, 12, 1, "m")
        face.rect(5, 5, 6, 7, "k")
        face.rect(3, 12, 10, 1, "l")
        face.rect(3, 13, 10, 1, "m")
    face.sprite(6, 5, ".ww.\n.uu.\nwuui\nwuui\nuuui\n.ii." if fluid == "dew"
                else "yyyy\noooo\naaaa\n....\nyyyy\noooo")
    return face


def beater(face: str) -> Canvas:
    """A clay frame around stone. Square lamps mark the sides that take beats."""
    canvas = Canvas(16, 16, "k")
    canvas.rect(1, 1, 14, 14, "c")
    canvas.rect(14, 2, 1, 13, "r")
    canvas.rect(2, 14, 13, 1, "r")
    canvas.rect(3, 3, 10, 10, "k")
    if face == "front":  # the shoe hangs on its beam over the bed
        canvas.rect(4, 4, 8, 8, "d")
        canvas.rect(7, 4, 2, 4, "l")
        canvas.rect(5, 7, 6, 2, "t")
        canvas.rect(5, 6, 6, 1, "b")
        canvas.rect(4, 11, 8, 1, "m")
    elif face == "side":
        canvas.rect(4, 4, 8, 8, "m")
        canvas.rect(4, 4, 8, 1, "l")
        canvas.rect(4, 11, 8, 1, "s")
        canvas.rect(6, 6, 4, 4, "k")
        canvas.rect(7, 7, 2, 2, "o")
    elif face == "top":  # a wide mouth
        canvas.rect(4, 4, 8, 8, "s")
        canvas.rect(5, 5, 6, 6, "d")
    else:  # a narrow way out
        canvas.rect(4, 4, 8, 8, "m")
        canvas.rect(6, 4, 4, 8, "k")
        canvas.rect(7, 5, 2, 6, "d")
    return canvas


def render() -> dict[str, bytes]:
    light = Canvas(16, 16)
    # Repeated across, so that the dust of a broken light has no holes.
    for x in range(0, 16, 4):
        light.sprite(x, 0, LIGHT_SIDE)
        light.sprite(x, 8, LIGHT_TOP)
        light.sprite(x, 12, LIGHT_BASE)
    drawn = {"block/light.png": light.png()}
    for fluid in ("dew", "brine"):
        for kind in ("tank", "pipe", "pump"):
            drawn[f"block/{fluid}_{kind}.png"] = fluid_face(kind, fluid).png()
    for name, sprite in SPRITES.items():
        canvas = Canvas(16, 16)
        canvas.sprite(0, 0, sprite)
        drawn[f"{name}.png"] = canvas.png()
    drawn.update({f"block/{name}.png": rock(name).png() for name in ROCK})
    top, side = Canvas(16, 16), Canvas(16, 16, "s")
    top.sprite(0, 0, TREADLE_TOP)
    side.sprite(0, 10, TREADLE_SIDE)
    drawn |= {"block/treadle_top.png": top.png(), "block/treadle_side.png": side.png(),
              "block/seam.png": seam("quiet").png(), "block/seam_raised.png": seam("raised").png(),
              "block/seam_jammed.png": seam("jammed").png(), "block/anchor.png": anchor().png(),
              "block/brace.png": brace().png()}
    drawn |= {f"block/beater_{face}.png": beater(face).png() for face in ("front", "side", "top", "bottom")}
    return drawn


if __name__ == "__main__":
    root = Path(__file__).resolve().parent.parent
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else root / "mods/underforge/assets/underforge/textures"
    for name, data in render().items():
        (out / name).parent.mkdir(parents=True, exist_ok=True)
        (out / name).write_bytes(data)
        print(f"{len(data):6} {name}")
