#!/usr/bin/env python3
"""Draws the visual identity samples in assets/samples. Python standard library only.

Every pixel comes from this file, so it is the origin of the samples. Style rules:
docs/design/visual-identity.md. Usage: python scripts/art_samples.py [output folder]
"""
from __future__ import annotations

import struct
import sys
import zlib
from pathlib import Path

# The whole palette. The letters are used in the pixel maps below; "." is transparent.
PALETTE = {
    ".": "000000", "k": "15131B", "d": "25212D", "s": "3B3644", "m": "5A5363", "l": "847B8A", "t": "BDB2B4", "b": "EDE3CF",
    "r": "4B2E28", "c": "8F5A3C",
    "a": "8C4A14", "o": "F09A2E", "y": "FFD98A",
    "i": "1E4C70", "u": "4AA8DE", "w": "B4ECFA",
}

SHORED_SLATE = """
mmmmskcccrrklmmm
mmssskcccrrkmmms
sskkdkcccrrkssss
kkdllkcrrrrkkkdd
kllmkttllllmmkmk
mmmmkllkkkkmmkmm
mssmkmkyyookskmm
sssdkmkyoooksksm
kkddkmkoooakskkk
lmmkkmkooaakskml
mmmmkmlkkkksskmm
mmmskmmmmssskmms
msssdkkkkkkkssss
ssdkkkcccrrkdkks
dkkdlkcccrrkkkdd
kkllmkcrrrrkmlkk
"""

THREAD_SPOOL = """
................
..kkkkkkkkk.....
.kbbbbbbttck....
.kttttttcccrk...
..kkkkkkkkkk....
...kwuuuuik.....
...kuuuiiuk.....
...kwwuuuikkk...
...kuuuiiuuuuk..
...kwuuuuikkkuk.
...kuuiiiuk.kuk.
..kkkkkkkkkkkwwk
.kbbbbbbttckwwuk
.kttttttcccrkuk.
..kkkkkkkkkk.k..
................
"""

# Own lettering: six pixels high, capitals only. Each row is one string per glyph line.
FONT = {
    "A": ".##.|#..#|#..#|####|#..#|#..#", "B": "###.|#..#|###.|#..#|#..#|###.", "C": ".###|#...|#...|#...|#...|.###",
    "D": "###.|#..#|#..#|#..#|#..#|###.", "E": "####|#...|###.|#...|#...|####", "F": "####|#...|###.|#...|#...|#...",
    "G": ".###|#...|#...|#.##|#..#|.###", "H": "#..#|#..#|####|#..#|#..#|#..#", "I": "#|#|#|#|#|#",
    "J": "..#|..#|..#|..#|#.#|.#.", "K": "#..#|#.#.|##..|#.#.|#..#|#..#", "L": "#...|#...|#...|#...|#...|####",
    "M": "#...#|##.##|#.#.#|#...#|#...#|#...#", "N": "#...#|##..#|#.#.#|#..##|#...#|#...#",
    "O": ".##.|#..#|#..#|#..#|#..#|.##.", "P": "###.|#..#|#..#|###.|#...|#...", "Q": ".##.|#..#|#..#|#..#|#.#.|.#.#",
    "R": "###.|#..#|#..#|###.|#.#.|#..#", "S": ".###|#...|.##.|...#|...#|###.", "T": "###|.#.|.#.|.#.|.#.|.#.",
    "U": "#..#|#..#|#..#|#..#|#..#|.##.", "V": "#..#|#..#|#..#|#..#|.##.|.##.", "W": "#.#.#|#.#.#|#.#.#|#.#.#|#.#.#|.#.#.",
    "X": "#..#|#..#|.##.|.##.|#..#|#..#", "Y": "#.#|#.#|#.#|.#.|.#.|.#.", "Z": "####|...#|..#.|.#..|#...|####",
    "0": ".##.|#..#|#.##|##.#|#..#|.##.", "1": ".#|##|.#|.#|.#|.#", "2": "###.|...#|..#.|.#..|#...|####",
    "3": "###.|...#|.##.|...#|...#|###.", "4": "#..#|#..#|####|...#|...#|...#", "5": "####|#...|###.|...#|...#|###.",
    "6": ".##.|#...|###.|#..#|#..#|.##.", "7": "####|...#|..#.|..#.|.#..|.#..", "8": ".##.|#..#|.##.|#..#|#..#|.##.",
    "9": ".##.|#..#|#..#|.###|...#|.##.", "/": "..#|..#|.#.|.#.|#..|#..", " ": "..|..|..|..|..|..",
}


