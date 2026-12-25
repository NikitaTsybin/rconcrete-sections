"""Run in the environment containing the built wheel and sectionproperties 3.7.3."""
from pathlib import Path
import csv
from functools import lru_cache

import rconcrete_sections as rs
from sectionproperties.analysis.section import Section
from sectionproperties.pre.library import steel_sections as steel
from sectionproperties.pre.geometry import Geometry
from shapely.geometry import Polygon

ROOT = Path(__file__).parent
KEYS = "h b s t R r".split()


def reference_geometry(p):
    d = p.dimensions
    h, b, t, R = (d[k] for k in ("h", "b", "t", "R"))
    if p.family == "ibeam":
        return steel.i_section(h, b, t, d["s"], R, 73)
    if p.family in ("angle", "angle_u"):
        return steel.angle_section(h, b, t, R, d["r"], 73)
    if p.family in ("square", "box"):
        return steel.rectangular_hollow_section(h, b, t, R, 73)
    if p.family == "channel" and d.get("r") == 0 and d["i_pct"] == 0:
        return steel.channel_section(h, b, t, d["s"], R, 73)
    # The Russian channels have rounded toes. Use a finer contour from our kernel.
    contour = p.contour(angle_step=1.25)
    return Geometry(Polygon(contour.outer, contour.holes))


def pct(a, b):
    return None if a is None or not b else (a / b - 1) * 100


@lru_cache(None)
def calculate(name):
    if name.startswith("UPE"):
        d = dimensions[name]
        p = rs.parametric("channel", h=d[0], b=d[1], s=d[2], t=d[3], R=d[4])
    else:
        p = rs.profile(extras.get(name, "ibeam"), name)
    d = p.dimensions
    if name in dimensions:
        assert tuple(d[k] for k in KEYS) == dimensions[name] and d["i_pct"] == 0, name
    fine = p.torsion(elements=9600)
    base = p.torsion(elements=2400)
    geo = reference_geometry(p)
    area = p.properties().A
    geo.create_mesh(mesh_sizes=1.6*area/2400)
    section = Section(geo)
    section.calculate_geometric_properties()
    section.calculate_warping_properties()
    it = fine.It/1e4
    iw = None if fine.Iomega is None else fine.Iomega/1e6
    jt = section.get_j()/1e4
    jw = None if iw is None else section.get_gamma()/1e6
    print(name, round(it, 5), round(iw or 0, 3), "vs FEM %", round(pct(it, jt), 4),
          round(pct(iw, jw) or 0, 4), flush=True)
    return dict(name=name, **{k:d[k] for k in KEYS}, slope=d["i_pct"],
                n_ref=len(section.elements), n_base=base.fine.elements, n_fine=fine.fine.elements,
                It=it, Iw=iw, It_base=base.It/1e4,
                Iw_base=None if iw is None else base.Iomega/1e6,
                mesh_It_pct=pct(it, base.It/1e4),
                mesh_Iw_pct=pct(iw, None if iw is None else base.Iomega/1e6),
                ref_It=jt, ref_Iw=jw, fem_It_pct=pct(it,jt), fem_Iw_pct=pct(iw,jw),
                ref_area_pct=pct(section.get_area(),area), residual=fine.fine.residual)


extras = {"100×100×7":"angle", "100×63×8":"angle_u", "10П":"channel", "20П":"channel",
          "30У":"channel", "30Ш2":"ibeam", "40×40×2":"square", "160×80×6":"box", "108×4":"round"}
dimensions = {}


def main():
    with (ROOT / "reference.tsv").open(encoding="utf-8") as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    for row in rows:
        dims = tuple(float(row[k]) for k in KEYS)
        assert dimensions.setdefault(row["profile"], dims) == dims
    with (ROOT / "comparison.csv").open("w", newline="", encoding="utf-8-sig") as f:
        writer = None
        for row in rows + [dict(profile=k, source="FEM", reference="") for k in extras if k not in dimensions]:
            result = calculate(row["profile"])
            jt = float(row["It_cm4"]) if "It_cm4" in row else None
            jw = float(row["Iw_cm6"]) if "Iw_cm6" in row else None
            data = dict(**result, source=row["source"], reference=row["reference"],
                        table_It=jt, table_Iw=jw, table_It_pct=pct(result["It"],jt),
                        table_Iw_pct=pct(result["Iw"],jw))
            if writer is None:
                writer = csv.DictWriter(f, fieldnames=data.keys(), delimiter=";")
                writer.writeheader()
            writer.writerow(data)
            f.flush()


if __name__ == "__main__":
    main()
