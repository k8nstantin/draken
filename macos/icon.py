#!/usr/bin/env python3
"""Draws the icon of Draken.app with Python's own library: the Squid out of src/sprites.rs, over a prompt.

  macos/icon.py FOLDER      writes the pictures that iconutil wants into FOLDER, which must exist
"""
import re
import struct
import sys
import zlib
from pathlib import Path

SPRITES = Path(__file__).resolve().parent.parent / "src" / "sprites.rs"
SIDE = 1024  # the largest picture; the others are made out of it, each half as wide
SIZES = (16, 32, 128, 256, 512)  # what iconutil asks for, each also at twice the size
MARGIN, RADIUS = 100, 185  # the rounded square of Apple's icon grid
PIXEL = 32  # one pixel of the monster
TOP = 200  # where the monster begins
BLACK, BLUE, PALE, DARK = (3, 7, 10), (79, 216, 255), (190, 240, 255), (36, 130, 165)
GLASS, LAMP, SPARK = (2, 15, 22), (255, 81, 70), (255, 214, 205)
RIM = 8  # the dark line around an eye
CHEVRON = ("#..", ".#.", "..#", ".#.", "#..")
SOFT = 16  # the glow is made this many times smaller


def sprite():
    """The whole Squid as rows of letters, and its eyes: left, top, width and height in its own pixels."""
    text = SPRITES.read_text(encoding="utf-8")
    found = re.search(r"const SQUID: Body = Body \{\s*half: \[(.*?)\].*?eye_places: &\[(.*?)\],\s*mouth", text, re.S)
    rows = re.findall(r'"([^"]+)"', found.group(1)) if found else []
    eyes = re.findall(r"\[([\d., ]+)\]", found.group(2)) if found else []
    if len(rows) != 14 or any(len(row) != 9 for row in rows) or len(eyes) != 6:
        raise SystemExit(f"icon: no Squid of 14 rows of 9 with 6 eyes in {SPRITES}")
    return [row + row[::-1] for row in rows], [[int(float(part)) for part in eye.split(",")] for eye in eyes]


def shapes():
    """Every rectangle of the picture: left, top, width, height, colour."""
    rows, eyes = sprite()
    left = (SIDE - len(rows[0]) * PIXEL) // 2

    def full(x, y):
        return 0 <= y < len(rows) and 0 <= x < len(rows[0]) and rows[y][x] == "#"

    for y, row in enumerate(rows):
        for x in range(len(row)):
            if full(x, y):
                # Light falls on it from above, as in the terminal.
                colour = PALE if not full(x, y - 1) and y < 8 else DARK if not full(x, y + 1) and y >= 6 else BLUE
                yield left + x * PIXEL, TOP + y * PIXEL, PIXEL, PIXEL, colour
    for x, y, wide, high in eyes:
        at = (left + x * PIXEL, TOP + y * PIXEL, wide * PIXEL, high * PIXEL)
        yield at[0] - RIM, at[1] - RIM, at[2] + 2 * RIM, at[3] + 2 * RIM, BLACK
        yield *at, LAMP
        yield at[0] + RIM, at[1] + RIM, PIXEL // 2, PIXEL // 2, SPARK
    dot = 22
    start = (SIDE - (3 * 3 * dot + 2 * 40)) // 2
    for sign in range(3):
        for y, row in enumerate(CHEVRON):
            for x, char in enumerate(row):
                if char == "#":
                    yield start + sign * (3 * dot + 40) + x * dot, 710 + y * dot, dot, dot, PALE


def blurred(field, reach):
    """A square field of numbers, softened both ways with a bell curve."""
    bell = [2.718281828 ** (-((i / reach) ** 2) * 2) for i in range(-reach, reach + 1)]
    total = sum(bell)
    side = len(field)

    def along(rows):
        padded = [[0.0] * reach + row + [0.0] * reach for row in rows]
        return [[sum(b * row[x + i] for i, b in enumerate(bell)) / total for x in range(side)] for row in padded]

    turned = [list(row) for row in zip(*along(field))]
    return [list(row) for row in zip(*along(turned))]