class Canvas:
    def __init__(self, width: int, height: int, fill: str = "."):
        self.rows = [[fill] * width for _ in range(height)]

    def rect(self, x: int, y: int, w: int, h: int, colour: str):
        for row in self.rows[y:y + h]:
            row[x:x + w] = [colour] * w

    def sprite(self, x: int, y: int, art: str, scale: int = 1):
        for j, line in enumerate(art.split()):
            for i, colour in enumerate(line):
                if colour != ".":
                    self.rect(x + i * scale, y + j * scale, scale, scale, colour)

    def text(self, x: int, y: int, words: str, colour: str = "b") -> int:
        for char in words:
            glyph = FONT[char].split("|")
            self.sprite(x, y, "\n".join(glyph).replace("#", colour))
            x += len(glyph[0]) + 1
        return x

    def text_right(self, x: int, y: int, words: str, colour: str = "b"):
        width = sum(len(FONT[char].split("|")[0]) + 1 for char in words) - 1
        self.text(x - width, y, words, colour)

    def plate(self, x: int, y: int, w: int, h: int):
        """A raised panel: light on top, shadow below, corners cut off."""
        self.rect(x + 1, y, w - 2, h, "k")
        self.rect(x, y + 1, w, h - 2, "k")
        self.rect(x + 1, y + 1, w - 2, h - 2, "s")
        self.rect(x + 2, y + 1, w - 4, 1, "l")
        self.rect(x + 2, y + h - 2, w - 4, 1, "d")

    def slot(self, x: int, y: int, art: str = "", count: int = 0, marked: bool = False):
        """An 18-pixel recess for one 16-pixel item; the lit lower edge makes it look sunken."""
        self.rect(x, y, 18, 18, "b" if marked else "k")
        self.rect(x + 1, y + 1, 16, 16, "d")
        if not marked:
            self.rect(x + 1, y + 17, 16, 1, "m")
        self.sprite(x + 1, y + 1, art)
        if count:
            for shift in range(9):
                self.text_right(x + 15 + shift % 3, y + 9 + shift // 3, str(count), "k")
            self.text_right(x + 16, y + 10, str(count))

    def png(self) -> bytes:
        """A 4-bit indexed PNG. Stored, not compressed: compressors differ between zlib versions."""
        index = {c: n for n, c in enumerate(PALETTE)}
        raw = b""
        for row in self.rows:
            cells = [index[c] for c in row] + [0] * (len(row) % 2)
            raw += b"\0" + bytes(a << 4 | b for a, b in zip(cells[::2], cells[1::2]))
        blocks = [raw[i:i + 65535] for i in range(0, len(raw), 65535)]
        data = b"\x78\x01" + b"".join(
            struct.pack("<BHH", n == len(blocks) - 1, len(b), len(b) ^ 0xFFFF) + b for n, b in enumerate(blocks))
        data += struct.pack(">I", zlib.adler32(raw))

        def chunk(kind: bytes, body: bytes) -> bytes:
            return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

        return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", len(self.rows[0]), len(self.rows), 4, 3, 0, 0, 0))
                + chunk(b"PLTE", bytes.fromhex("".join(PALETTE.values()))) + chunk(b"tRNS", b"\0")
                + chunk(b"IDAT", data) + chunk(b"IEND", b""))


LAMP = "kkkkkkk\nkyyyook\nkyoooak\nkyoooak\nkoooaak\nkooaaak\nkkkkkkk"
BEAD = "..kkk..\n.kwwuk.\nkwwuuuk\nkwuuuik\nkuuuiik\n.kuiik.\n..kkk.."
UNLIT = "kkkkkkk\nkmmmssk\nkmssssk\nkmssssk\nkmssssk\nksssddk\nkkkkkkk"
STOP = "bbbbbbb\nbkkbkkb\nbkkbkkb\nbkkbkkb\nbkkbkkb\nbkkbkkb\nbbbbbbb"
ARROW = "t....\ntt...\nttt..\ntttt.\nttt..\ntt...\nt...."


