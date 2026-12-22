"""Writes src/stock_table.rs: the measures of the fonts that come with the game.

    python tools/stock.py "<Steam>/steamapps/common/BZ2R"

Run it again only when a game update changes its fonts.
"""
import re
import sys
from pathlib import Path


def measures(path: Path) -> tuple[int, int, int, int]:
    data = path.read_bytes()
    assert data[:4] == b"FONT"
    count, height, ascent, _descent = data[4:8]
    glyphs = {row[0]: row for row in (data[8 + i * 6 : 14 + i * 6] for i in range(count))}
    left = path.with_suffix(".bm2").read_bytes()[:256]
    _, _, _, top, _, bottom = glyphs[ord("H")]
    assert bottom == ascent, f"{path}: H does not stand on the ascent"
    width = sum(glyphs[c][1] + (left[c] ^ 128) - 128 for c in b"abcdefghijklmnopqrstuvwxyz")
    return height, ascent, bottom - top, width


root = Path(sys.argv[1]) / "bz2r_res/interface/Fonts"
out = [
    "// Written by tools/stock.py: height, ascent, height of H, width of a-z.",
    "",
    "use super::Measure;",
    "",
    "const fn m(height: u8, ascent: u8, cap: u8, width: u16) -> Measure {",
    "    Measure { height, ascent, cap, width }",
    "}",
]
for face in ("bgmm", "ds", "dsm"):
    files = {int(re.search(r"_(\d+)$", p.stem)[1]): p for p in (root / face.upper()).glob(f"{face}_*.bmf")}
    sizes = sorted(files)
    assert sizes == list(range(6, sizes[-1] + 1)), "a size is missing"
    out += ["", f"/// `{face}_6` to `{face}_{sizes[-1]}`", f"pub const {face.upper()}: [Measure; {len(sizes)}] = ["]
    out += [f"    m({', '.join(map(str, measures(files[s])))})," for s in sizes]
    out += ["];"]
target = Path(__file__).parent.parent / "src/stock_table.rs"
target.write_text("\n".join(out) + "\n", encoding="utf-8", newline="\n")
print(target.name, "written")