def inside(x, y):
    """How much of this pixel the rounded square covers, 0 to 1."""
    half = SIDE / 2 - MARGIN
    dx = max(abs(x + 0.5 - SIDE / 2) - (half - RADIUS), 0)
    dy = max(abs(y + 0.5 - SIDE / 2) - (half - RADIUS), 0)
    return min(max(RADIUS - (dx * dx + dy * dy) ** 0.5 + 0.5, 0), 1)


def draw():
    """The largest picture: rows of (red, green, blue, alpha)."""
    small = SIDE // SOFT
    light = [[0.0] * small for _ in range(small)]
    solid = {}
    for left, top, wide, high, colour in shapes():
        for y in range(top, top + high):
            for x in range(left, left + wide):
                solid[x, y] = colour
                if colour in (BLUE, PALE, DARK):
                    light[y // SOFT][x // SOFT] += 1 / SOFT**2
    glow = blurred(light, 6)

    def lit(x, y):
        """The glow at a pixel, between the four nearest points of the small field."""
        fx, fy = max((x + 0.5) / SOFT - 0.5, 0), max((y + 0.5) / SOFT - 0.5, 0)
        x0, y0 = int(fx), int(fy)
        x1, y1 = min(x0 + 1, small - 1), min(y0 + 1, small - 1)
        across = [glow[row][x0] * (1 - fx + x0) + glow[row][x1] * (fx - x0) for row in (y0, y1)]
        return across[0] * (1 - fy + y0) + across[1] * (fy - y0)

    picture = []
    for y in range(SIDE):
        row = []
        for x in range(SIDE):
            cover = inside(x, y)
            if cover == 0:
                row.append((0, 0, 0, 0))
                continue
            colour = solid.get((x, y))
            if colour is None:
                rim = inside(x, y) < 1 or min(inside(x - 7, y), inside(x + 7, y), inside(x, y - 7), inside(x, y + 7)) < 1
                base = BLUE if rim else GLASS
                strength = 0.35 if rim else 1.0
                shine = 0.55 * lit(x, y)
                scan = 0.82 if y % 16 < 4 else 1.0
                colour = tuple(min(int((b * strength + g * shine) * scan), 255) for b, g in zip(base, BLUE))
            row.append((*colour, int(cover * 255 + 0.5)))
        picture.append(row)
    return picture


def halved(picture):
    """The picture at half the size; a clear pixel does not darken its neighbours."""
    rows = []
    for upper, lower in zip(picture[::2], picture[1::2]):
        row = []
        for x in range(0, len(upper), 2):
            four = (upper[x], upper[x + 1], lower[x], lower[x + 1])
            alpha = sum(p[3] for p in four)
            mixed = tuple(sum(p[i] * p[3] for p in four) // alpha for i in range(3)) if alpha else (0, 0, 0)
            row.append((*mixed, alpha // 4))
        rows.append(row)
    return rows


def png(picture):
    """The bytes of a PNG file."""

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    side = len(picture)
    lines = b"".join(b"\0" + bytes(value for pixel in row for value in pixel) for row in picture)
    head = struct.pack(">IIBBBBB", side, side, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(lines, 9)) + chunk(b"IEND", b"")


def main():
    if len(sys.argv) != 2 or not Path(sys.argv[1]).is_dir():
        raise SystemExit(__doc__)
    folder = Path(sys.argv[1])
    pictures = {SIDE: draw()}
    side = SIDE
    while side > SIZES[0]:
        pictures[side // 2] = halved(pictures[side])
        side //= 2
    for size in SIZES:
        (folder / f"icon_{size}x{size}.png").write_bytes(png(pictures[size]))
        (folder / f"icon_{size}x{size}@2x.png").write_bytes(png(pictures[size * 2]))


if __name__ == "__main__":
    main()