def machine_screen() -> Canvas:
    c = Canvas(296, 160, "k")
    # The shaft: one lamp for each section of the screen, the open one lit.
    c.plate(6, 6, 21, 148)
    c.rect(15, 12, 3, 136, "k")
    for y, lamp in ((16, LAMP), (44, UNLIT), (72, UNLIT)):
        c.sprite(13, y, lamp)
    # The machine: what goes in, what it needs, what comes out, and why it stopped.
    c.plate(30, 6, 134, 148)
    c.text(38, 14, "SHORING BENCH")
    c.rect(36, 25, 122, 1, "k")
    c.text(38, 34, "IN", "t")
    c.slot(38, 43, THREAD_SPOOL, 6)
    for n in range(7):
        c.rect(60 + n * 9, 48, 7, 8, "k")
        c.rect(61 + n * 9, 49, 5, 6, "b" if n < 7 else "d")
    c.sprite(124, 49, ARROW)
    c.text_right(156, 34, "OUT", "t")
    c.slot(138, 43, SHORED_SLATE, 64)
    c.sprite(38, 73, LAMP)
    c.text(49, 73, "POWER")
    c.text_right(156, 73, "120/200")
    for n in range(10):
        c.rect(38 + n * 12, 83, 10, 7, "k")
        c.rect(39 + n * 12, 84, 8, 5, "o" if n < 6 else "d")
        c.rect(39 + n * 12, 84, 8, 1, "y" if n < 6 else "d")
    c.sprite(38, 99, BEAD)
    c.text(49, 99, "CHARGE")
    c.text_right(156, 99, "3/10")
    for n in range(10):
        c.sprite(39 + n * 12, 109, BEAD if n < 3 else BEAD.translate(str.maketrans("wui", "ddd")))
    c.rect(36, 124, 122, 24, "k")
    c.sprite(40, 128, STOP)
    c.text(52, 128, "STOPPED")
    c.text(52, 138, "OUTPUT TRAY IS FULL", "t")
    # The pack: six by six, beside the machine.
    c.plate(167, 6, 123, 148)
    c.text(175, 14, "PACK")
    c.rect(173, 25, 111, 1, "k")
    items = {0: (SHORED_SLATE, 64), 1: (SHORED_SLATE, 12), 2: (THREAD_SPOOL, 6), 7: (THREAD_SPOOL,)}
    for n in range(36):
        c.slot(174 + n % 6 * 18 + (n % 6 > 2), 34 + n // 6 * 18, *items.get(n, ()), marked=n == 7)
    return c


def sheet() -> Canvas:
    """Enlarged samples and the palette, for the style guide."""
    c = Canvas(424, 168, "d")
    for x, art, name in ((8, SHORED_SLATE, "BLOCK"), (144, THREAD_SPOOL, "ITEM")):
        c.rect(x, 8, 128, 128, "s")
        c.sprite(x, 8, art, 8)
        c.text(x, 142, name)
    for n in range(9):
        c.sprite(280 + n % 3 * 16, 8 + n // 3 * 16, SHORED_SLATE)
    c.rect(336, 8, 80, 24, "s")
    c.rect(336, 32, 80, 24, "t")
    for y in (12, 36):
        c.sprite(344, y, THREAD_SPOOL)
        c.sprite(368, y, SHORED_SLATE)
    c.sprite(394, 16, LAMP)
    c.sprite(404, 16, BEAD)
    for n, colour in enumerate([k for k in PALETTE if k != "."]):
        x, y = 280 + n % 5 * 28, 64 + n // 5 * 24
        c.rect(x, y, 24, 20, "k")
        c.rect(x + 1, y + 1, 22, 18, colour)
    c.text(280, 142, "PALETTE")
    return c


def render() -> dict[str, bytes]:
    block, item = Canvas(16, 16), Canvas(16, 16)
    block.sprite(0, 0, SHORED_SLATE)
    item.sprite(0, 0, THREAD_SPOOL)
    return {"shored_slate.png": block.png(), "thread_spool.png": item.png(),
            "machine_screen.png": machine_screen().png(), "sheet.png": sheet().png()}


if __name__ == "__main__":
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent / "assets/samples"
    for name, data in render().items():
        (out / name).write_bytes(data)
        print(f"{zlib.crc32(data):08x} {len(data):6} {name}")
