from pathlib import Path

import pytest

import rconcrete_sections as rs


DATA = Path(__file__).resolve().parents[2] / "data"


def test_rcs_template_order_centroid_and_curves():
    code = (DATA / "rolled/angle_equal/geometry.rcs").read_text(encoding="utf-8")
    profile = rs.profile("angle", "100×100×8")
    dims = {k: profile.dimensions[k] for k in ("t", "R", "r", "h", "b")}
    coarse = rs.rcs(code, dims, angle_step=15)
    fine = rs.rcs("\ufeff" + code, dims, angle_step=2)
    assert len(fine.contour.outer) > len(coarse.contour.outer)
    assert fine.properties == coarse.properties
    p = profile.properties()
    assert fine.properties.A == pytest.approx(p.A)
    assert fine.properties.Iyz == pytest.approx(p.Iyz)
    moved = rs.rcs(code, dims, center=(8, 21), angle=90)
    assert (moved.properties.yc, moved.properties.zc) == pytest.approx((8, 21))
    assert moved.properties.Iyz == pytest.approx(-p.Iyz)
    assert rs.rcs(code, dims, simplified=True).properties.A == pytest.approx(8*(200-8))


def test_rcs_parameters_and_default_origin():
    code = r"""
    \parameters{b,h}
    \require{b>0 && h>0}
    \begin{outline}
        \rectangle{0}{0}{b}{h}
    \end{outline}
    """
    g = rs.rcs(code, {"h": 40, "b": 70})
    assert (g.properties.yc, g.properties.zc) == pytest.approx((35, 20))
    for dims in ({"b": 70}, {"b": 70, "h": 40, "x": 1}, {"b": -70, "h": 40}):
        with pytest.raises(ValueError):
            rs.rcs(code, dims)
    with pytest.raises(ValueError):
        rs.rcs(code, {"b": 70, "h": 40}, simplified=True)


def test_mirrored_rcs_pair_with_coordinate_noise():
    code = (DATA / "rolled/angle_equal/geometry.rcs").read_text(encoding="utf-8")
    dims = dict(b=100, h=100, t=8, R=12, r=4)
    g = rs.rcs(code, dims).properties
    right = rs.rcs(code, dims, center=(-g.y_min, -g.z_min), angle_step=2.5).contour
    left = rs.Contour(tuple((-y, z) for y, z in reversed(right.outer)), ())
    pair = rs.shear_parts([left, right], nu=0.3, elements=600)
    assert pair.A == pytest.approx(2*rs.properties(right.outer).A)
    assert abs(pair.yc) < 1e-8
    assert len(pair.parts) == 2
    assert pair.torsion.It > 0
