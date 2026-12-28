from math import pi

import numpy as np
import pytest

import rconcrete_sections as rs


def test_catalog():
    beams = rs.catalog("ibeam")
    assert len(beams) == next(f.count for f in rs.families() if f.key == "ibeam")
    frame = beams[:3].to_dataframe(include_properties=True)
    assert frame["A"].iloc[0] == pytest.approx(beams[0].properties().A)
    p = rs.profile("ibeam", "30б1")
    assert p.name == "30Б1"
    assert p.dimensions["h"] == 298
    assert len(p.rectangles()) == 7
    custom = rs.parametric("ibeam", **p.dimensions)
    assert p.properties() == custom.properties()
    assert p.properties().A > p.properties(simplified=True).A


@pytest.mark.parametrize("kind,dims,n", [
    ("tee", dict(b=100, h=120, s=6, t=10, R=6, r=2), 4),
    ("ibeam", dict(b=100, h=120, s=6, t=10), 7),
    ("channel", dict(b=100, h=120, s=6, t=10), 5),
    ("angle", dict(b=70, h=90, t=8), 3),
    ("box", dict(b=100, h=120, t=6, R=12), 8),
])
def test_blocks(kind, dims, n):
    p = rs.parametric(kind, **dims)
    assert len(p.rectangles()) == n
    area = sum((x1-x)*(z1-z) for (x, z), (x1, z1) in p.rectangles())
    assert p.properties(simplified=True).A == pytest.approx(area)


def test_contour_and_units():
    tube = rs.profile("box", "160x80x6")
    outer, holes = tube.contour(angle_step=2).arrays()
    assert np.array_equal(outer[0], outer[-1])
    assert len(holes) == 1
    assert rs.properties(outer, holes).A == pytest.approx(tube.properties().A, rel=1e-4)
    rect = rs.standard("rectangle", b=20, h=40)
    g = rect.properties(angle=90, center=(2, 5))
    assert (g.yc, g.zc) == pytest.approx((2, 5))
    assert g.Wy == pytest.approx(40*20**2/6)
    assert g.Wz == pytest.approx(20*40**2/6)
    assert rs.standard("circle", d=20).torsion().It == pytest.approx(pi*5000)


def test_warping():
    tee = rs.parametric("tee", b=90, h=140, s=8, t=10)
    t = tee.torsion(elements=600)
    assert t.Iomega > 0 and t.It > 0
    assert t.change_It == pytest.approx(abs(t.coarse.It - t.It) / t.It)
    t2 = rs.torsion(tee.contour().outer, open_profile=True, elements=600)
    assert t2.Iomega == pytest.approx(t.Iomega)
    assert rs.torsion(tee.contour().outer, elements=600).Iomega is None


def test_bad_input():
    with pytest.raises(ValueError):
        rs.standard("rectangle", b=10, h=10, d=3)
    with pytest.raises(ValueError):
        rs.parametric("angle", b=10, h=20, t=11)
    with pytest.raises(ValueError):
        rs.properties([[0, 0], [1, 1], [1, 0], [0, 1]])
    with pytest.raises(ValueError):
        rs.profile("ibeam", "unknown")


def test_subclasses():
    assert sum(s.count for s in rs.subclasses("ibeam")) == len(rs.catalog("ibeam"))
    wide = rs.catalog("ibeam", subclass="ш")
    assert len(wide) == 74
    assert set(wide.to_dataframe()["subclass"]) == {"Ш"}
    columns = rs.catalog("ibeam", subclass="К")
    assert len(columns) == 89
    assert all("ДК" not in p.name for p in columns)
    assert rs.profile("channel", "16аП").subclass == "П"
    assert rs.profile("channel", "30Сб").subclass == "С"
    assert rs.subclasses("box") == ()
    assert rs.catalog("round")[0].subclass is None
    assert rs.standard("rectangle", b=20, h=10).subclass is None
    with pytest.raises(ValueError):
        rs.catalog("channel", subclass="Ш")


def test_precomputed():
    p = rs.profile("ibeam", "30Б1")
    stored = p.precomputed()
    assert stored.nu == 0 and stored.target == 5000
    direct = p.shear(nu=stored.nu)
    # Refinement can choose different triangles on different platforms.
    # Check both meshes against the requested resolution, then compare solutions.
    for count in (direct.torsion.elements, stored.elements):
        assert abs(count - stored.target) <= 0.05 * stored.target
    assert stored.It == pytest.approx(direct.torsion.It)
    assert stored.Iomega is not None and direct.torsion.Iomega is not None
    assert stored.Iomega == pytest.approx(direct.torsion.Iomega)
    assert stored.It != p.precomputed(simplified=True).It
    assert stored.Asy * stored.Cyy == pytest.approx(1)
    assert stored.kappa_y == pytest.approx(direct.kappa_y)
    assert stored.kappa_z == pytest.approx(direct.kappa_z)
    assert rs.standard("rectangle", b=140, h=200).precomputed().kappa_z == pytest.approx(5/6)
    assert rs.standard("rectangle", b=141, h=200).precomputed() is None
    assert rs.parametric("ibeam", **p.dimensions).precomputed() is None
    assert rs.catalog("round")[0].precomputed().Iomega is None
    assert rs.catalog("round")[0].precomputed(simplified=True) is None


