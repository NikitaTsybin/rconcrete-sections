"""Reproducible stress tests of the public Python API. All lengths are in mm."""
import csv
from concurrent.futures import ProcessPoolExecutor
from math import cos, sin, pi, hypot
from pathlib import Path
import rconcrete_sections as rs

OUT = Path(__file__).with_name("limits.csv")
FIELDS = ("case parameter n_target sides status elements It It_ref It_pct Iomega "
          "Iomega_ref Iomega_pct ky kz Cyy Czz Cyz ys zs area residual "
          "part_error C_error_pct As_error_pct center_error").split()


def jobs():
    for t in (2., 1., 0.5, 0.2, 0.1, 0.05, 0.01):
        for kind in ("ring", "square"):
            for n in ((1250, 5000) if t >= 0.2 else (5000,)):
                yield kind, t, n, 0
    for sides in (72, 144, 288, 576):
        yield "ring_polygon", 1., 5000, sides
    for delta in (0., 0.0001, 0.001, 0.01):
        for sides in (72, 144, 288, 576):
            yield "ellipse", delta, 5000, sides
        for n in (1250, 10000):
            yield "ellipse", delta, n, 144
    for t in (5., 2., 1.):
        for n in (1250, 5000, 10000):
            yield "angle", t, n, 0
    for length in (10., 1., 0.1, 0.01, 0.001, 0., -0.01):
        for n in ((1250, 5000, 10000) if length > 0 else (1250,)):
            yield "parts", length, n, 0
            if length > 0:
                yield "union", length, n, 0
    for n in (1500, 5000):
        for angle in (0., 17., 37., 64., 123.):
            yield "rotation", angle, n, 0


def ellipse(a, b, m):
    return [(a*cos(2*pi*i/m), b*sin(2*pi*i/m)) for i in range(m)]


def solve(spec):
    case, p, n, sides = spec
    row = dict(case=case, parameter=p, n_target=n, sides=sides, status="ok")
    s = None
    opts = dict(elements=n, nu=0.3)
    try:
        if case.startswith("ring"):
            row["It_ref"] = pi/2 * (50**4 - (50-p)**4)
            if sides:
                s = rs.shear(ellipse(50, 50, sides), [ellipse(50-p, 50-p, sides)], **opts)
            else:
                s = rs.standard("annulus", d=100, t=p).shear(**opts)
        elif case == "square":
            # Single-cell Bredt thin-wall approximation along the midline.
            row["It_ref"] = (100-p)**3*p
            s = rs.parametric("box", b=100, h=100, t=p, R=0).shear(**opts)
        elif case == "ellipse":
            # Diagnostic of the projection of warping onto {1,y,z} on a solid
            # simply connected domain. Not a catalogue open-section designation.
            a, b = 50., 50.*(1-p)
            row["Iomega_ref"] = pi*a**3*b**3/24*((a*a-b*b)/(a*a+b*b))**2
            row["It_ref"] = pi*a**3*b**3/(a*a+b*b)
            tor = rs.torsion(ellipse(a, b, sides), elements=n, open_profile=True).fine
        elif case == "angle":
            tor = rs.parametric("angle", b=100, h=100, t=p, R=0, r=0).torsion(elements=n).fine
        elif case == "rotation":
            s = rs.profile("angle_u", "100×63×8").shear(
                center=(70, 25) if p else (0, 0), angle=p, **opts)
        elif case == "parts":
            part = rs.standard("rectangle", b=50, h=100)
            s = rs.shear_parts([part.contour(center=(-25, -50+p/2)),
                                part.contour(center=(25, 50-p/2))], **opts)
            row["part_error"] = max(abs(sum(getattr(v, k) for v in s.parts) - getattr(s, k))
                                    for k in ("Cyy", "Czz", "Cyz"))
        else:
            assert case == "union"
            h = p/2
            s = rs.shear([(-50, h-100), (0, h-100), (0, -h), (50, -h),
                          (50, 100-h), (0, 100-h), (0, h), (-50, h)], **opts)
        if s is not None:
            tor = s.torsion
            row.update(ky=s.kappa_y, kz=s.kappa_z, Cyy=s.Cyy, Czz=s.Czz,
                       Cyz=s.Cyz, ys=s.ys, zs=s.zs, area=s.A)
        row.update(It=tor.It, Iomega=tor.Iomega, elements=tor.elements,
                   residual=max([tor.residual]+(list(s.residuals) if s else [])))
        for key in ("It", "Iomega"):
            if row.get(key+"_ref"):
                row[key+"_pct"] = 100*(row[key]/row[key+"_ref"]-1)
    except (ValueError, RuntimeError) as e:
        row["status"] = str(e)
    return row


def compare(rows):
    by_key = {(r["case"], r["parameter"], r["n_target"]): r for r in rows}
    for r in rows:
        case, p, n = r["case"], r["parameter"], r["n_target"]
        if r["status"] != "ok":
            continue
        if case == "parts":
            ref = by_key["union", p, n]
            if ref["status"] != "ok":
                continue
            r["It_ref"] = ref["It"]
            r["It_pct"] = 100*(r["It"]/ref["It"]-1)
            u, v, w = ref["Cyy"], ref["Czz"], ref["Cyz"]
            y, z = ref["ys"], ref["zs"]
        elif case == "rotation" and p:
            a = by_key["rotation", 0., n]
            c, s = cos(p*pi/180), sin(p*pi/180)
            x, d, b = a["Cyy"], a["Czz"], a["Cyz"]
            u, v = c*c*x+s*s*d-2*c*s*b, s*s*x+c*c*d+2*c*s*b
            w = c*s*(x-d)+(c*c-s*s)*b
            y, z = 70+c*a["ys"]-s*a["zs"], 25+s*a["ys"]+c*a["zs"]
        else:
            continue
        r["C_error_pct"] = 100*hypot(r["Cyy"]-u, r["Czz"]-v, 2**0.5*(r["Cyz"]-w))/hypot(u, v, 2**0.5*w)
        r["As_error_pct"] = 100*max(abs(u/r["Cyy"]-1), abs(v/r["Czz"]-1))
        r["center_error"] = hypot(y-r["ys"], z-r["zs"])


if __name__ == "__main__":
    with ProcessPoolExecutor(max_workers=2) as pool:
        rows = []
        for r in pool.map(solve, jobs()):
            rows.append(r)
            print(len(rows), r["case"], r["parameter"], r["n_target"], r["status"], flush=True)
    compare(rows)
    with OUT.open("w", newline="", encoding="utf-8-sig") as file:
        writer = csv.DictWriter(file, FIELDS, delimiter=";")
        writer.writeheader()
        writer.writerows(rows)
