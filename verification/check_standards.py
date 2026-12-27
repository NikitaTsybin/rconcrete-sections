"""Compare original contours in viewer.html to dimensional tables in the source documents.

Input: local UTF-8 copies of the HTML tables linked as source_table in catalog.json.
No standard text or tables are embedded. See verification/README.md.
"""
import csv
import json
import math
import re
import sys
from pathlib import Path
from statistics import median
from bs4 import BeautifulSoup

ROOT = Path(__file__).resolve().parents[1]
CACHE = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "target"
OUT = ROOT / "target" / "standards"
OUT.mkdir(exist_ok=True, parents=True)
groups = json.JSONDecoder().raw_decode((ROOT / "viewer.html").read_text("utf8").split("const groups=")[1])[0]
catalogs = {g["catalog_id"]: g for g in groups if g.get("catalog_id")}
index = {k: {r["name"]: r for r in g["rows"]} for k, g in catalogs.items()}
seen = set()
checks = []


def tables(k):
    doc = BeautifulSoup((CACHE / f"{k}.htm").read_text("utf8"), "lxml")
    return [[[" ".join(c.get_text(" ", strip=True).split()) for c in r.find_all(["td", "th"])]
             for r in t.select("tr")] for t in doc.select("table")]


def num(value):
    return float(re.sub(r"[*()\s]", "", value).replace(",", ".").strip("."))


def dims(*values):
    return "×".join(f"{n:g}" for n in values)


def check(key, name, reference):
    assert (key, name) not in seen, (key, name)
    seen.add((key, name))
    item = index[key][name]
    p = item["original"]
    a = p["a"]
    ix, iy, _ = p["i"]
    x, y = [v - low for v, low in zip(p["c"], p["bounds"][0])]
    h = p["bounds"][1][1] - p["bounds"][0][1]
    calc = dict(A=a/100, Ix=ix/1e4, Iy=iy/1e4, Wx=min(p["w"][0])/1e3, Wy=min(p["w"][1])/1e3,
                ix=math.sqrt(ix/a)/10, iy=math.sqrt(iy/a)/10, x0=x/10, y0=y/10, m=a*0.00785,
                Imax=p["principal"][0]/1e4, Imin=p["principal"][1]/1e4,
                imax=math.sqrt(p["principal"][0]/a)/10, imin=math.sqrt(p["principal"][1]/a)/10,
                Ix1=(ix+a*y*y)/1e4, Iy1=(iy+a*x*x)/1e4)
    if key.endswith("channel-bent-unequal"):
        # The document labels principal axes by orientation, not by decreasing inertia.
        if num(reference["Imax"]) < num(reference["Imin"]):
            for first, second in [("Imax", "Imin"), ("imax", "imin")]:
                reference[first], reference[second] = reference[second], reference[first]
    if key.endswith("tube-rectangular"):
        # In table B.1 the longer dimension is horizontal.
        calc["Ix"], calc["Iy"] = calc["Iy"], calc["Ix"]
        calc["Wx"], calc["Wy"] = calc["Wy"], calc["Wx"]
    if key.endswith("sheet-pile"):
        # Alternating pair. Wall centreline 215 mm below the crown, effective pitch ~500 mm.
        c = h - y
        wall = 2 * (ix + a * (215-c)**2)
        calc.update(depth=c, Iwall=wall/1e4, Wwall=wall/215/1e3)
    for field, cell in reference.items():
        if field == "-":
            continue
        # Four broken decimal tokens in the HTML, checked against the printed tables.
        repaired = {
            ("80×40×2.5 · Т2", "iy", "1,26-"): "1,26",
            ("180×100×5 · Т2", "Wx", "102,2,4"): "102,24",
            ("60×40×3 · Т1", "iy", "1,1,8"): "1,18",
            ("105×100×3 · Т1", "m", "4:69"): "4,69",
        }
        ref = num(str(repaired.get((name, field, cell), cell)))
        assert ref > 0, (key, name, field, cell)
        predicted = calc[field]
        delta = 100 * (predicted/ref - 1)
        checks.append((key, name, field, ref, predicted, delta))


for source, cat in [(26020, "gost-26020-83-ibeam"), ("sto", "sto-aschm-20-93-ibeam")]:
    doc = tables(source)
    for i in ([1] if source == 26020 else [0, 1, 2]):
        for row in doc[i][3 if source == 26020 else 2:]:
            if len(row) < 10 or not row[0]:
                continue
            cells = [s.split() if source == 26020 else [s.replace(" ", "")] for s in row]
            for j, name in enumerate(cells[0]):
                name = name.replace("K", "К").replace("БI", "Б1")
                values = [c[j] for c in cells[6:]]
                check(cat, name, dict(zip("A m Ix Wx - ix Iy Wy iy".split(), values)))