def test_precomputed_table():
    beams = rs.catalog("ibeam")[:5]
    frame = beams.to_dataframe(include_precomputed=True, include_properties=True, simplified=True)
    assert frame["It"].tolist() == [p.precomputed(simplified=True).It for p in beams]
    assert frame["A"].iloc[0] == beams[0].properties(simplified=True).A
    assert "It" not in beams.to_dataframe()
    missing = rs.catalog("round")[:3].to_dataframe(include_precomputed=True, simplified=True)
    assert missing["It"].isna().all()


def test_catalog_identity():
    info = next(c for c in rs.catalogs() if c.id == "gost-35087-2024-beam")
    assert info.family == "ibeam"
    assert len(rs.catalog(info.family, catalog_id=info.id)) == info.count
    assert rs.profile(info.family, "30Ш1", catalog_id=info.id).subclass == "Ш"
    assert rs.subclasses(info.family, catalog_id=info.id) == rs.subclasses(info.family)
    with pytest.raises(ValueError):
        rs.profile("channel", "5У", catalog_id=info.id)


def test_poisson_table():
    p = rs.profile("ibeam", "30Б1")
    assert rs.CATALOG_NU == (0., .1, .2, .3, .4, .5)
    series = [p.precomputed(nu=nu) for nu in rs.CATALOG_NU]
    assert [v.nu for v in series] == list(rs.CATALOG_NU)
    assert len({v.It for v in series}) == len({v.Iomega for v in series}) == 1
    assert series[0].kappa_y != series[-1].kappa_y
    assert p.precomputed(nu=.35) is None
    assert p.precomputed(nu=.1 + .2) == series[3]
    assert rs.catalog("ibeam")[:4].to_dataframe(include_precomputed=True,nu=.4)["nu"].eq(.4).all()
    assert p.shear(nu=.5, elements=400).nu == .5


def test_standard_selection():
    beam = rs.profile(family="ibeam", standard="gost-35087-2024", name="30Б1")
    info = next(c for c in rs.catalogs("ibeam") if c.primary)
    assert beam.catalog_id == info.id == "gost-35087-2024-beam"
    assert info.standard == beam.standard and info.table == "1"
    assert rs.profile("ibeam", "30Б1", standard=info.standard).precomputed() == beam.precomputed()
    assert len(rs.catalog("ibeam", standard=info.standard_id, subclass="Ш")) == 74
    assert rs.subclasses("ibeam", standard=info.standard_id) == rs.subclasses("ibeam")
    assert next(c for c in rs.catalogs("round") if c.primary).revision == 3
    assert rs.standard("rectangle", b=20, h=10).catalog_id is None
    with pytest.raises(ValueError):
        rs.profile("channel", "20П", standard=info.standard_id)
    with pytest.raises(ValueError):
        rs.catalog("ibeam", standard=info.standard, catalog_id=info.id)


def test_new_catalogues():
    assert len(rs.catalog("round", standard="gost-8732-78")) == 1793
    assert len(rs.catalog("ibeam", standard="gost-26020-83")) == 91
    assert len(rs.catalog("ibeam", standard="sto-aschm-20-93")) == 76
    beam = rs.profile("ibeam", "30Б1", standard="gost-26020-83")
    for info in rs.catalogs():
        first = rs.catalog(info.family, catalog_id=info.id)[0]
        for nu in rs.CATALOG_NU:
            assert first.precomputed(nu=nu).It > 0
    assert beam.precomputed().Iomega > 0
    assert beam.precomputed(simplified=True).It > 0
    assert beam.precomputed().It != rs.profile("ibeam", "30Б1").precomputed().It
    short = rs.profile("channel_bent_unequal", "43×106×32×3 · Т2")
    assert short.dimensions["b1"] == 32
    assert len(short.rectangles()) == 5
    pile = rs.profile("sheet_pile", "Л5-УМ")
    assert pile.precomputed().Iomega > 0
    assert pile.precomputed(simplified=True) is None
    assert pile.dimensions["pitch"] == 506
    assert pile.properties().A == pytest.approx(14510, rel=0.002)


def test_pile_template_and_mechanics():
    for name, area in [("Л4", 9447.643543), ("Л5", 12757.242173)]:
        p = rs.profile("sheet_pile", name, standard="tu-u-27-1-26524137-1375-2008")
        assert p.calculation_status == "current"
        assert p.properties().A == pytest.approx(area, abs=1e-4)
        assert p.dimensions["heel"] > 0
        assert p.precomputed(nu=0.3).It > 0
