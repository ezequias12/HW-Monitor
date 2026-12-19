"""Family names inside .ttf and .otf files, to write `font` in a skin.

Usage: python -I scripts/rainmeter/fontname.py <font file>...

DirectWrite looks a skin font up by its WWS family: name 21 if the file has it, else the
legacy family (name 1). The typographic family (16) does not work: "Ndot 57 Aligned" is
found and "Ndot" is not (lote L0). A style that is not a weight or slant stays in the
family: "Dot Font" with style "Eng" is found as "Dot Font Eng" (lote L1a). But a
typographic style that is only a number reads as a weight, Univers style: ndot55.ttf
(family 1 "Ndot 55", 16 "Ndot", 17 "55") is found as "Ndot" and not as "Ndot 55" (lote N2).
These are rules seen so far, not DirectWrite's: always check the name with a capture.
"""

import struct
import sys
from pathlib import Path


STANDARD_STYLES = {"", "Regular", "Bold", "Italic", "Bold Italic", "Normal", "Oblique"}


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
        family = found.get(21) or found.get(1, "?")
        style = found.get(2, "")
        if not found.get(21) and found.get(16) and found.get(17, "").isdigit():
            family = found[16]
        elif not found.get(21) and style not in STANDARD_STYLES:
            family = f"{family} {style}"
        others = {found.get(n) for n in (1, 4, 16)} - {family, None}
        hint = f"; si no carga, probá {', '.join(sorted(others))}" if others else ""
        print(f"{Path(arg).name}: font = \"{family}\"  (estilo: {found.get(2)}{hint})")


if __name__ == "__main__":
    main(sys.argv[1:])
