"""Family names inside .ttf and .otf files, to write `font` in a skin.

Usage: python -I scripts/rainmeter/fontname.py <font file>...

DirectWrite looks a font up by its family, which can differ from the file name and from
Rainmeter's FontFace. Prints the WWS family (name 21), the typographic family (16) and the
legacy family (1) with its style (2); use the first one that exists.
"""

import struct
import sys
from pathlib import Path


def names(data: bytes) -> dict[int, str]:
    if data[:4] == b"ttcf":
        data_offset = struct.unpack(">I", data[12:16])[0]
    else:
        data_offset = 0
    num_tables = struct.unpack(">H", data[data_offset + 4:data_offset + 6])[0]
    for i in range(num_tables):
        entry = data_offset + 12 + 16 * i
        tag, _, offset, _ = struct.unpack(">4sIII", data[entry:entry + 16])
        if tag != b"name":
            continue
        _, count, strings = struct.unpack(">HHH", data[offset:offset + 6])
        found: dict[int, str] = {}
        for r in range(count):
            rec = offset + 6 + 12 * r
            platform, encoding, language, name_id, length, start = struct.unpack(
                ">HHHHHH", data[rec:rec + 12])
            raw = data[offset + strings + start:offset + strings + start + length]
            if platform == 3 and language in (0x409, 0):
                found[name_id] = raw.decode("utf-16-be", "replace")
            elif platform == 1 and name_id not in found:
                found[name_id] = raw.decode("mac_roman", "replace")
        return found
    return {}


def main(argv: list[str]) -> None:
    for arg in argv:
        found = names(Path(arg).read_bytes())
        family = found.get(21) or found.get(16) or found.get(1, "?")
        print(f"{Path(arg).name}: font = \"{family}\"  (legacy: {found.get(1)} {found.get(2)})")


if __name__ == "__main__":
    main(sys.argv[1:])