for source, cat, fields in [
    (8278, "gost-8278-83-channel-bent", "A Ix Wx ix - Iy Wy iy x0 m"),
    (8281, "gost-8281-80-channel-bent-unequal", "A Ix Wx ix Iy Wy iy Imax - imax Imin - imin x0 y0 - m"),
    (19771, "gost-19771-93-angle-bent-equal", "A Ix ix Imax imax Imin imin Ix1 x0 m"),
    (19772, "gost-19772-93-angle-bent-unequal", "A Ix ix Iy iy Imax imax Imin imin - Ix1 y0 Iy1 x0 m")
]:
    doc = tables(source)
    for g in (1, 2):
        for row in doc[g + int(source == 8281)][3:]:
            if not any(row):
                continue
            if source == 8278:
                h, b, t = map(num, row[:3])
                if (h, b, t, g) == (160, 20, 6, 1):
                    b = 120
                if (h, b, t, g) == (110, 60, 4, 2):
                    h = 140
                name = dims(h, b, t)
            elif source == 8281:
                if len(row) == 25:
                    h = num(row[0])
                b, b1, t = map(num, row[-24:-21])
                name = dims(h, 106 if b == 1.06 else b, b1, t)
            elif source == 19771:
                if row[0]:
                    b = num(row[0])
                name = dims(b, num(row[1]))
            else:
                if row[0]:
                    h, b = map(num, row[:2])
                name = dims(h, b, num(row[2]))
            check(cat, f"{name} · Т{g}", dict(zip(fields.split(), row[-len(fields.split()):])))

doc = tables(32931)
for i, family, fields in [(14, "square", "A Ix Wx m"), (15, "rectangular", "A Ix Wx Iy Wy m"),
                          (16, "round", "A Ix Wx m")]:
    for row in doc[i][{14: 3, 15: 4, 16: 2}[i]:-1]:
        if i == 14:
            if len(row) == 7:
                h = num(row[0])
            name = dims(h, num(row[-5]))
        elif i == 15:
            if len(row) == 10:
                h = num(row[0])
                if row[:2] == ["180", "40"]:
                    h = 160
                if row[:2] == ["100", "60"]:
                    h = 110
            if len(row) >= 9:
                b = num(row[-9])
            t = num(row[-7])
            if (h, b, t) in [(30, 10, 3), (40, 15, 4)]:
                continue
            name = dims(h, b, 11 if (h, b, t) == (350, 150, 1) else t)
        else:
            if len(row) == 6:
                h = num(row[0])
            name = dims(h, num(row[-5]))
        check("gost-32931-2015-tube-" + family, name, dict(zip(fields.split(), row[-len(fields.split()):])))

for tab in tables(8732)[1:5]:
    for row in tab[2:]:
        d = num(row[0].replace("S9", "89").replace("2.19", "219"))
        for t, val in zip(tab[1], row[1:]):
            if re.search("[0-9]", val):
                check("gost-8732-78-tube-round", dims(d, num(t)), {"m": val.replace("Г", "1")})

check("tu-24107-008-00186269-2021-sheet-pile", "Л5-УМ",
      dict(A=145.1, m=113.8, depth=75.8, Iwall=76430, Wwall=3555))
assert len(seen) == 4085 and len(checks) == 16483
assert seen == {(key, name) for key, _ in seen for name in index[key]}
with (OUT / "checks.csv").open("w", encoding="utf-8-sig", newline="") as out:
    writer = csv.writer(out, delimiter=";")
    writer.writerow(["Каталог", "Профиль", "Показатель", "Источник", "Расчёт", "Отклонение, %"])
    writer.writerows(checks)
print("positions", len(seen), "values", len(checks))
for key in sorted({k for k, _ in seen}):
    sample = [r for r in checks if r[0] == key]
    errors = sorted(abs(r[-1]) for r in sample)
    print(key, len(sample), *(round(a, 4) for a in (median(errors), errors[math.ceil(0.95*len(errors))-1], errors[-1])),
          sum(a > 1 for a in errors), sum(a > 5 for a in errors))
    print("  ", [(r[1],r[2],round(r[3],3),round(r[4],3)) for r in sorted(sample,key=lambda x:-abs(x[-1]))[:3]])
