"""Family names inside .ttf and .otf files, to write `font` and `weight` in a skin.

Usage: python -I scripts/rainmeter/fontname.py <font file>...

DirectWrite looks a skin font up by its WWS family: name 21 if the file has it. If not, it
starts from the typographic family (16, else the legacy family 1) and its style (17, else 2):
the words of the style that are a weight, width or slant, or a number, become `weight` and
the rest stays in the family. Seen so far:

- "Oxanium" with style "SemiBold" is found as "Oxanium" with weight 600, not as the legacy
  "Oxanium SemiBold" (lote S0). The same for "Geist Mono" Medium.
- ndot55.ttf (16 "Ndot", 17 "55") is found as "Ndot" (lote N2).
- "Ndot" with style "57 Aligned" stays "Ndot 57 Aligned": "Aligned" is not a weight (lote L0).
- "Dot Font" with legacy style "Eng" is found as "Dot Font Eng" (lote L1a).

These are rules seen so far, not DirectWrite's: always check the name with a capture.
"""

import struct
import sys
from pathlib import Path


# Words of a style that DirectWrite reads as weight, width or slant.
WWS_WORDS = {
    word.lower()
    for word in """Thin Hairline ExtraLight UltraLight Light Book Regular Normal Roman Medium
    SemiBold DemiBold Bold ExtraBold UltraBold Black Heavy ExtraBlack UltraBlack Italic Oblique
    Condensed SemiCondensed ExtraCondensed UltraCondensed Expanded SemiExpanded ExtraExpanded
    UltraExpanded Narrow Wide""".split()
}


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


def weight(data: bytes) -> int | None:
    """usWeightClass of the OS/2 table."""
    data_offset = struct.unpack(">I", data[12:16])[0] if data[:4] == b"ttcf" else 0
    num_tables = struct.unpack(">H", data[data_offset + 4:data_offset + 6])[0]
    for i in range(num_tables):
        entry = data_offset + 12 + 16 * i
        tag, _, offset, _ = struct.unpack(">4sIII", data[entry:entry + 16])
        if tag == b"OS/2":
            return struct.unpack(">H", data[offset + 4:offset + 6])[0]
    return None


def main(argv: list[str]) -> None:
    for arg in argv:
        data = Path(arg).read_bytes()
        found = names(data)
        if found.get(21):
            family, style = found[21], found.get(22, "")
        elif found.get(16):
            family, style = found[16], found.get(17, "")
        else:
            family, style = found.get(1, "?"), found.get(2, "")
        words = style.replace("-", " ").split()
        if any(w.lower() not in WWS_WORDS and not w.isdigit() for w in words):
            family = f"{family} {style}"
        heavy = weight(data)
        hint = f"\n  weight = {heavy}" if heavy and heavy != 400 else ""
        print(f"{Path(arg).name}: font = \"{family}\"{hint}  (estilo: {style or 'Regular'})")


if __name__ == "__main__":
    main(sys.argv[1:])
