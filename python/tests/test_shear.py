import numpy as np
import pytest

import rconcrete_sections as rs


def test_rectangle_split_and_unequal_partition():
    rect = rs.standard("rectangle", b=100, h=160)
    solid = rect.shear(elements=1200)
    assert solid.nu == 0
    assert solid.kappa_y == pytest.approx(5/6, abs=5e-6)
    assert solid.kappa_z == pytest.approx(5/6, abs=5e-6)
    for b in (40, 50):
        parts = [rs.standard("rectangle", b=b, h=160).contour(center=(-50+b/2, 0)),
                 rs.standard("rectangle", b=100-b, h=160).contour(center=(b/2, 0))]
        split = rs.shear_parts(parts, elements=1200)
        assert [p.A for p in split.parts] == pytest.approx([160*b, 160*(100-b)])
        assert np.allclose(split.compliance, solid.compliance, rtol=1e-5, atol=1e-10)
        assert sum(p.Cyy for p in split.parts) == pytest.approx(1/solid.Asy, rel=1e-5)
        assert sum(p.Czz for p in split.parts) == pytest.approx(1/solid.Asz, rel=1e-5)
        assert split.torsion.It == pytest.approx(solid.torsion.It, rel=2e-5)
    assert solid.coarse.elements < solid.elements


def test_double_beam():
    p = rs.profile("ibeam","30Б1")
    pair = rs.shear_parts([p.contour(2.5, center=(y,0)) for y in (-74.5,74.5)])
    assert len(pair.parts)==2
    assert pair.torsion.Iomega is None
    assert (pair.kappa_y,pair.kappa_z) == pytest.approx((0.393465,0.391289),abs=0.0005)
    assert pair.torsion.It == pytest.approx(55449648.,rel=0.001)
    assert (pair.ys,pair.zs) == pytest.approx((0.,0.),abs=0.01)


def test_holes_and_offset():
    p = rs.profile("box","160x80x6")
    outer,holes = p.contour(2.5, center=(25,-80)).arrays()
    sample = rs.shear(outer,holes,elements=1200)
    assert (sample.ys,sample.zs) == pytest.approx((25,-80),abs=0.005)
    assert sample.Cyz == pytest.approx(0,abs=1e-8)
    assert max(sample.residuals)<1e-9


def test_nonzero_poisson_and_tilt():
    angle=rs.profile("angle_u","100x63x8")
    a=angle.shear(nu=0.3,elements=1200)
    assert (a.Asy,a.Asz) == pytest.approx((412.510,687.513),rel=0.001)
    assert a.Cyz == pytest.approx(0.00010603,rel=0.001)
    b=angle.shear(nu=0.3,elements=1200,center=(5,7),angle=90)
    assert (b.ys,b.zs) == pytest.approx((5-a.zs,7+a.ys),abs=0.01)
    assert b.Cyz == pytest.approx(-a.Cyz,rel=0.001)
    assert b.torsion.Iomega>0


def test_rejects_bad_parts():
    p=rs.standard("rectangle",b=100,h=100)
    for d in (90,110):
        with pytest.raises(ValueError):
            rs.shear_parts([p.contour(),p.contour(center=(d,0))])
    with pytest.raises(ValueError):
        p.shear(nu=0.50001)


def test_trefftz_center_and_rotation():
    section = rs.profile("channel", "20П")
    cached = section.precomputed(nu=0.3)
    zero = section.precomputed(nu=0)
    assert (cached.yt, cached.zt) == (zero.yt, zero.zt)
    assert (cached.yt, cached.zt) == pytest.approx((zero.ys, zero.zs), abs=1e-5)
    assert cached.yt < section.properties().y_min
    turned = section.shear(nu=0.3, center=(30, -40), angle=90, elements=2400)
    dy, dz = turned.torsion.trefftz_offset
    assert (turned.yc + dy, turned.zc + dz) == pytest.approx(
        (30 - cached.zt, -40 + cached.yt), abs=0.02)
