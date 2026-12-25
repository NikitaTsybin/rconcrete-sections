"""Geometry shared by the independent reference run and the comparison."""
import csv
from pathlib import Path
import rconcrete_sections as rs
from compare import extras

ROOT = Path(__file__).parent
PAIRS = {
    "2×30Б1 рядом": ("30Б1", [(-74.5, 0), (74.5, 0)]),
    "2×30Б1 уступ": ("30Б1", [(-20, -149), (20, 149)]),
    "2×50×160": ((50,160), [(-25,0),(25,0)]),
    "2×100×80": ((100,80), [(0,-40),(0,40)]),
    "40+60×160": ((40,160), [(-30,0),(20,0)]),
}


def parts(name):
    kind, centers = PAIRS[name]
    for i, center in enumerate(centers):
        if isinstance(kind, str):
            p = rs.profile("ibeam", kind)
        else:
            b, h = kind
            p = rs.standard("rectangle", b=60 if name == "40+60×160" and i else b, h=h)
        yield p, center


def cases():
    with (ROOT / 'comparison.csv').open(encoding='utf-8-sig') as f:
        profiles = {r["name"]:r for r in csv.DictReader(f, delimiter=";")}
    assert len(profiles) == 39
    for name, row in profiles.items():
        if name.startswith("UPE"):
            p = rs.parametric("channel", **{k:float(row[k]) for k in ("b","h","s","t","R")})
        else:
            p = rs.profile(extras.get(name,"ibeam"),name)
        yield name, p, 0.
    yield "100×160", rs.standard("rectangle",b=100,h=160), 0.
    for name in PAIRS:
        yield name, None, 0.
    for name, family in [("20П","channel"),("100×63×8","angle_u"),("30Б1","ibeam")]:
        yield name, rs.profile(family,name), 0.3
    yield "100×160", rs.standard("rectangle",b=100,h=160), 0.3
