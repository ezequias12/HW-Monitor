"""Side-by-side sheet of an original screenshot and our adapted shots, to compare them.

Usage: python -I scripts/rainmeter/board.py <out.png> [--ref <original.png>] <shot.png>...

The original goes on the left, scaled to at most 900 px wide; the shots go on the right,
one under the other, each with its file name. Needs Pillow.
"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw

BACK = (28, 28, 32)
LABEL = (200, 200, 210)
GAP = 16


def main(argv: list[str]) -> None:
    out, rest = Path(argv[0]), argv[1:]
    ref = None
    if rest[:1] == ["--ref"]:
        ref, rest = Path(rest[1]), rest[2:]
    shots = [Path(p) for p in rest]

    tiles = []
    for shot in shots:
        image = Image.open(shot).convert("RGBA")
        tile = Image.new("RGBA", (image.width, image.height + 18), BACK + (255,))
        ImageDraw.Draw(tile).text((2, 2), shot.stem, fill=LABEL)
        tile.alpha_composite(image, (0, 18))
        tiles.append(tile)
    right_w = max((t.width for t in tiles), default=0)
    right_h = sum(t.height + GAP for t in tiles)

    left = None
    if ref is not None:
        left = Image.open(ref).convert("RGBA")
        if left.width > 900:
            left = left.resize((900, round(left.height * 900 / left.width)), Image.LANCZOS)

    left_w = left.width + GAP if left else 0
    height = max(right_h, left.height if left else 0) + GAP
    board = Image.new("RGBA", (left_w + right_w + GAP * 2, height), BACK + (255,))
    if left:
        board.alpha_composite(left, (GAP, GAP))
    y = GAP
    for tile in tiles:
        board.alpha_composite(tile, (GAP + left_w, y))
        y += tile.height + GAP
    board.convert("RGB").save(out)


if __name__ == "__main__":
    main(sys.argv[1:])
