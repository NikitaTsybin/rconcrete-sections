#![cfg(feature = "torsion")]
use rconcrete_sections::{
    rolled::{Family, Representation::Original},
    torsion::shear_parts,
    Outline, Shape, Standard,
};
fn rect(b: f64, h: f64, y: f64, z: f64) -> Outline {
    Shape::Standard(Standard::Rectangle { b, h })
        .outline([y, z], 0., Original)
        .unwrap()
}
fn near(a: f64, b: f64, e: f64) {
    assert!((a - b).abs() < e, "{a} vs {b}, tolerance {e}");
}

#[test]
fn split_integrals_recover_rectangle() {
    let all = rect(100., 160., 0., 0.).shear(1200, 0.).unwrap().result;
    for parts in [
        [rect(50., 160., -25., 0.), rect(50., 160., 25., 0.)],
        [rect(100., 80., 0., -40.), rect(100., 80., 0., 40.)],
        [rect(40., 160., -30., 0.), rect(60., 160., 20., 0.)],
    ] {
        let r = shear_parts(&parts, 1200, 0.).unwrap().result;
        assert_eq!(r.parts.len(), 2);
        for (i, p) in parts.iter().enumerate() {
            near(r.parts[i].area, p.properties().unwrap().area, 1e-6);
            near(r.kappa[i], 5. / 6., 5e-6);
            near(r.shear_areas[i], all.shear_areas[i], 0.08);
            near(r.center[i], 0., 0.001);
        }
        for i in 0..3 {
            near(
                r.parts[0].compliance[i] + r.parts[1].compliance[i],
                all.compliance[i],
                5e-10,
            );
        }
        near(r.torsion.it / all.torsion.it, 1., 2e-5);
    }
}

#[test]
fn disconnected_or_overlapping_rejected() {
    for other in [
        rect(10., 10., 11., 0.),
        rect(10., 10., 10., 10.),
        rect(10., 10., 9., 0.),
    ] {
        assert!(shear_parts(&[rect(10., 10., 0., 0.), other], 400, 0.).is_err());
    }
    for nu in [0.5, -1., f64::NAN] {
        assert!(rect(10., 10., 0., 0.).shear(400, nu).is_err());
    }
}

#[test]
fn asymmetric_rotation_and_shift() {
    let p = Family::Unequal.find("100×63×8").unwrap();
    let a = p
        .outline([0.; 2], 0., Original)
        .unwrap()
        .shear(1500, 0.3)
        .unwrap()
        .result;
    let b = p
        .outline([70., 25.], 90., Original)
        .unwrap()
        .shear(1500, 0.3)
        .unwrap()
        .result;
    near(a.kappa[0], 0.328225, 0.0004);
    near(a.kappa[1], 0.547038, 0.0004);
    near(a.compliance[2], 0.00010603, 2e-7);
    near(a.center[0], -27.25245, 0.012);
    near(a.center[1], -44.46231, 0.012);
    near(b.center[0], 70. - a.center[1], 0.01);
    near(b.center[1], 25. + a.center[0], 0.01);
    near(b.kappa[0], a.kappa[1], 0.0003);
    near(b.compliance[2], -a.compliance[2], 1e-7);
}

#[test]
fn double_beam() {
    let p = Family::Beam.find("30Б1").unwrap();
    for (positions, kappa) in [
        ([[-74.5, 0.], [74.5, 0.]], [0.393465, 0.391289]),
        ([[-20., -149.], [20., 149.]], [0.499072, 0.402296]),
    ] {
        let parts = positions.map(|c| p.outline(c, 0., Original).unwrap());
        let r = shear_parts(&parts, 2400, 0.).unwrap().result;
        for i in 0..2 {
            near(r.kappa[i], kappa[i], 0.001);
            near(r.center[i], 0., 0.03);
        }
    }
}
