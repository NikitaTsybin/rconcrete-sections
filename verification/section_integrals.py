"""Independent area integrals for the nominal profiles, in the axes of the source tables."""
import csv
from math import hypot, pi, sqrt
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def rectangle(x0, y0, x1, y1):
    """Return integrals of 1, x, y, y², x² and xy, all relative to the outside corner."""
    a = (x1 - x0) * (y1 - y0)
    x, y = (x0 + x1) / 2, (y0 + y1) / 2
    return (a, a*x, a*y, a*(y*y + (y1-y0)**2/12), a*(x*x + (x1-x0)**2/12), a*x*y)


def corner(x, y, inner, outer, sx=-1, sy=-1):
    """Quarter annulus centred at x,y. Signs select a quadrant."""
    a = pi * (outer**2 - inner**2) / 4
    q = (outer**3 - inner**3) / 3
    d = outer**4 - inner**4
    return (a, a*x + sx*q, a*y + sy*q,
            pi*d/16 + a*y*y + 2*y*sy*q, pi*d/16 + a*x*x + 2*x*sx*q,
            sx*sy*d/8 + a*x*y + (x*sy + y*sx)*q)


def profile(h, b, t, radius, family="angle", short=0):
    """Use rectangles and circular sectors only, no tessellation, meshing or quadrature."""
    r = radius + t
    if family == "tube":
        # In table Б.1 the longer side lies along x. R given here is the inner radius.
        h, b = b, h
        parts = [rectangle(r, 0, b-r, t), rectangle(r, h-t, b-r, h),
                 rectangle(0, r, t, h-r), rectangle(b-t, r, b, h-r)]
        for x, sx in [(r, -1), (b-r, 1)]:
            for y, sy in [(r, -1), (h-r, 1)]:
                parts.append(corner(x, y, radius, r, sx, sy))
    else:
        parts = [corner(r, r, radius, r), rectangle(r, 0, b, t)]
        if family == "channel":
            parts += [rectangle(0, r, t, h-r), corner(r, h-r, radius, r, -1, 1),
                      rectangle(r, h-t, short or b, h)]
        else:
            parts.append(rectangle(0, r, t, h))
    a, qx, qy, jx, jy, jxy = map(sum, zip(*parts))
    x, y = qx/a, qy/a
    ix, iy, ixy = jx-y*qy, jy-x*qx, jxy-x*qy
    half, diff = (ix+iy)/2, hypot((ix-iy)/2, ixy)
    return dict(Ixy=ixy/1e4, A=a/100, m=a*0.00785, x0=x/10, y0=y/10, Ix1=jx/1e4, Iy1=jy/1e4,
                Ix=ix/1e4, Iy=iy/1e4, ix=sqrt(ix/a)/10, iy=sqrt(iy/a)/10,
                Wx=ix/max(y, h-y)/1e3, Wy=iy/max(x, b-x)/1e3,
                Imax=(half+diff)/1e4, Imin=(half-diff)/1e4,
                imax=sqrt((half+diff)/a)/10, imin=sqrt((half-diff)/a)/10,
                tan=abs(ixy)/(half+diff-iy) if family == "angle" else 0)


def independent():
    result = {}
    for folder in (ROOT / "data/rolled").glob("*/*"):
        family = folder.parent.name.split("_")[0]
        if folder.name not in {"gost-19771-93", "gost-19772-93", "gost-8278-83",
                               "gost-8281-80", "gost-32931-2015"}:
            continue
        if folder.parent.name == "tube_round":
            continue
        with (folder / "geometry.tsv").open(encoding="utf-8-sig") as file:
            for row in csv.DictReader(file, delimiter="\t"):
                h, b, t, radius = (float(row[f]) for f in ("h", "b", "s", "R"))
                if family == "tube":
                    assert radius - t >= 0 and min(h, b) >= 2*radius
                    radius -= t
                key = folder.name + "-" + folder.parent.name.replace("_", "-")
                values = profile(h, b, t, radius, family, float(row.get("b1", 0)))
                values["R"] = radius
                result[key, row["name"]] = values
    return result


def radius_check(h, b, t, radius, field, printed, short=0):
    """Prove the discrepancy cannot be removed by choosing a smaller inner radius.

    At fixed sheet thickness A, Q and raw second moments have degrees <= 1, 2 and 3
    in R. Multiplication by A clears the centroid denominator. Equal angles have
    Imin = Ix + Ixy in this orientation. Test positivity on the whole interval
    using the convex hull of a quartic expressed in the Bernstein basis.
    """
    values = []
    for j in range(5):
        d = profile(h, b, t, radius*j/4, "channel" if short else "angle", short)
        if field == "tan":
            # The positive root of (Ix-Iy)u + Ixy(1-u²) = 0 must be below printed-0.01.
            assert d["Ix"] > d["Iy"] and d["Ixy"] < 0
            u = printed - .01
            diff = (d["Ix"] - d["Iy"])*u + d["Ixy"]*(1-u*u)
        elif field == "Imin":
            assert h == b and not short
            diff = d["Ix"] + d["Ixy"] - printed - .01
        else:
            assert field == "Iy"
            diff = d["Iy"] - printed - .01
        values.append(d["A"]*diff)
    # Inverse of the degree-four Bernstein evaluation matrix at j/4.
    a, b1, c, d1, e = values
    coefficients = [a, (-13*a+48*b1-36*c+16*d1-3*e)/12,
                    (13*a-64*b1+120*c-64*d1+13*e)/18,
                    (-3*a+16*b1-36*c+48*d1-13*e)/12, e]
    assert min(coefficients) > 1e-6, coefficients
    return min(coefficients)
