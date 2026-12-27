"""Cross-check one original profile per additional catalogue using sectionproperties."""
import csv
import json
from pathlib import Path
from importlib.metadata import version

import rconcrete_sections as rs
from sectionproperties.analysis.section import Section
from sectionproperties.pre import Material
from sectionproperties.pre.geometry import Geometry
from sectionproperties.pre.library import steel_sections as steel
from shapely.geometry import Polygon

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "verification"
CASES = (
    ("ibeam", "26020-83", "30Б1"),
    ("ibeam", "sto-aschm-20-93", "30Ш1"),
    ("channel_bent", "8278-83", "160×120×6 · Т1"),
    ("channel_bent_unequal", "8281-80", "43×106×32×3 · Т2"),
    ("angle_bent_equal", "19771-93", "36×3 · Т1"),
    ("angle_bent_unequal", "19772-93", "32×25×2 · Т1"),
    ("sheet_pile", "tu-24107-008-00186269-2021", "Л5-УМ"),
    ("square", "32931-2015", "80×5"),
    ("box", "32931-2015", "120×60×5"),
    ("round", "32931-2015", "57×3"),
    ("round", "8732-78", "219×10"),
)


def reference(p, nu):
    mat = Material("unit", 1., nu, 1., 1., "grey")
    d = p.dimensions
    if p.family == "ibeam":
        geo = steel.i_section(d["h"], d["b"], d["t"], d["s"], d["R"], 73, mat)
    elif p.family in ("square", "box"):
        geo = steel.rectangular_hollow_section(d["h"], d["b"], d["t"], d["R"], 73, material=mat)
    elif p.family == "round":
        geo = steel.circular_hollow_section(d["h"], d["t"], 288, material=mat)
    else:
        contour = p.contour(angle_step=1.25)
        geo = Geometry(Polygon(contour.outer, contour.holes), material=mat)
    geo.create_mesh(mesh_sizes=1.6 * p.properties().A / 2400)
    sec = Section(geo)
    sec.calculate_geometric_properties()
    sec.calculate_warping_properties()
    v = sec.section_props
    return dict(elements=len(sec.elements), It=v.j, Iomega=v.gamma,
                ky=v.a_sx / v.area, kz=v.a_sy / v.area)


def compare():
    for family, standard, name in CASES:
        if standard[0].isdigit():
            standard = "gost-" + standard
        p = rs.profile(family, name, standard=standard)
        folder = next(f.parent for f in (ROOT / "data/rolled").glob("*/*/catalog.json")
                      if json.loads(f.read_text(encoding="utf-8"))["id"] == p.catalog_id)
        entries = (json.loads(line) for line in (folder / "calculated.jsonl").read_text(encoding="utf-8").splitlines())
        v = next(row for key, row in entries if key["profile"] == name and key["form"] == "original")
        for nu in (0., 0.3):
            ref = reference(p, nu)
            row = dict(catalog=p.catalog_id, name=name, nu=nu, n=v["n"], n_ref=ref["elements"],
                       sectionproperties=version("sectionproperties"))
            ky, kz = v["shear"][str(nu)]["k"]
            for field, value in dict(It=v["it"], Iomega=v["iw"], ky=ky, kz=kz).items():
                row[field] = value
                if value is not None:
                    row[field + "_ref"] = ref[field]
                    row[field + "_pct"] = (value / ref[field] - 1) * 100
                else:
                    row[field + "_ref"] = row[field + "_pct"] = None
            yield row


if __name__ == "__main__":
    with (OUT / "additional_mechanics.csv").open("w", encoding="utf-8-sig", newline="") as out:
        for i, row in enumerate(compare()):
            if not i:
                writer = csv.DictWriter(out, fieldnames=row, delimiter=";")
                writer.writeheader()
            writer.writerow(row)
            out.flush()
            print(row["name"], row["nu"], *(round(v, 5) for k, v in row.items()
                                             if k.endswith("_pct") and v is not None), flush=True)
