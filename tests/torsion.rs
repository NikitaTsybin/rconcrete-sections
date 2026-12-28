#![cfg(feature = "torsion")]
use rconcrete_sections::{
    rolled::{Family, Representation::*},
    Outline, Parametric, Shape,
    Standard::*,
};
use std::f64::consts::PI;

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual / expected - 1.).abs() < tolerance,
        "{actual} vs {expected}"
    );
}

#[test]
fn analytical_limits() {
    for (s, it) in [
        (Circle { d: 20. }, PI * 5000.),
        (Ellipse { b: 20., h: 20. }, PI * 5000.),
        (Annulus { d: 20., t: 2. }, PI * (1e4 - 8_f64.powi(4)) / 2.),
        (Rectangle { b: 1., h: 1. }, 0.140577014955),
    ] {
        let t = Shape::Standard(s).torsion(Original, 200).unwrap();
        close(t.result.it, it, 1e-9);
        assert!(t.result.i_omega.is_none() && t.coarse.is_none());
    }
}

#[test]
fn numerical_against_known_shapes() {
    for s in [
        Rectangle { b: 150., h: 60. },
        Ellipse { b: 80., h: 40. },
        Annulus { d: 50., t: 5. },
    ] {
        let shape = Shape::Standard(s);
        let reference = shape.torsion(Original, 800).unwrap().result;
        let outline = shape.outline([120., -80.], 23., Original).unwrap();
        let t = outline.torsion_fem(false, 800).unwrap();
        assert!(t.coarse.is_some());
        assert!(t.result.residual <= 1e-9);
        assert!(t.result.area_difference.abs() < 0.001);
        assert!(t.result.i_omega.is_none());
        close(t.result.it, reference.it, 0.005);
    }
}

#[test]
fn open_profile_similarity() {
    let shape = Shape::Rolled(Family::Beam.find("30Б1").unwrap().clone());
    let mut outline = shape.outline([0.; 2], 0., Simplified).unwrap();
    let t = outline.torsion_fem(true, 800).unwrap().result;
    assert!(t.i_omega.unwrap() > 0.);
    for edge in &mut outline.outer {
        edge.map(|[y, z]| [50. - 2. * z, 100. + 2. * y]);
    }
    let large = outline.torsion_fem(true, 800).unwrap().result;
    close(large.it, 16. * t.it, 0.015);
    close(large.i_omega.unwrap(), 64. * t.i_omega.unwrap(), 0.015);
}

#[test]
fn thin_ibeam_warping_approaches_midline_solution() {
    let (b, h, s, t) = (100., 200., 2., 3.);
    let shape = Shape::Parametric(Parametric::IBeam {
        b,
        h,
        s,
        t,
        root: 0.,
        toe: 0.,
        slope: 0.,
    });
    let result = shape.torsion(Original, 1600).unwrap().result;
    let thin = t * b.powi(3) * (h - t).powi(2) / 24.;
    close(result.i_omega.unwrap(), thin, 0.03);
}

#[test]
fn invalid_topology_and_parameters() {
    let ring = vec![[0., 0.], [8., 0.], [8., 8.], [0., 8.]];
    let touching = vec![[0., 1.], [2., 1.], [2., 2.], [0., 2.]];
    assert!(Outline::polygon(ring.clone(), vec![touching]).is_err());
    let p = Outline::polygon(ring, vec![vec![[1., 1.], [2., 1.], [2., 2.]]]).unwrap();
    assert!(p.torsion_fem(true, 500).is_err());
    assert!(p.torsion_fem(false, 5).is_err());
    assert!(Shape::Standard(Annulus { d: 10., t: 5. })
        .torsion(Original, 200)
        .is_err());
}

// Независимый МКЭ sectionproperties 3.7.3, см. verification/comparison.csv.
// Допуск 0,1 % служит для регрессии на этой выборке.
#[test]
fn rolled_warping_regression() {
    for (family, name, it_cm4, iw_cm6) in [
        (Family::Beam, "10ДК2", 9.309459, 3232.509),
        (Family::Beam, "30Б1", 8.518055, 91822.825),
        (Family::Channel, "20П", 4.676097, 8582.013),
        (Family::Channel, "30У", 13.113027, 49586.421),
        (Family::Equal, "100×100×7", 2.488178, 16.479889),
    ] {
        let shape = Shape::Rolled(family.find(name).unwrap().clone());
        let t = shape.torsion(Original, 2400).unwrap().result;
        close(t.it / 1e4, it_cm4, 0.001);
        close(t.i_omega.unwrap() / 1e6, iw_cm6, 0.001);
    }
}

#[test]
fn nearly_circular_warping_uses_finer_curves() {
    for a in [5.0_f64, 50.] {
        let b = a * 0.9999;
        let profile = Shape::Standard(Ellipse {
            b: 2. * a,
            h: 2. * b,
        })
        .outline([0.; 2], 0., Original)
        .unwrap();
        let solution = profile.torsion_fem(true, 1250).unwrap().result;
        let reference = PI * (a * b).powi(3) / 24. * ((a * a - b * b) / (a * a + b * b)).powi(2);
        close(solution.i_omega.unwrap(), reference, 0.0001);
        assert!(solution.area_difference.abs() < 1e-5);
        // Explicit chords must not be interpreted as arcs.
        let poly = Outline::polygon(profile.rings(5.).unwrap().remove(0), vec![]).unwrap();
        let result = poly.torsion_fem(true, 1250).unwrap().result;
        assert!(result.area_difference.abs() < 1e-10);
    }
}
