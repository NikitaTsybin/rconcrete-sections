"""Additional published It benchmarks from https://docs.opencs.propgs.ru/calculations/steel/ ."""
import csv
from pathlib import Path
import rconcrete_sections as rs

# Geometry h, b, s, t, R and r (mm). OpenCS columns are in cm^4.
CASES = [
    ("30Б1", (298,149,5.5,8,13,0), 8.519, 8.597),
    ("60Б1", (596,199,10,15,22,0), 81.58, 82.37),
    ("30Ш2", (300,201,9,15,18,0), 62.26, 62.73),
    ("40К1", (394,398,11,18,22,0), 193.6, 195.1),
    ("20П", (200,76,5.2,9,9.5,5.5), 4.676, 4.713),
]

with Path(__file__).with_suffix(".csv").open("w", encoding="utf-8-sig", newline="") as out:
    table = csv.writer(out, delimiter=";")
    table.writerow("name It_2400 It_9600 It_1.25deg It_0.625deg OpenCS_FEM OpenCS_catalog dFEM_pct dCatalog_pct".split())
    for name, dims, fem, cat in CASES:
        p = rs.profile("channel" if name.endswith("П") else "ibeam", name)
        assert tuple(p.dimensions[k] for k in ("h","b","s","t","R","r")) == dims
        values = [p.torsion(elements=n).It/1e4 for n in (2400,9600)]
        for step in (1.25, 0.625):
            values.append(rs.torsion(p.contour(step).outer, elements=9600).It/1e4)
        delta = [(values[1]/ref-1)*100 for ref in (fem,cat)]
        table.writerow([name,*values,fem,cat,*delta])
        print(name, *[round(x,5) for x in values+delta], flush=True)
