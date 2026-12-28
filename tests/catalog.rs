use rconcrete_sections::{
    rolled::{
        Family,
        Representation::{Original, Simplified},
    },
    Curve, Outline,
};
use std::f64::consts::PI;

fn near(value: f64, expected: f64) {
    assert!(
        (value - expected).abs() <= 1e-7 * expected.abs().max(1.),
        "{value} != {expected}"
    );
}

#[test]
fn catalog_geometry_and_rectangular_decompositions() {
    let expected = [
        (Family::Beam, 357, 7),
        (Family::Channel, 78, 5),
        (Family::Equal, 89, 3),
        (Family::Unequal, 62, 3),
        (Family::Square, 155, 8),
        (Family::Rect, 422, 8),
        (Family::Round, 1293, 0),
        (Family::BentChannel, 307, 5),
        (Family::BentUnequalChannel, 116, 5),
        (Family::BentEqual, 29, 3),
        (Family::BentUnequal, 22, 3),
        (Family::SheetPile, 1, 0),
    ];
    assert!(Family::ALL.len() >= expected.len());
    for (family, count, blocks) in expected {
        let catalog = family.profiles();
        assert_eq!(catalog.len(), count);
        for p in catalog {
            let nominal = p.outline([0., 0.], 0., Original).unwrap();
            let props = nominal.properties().unwrap();
            assert!(props.area > 0. && props.principal[1] > 0.);
            let [b, h] = p.size();
            near(props.bounds[1][0] - props.bounds[0][0], b);
            near(props.bounds[1][1] - props.bounds[0][1], h);
            let rotated = p
                .outline([130., -47.], 23., Original)
                .unwrap()
                .properties()
                .unwrap();
            near(props.area, rotated.area);
            near(props.principal[0], rotated.principal[0]);
            near(props.principal[1], rotated.principal[1]);
            let cells = p.rectangles();
            assert_eq!(cells.len(), blocks);
            if family == Family::SheetPile {
                assert!(p.outline([0.; 2], 0., Simplified).is_err());
                continue;
            }
            if family == Family::Round {
                let r = h / 2.;
                near(props.area, PI * (r * r - (r - p.t).powi(2)));
                near(props.inertia[0], PI * (r.powi(4) - (r - p.t).powi(4)) / 4.);
                assert!(p.outline([0.; 2], 0., Simplified).is_err());
                continue;
            }
            let mut area = 0.;
            for (i, &[lo, hi]) in cells.iter().enumerate() {
                assert!(lo[0] < hi[0] && lo[1] < hi[1]);
                area += (hi[0] - lo[0]) * (hi[1] - lo[1]);
                for &[a, b] in &cells[..i] {
                    assert!((0..2).any(|axis| b[axis] <= lo[axis] || hi[axis] <= a[axis]));
                }
            }
            near(
                p.outline([0.; 2], 0., Simplified)
                    .unwrap()
                    .properties()
                    .unwrap()
                    .area,
                area,
            );
        }
    }
}

#[test]
fn catalog_symmetry_in_local_axes() {
    for catalog in rconcrete_sections::rolled::CATALOGS {
        for p in catalog.profiles() {
            for form in [Original, Simplified] {
                if form == Simplified && !p.form().unwrap().program().unwrap().has_blocks() {
                    continue;
                }
                let g = p.outline([0.; 2], 0., form).unwrap().properties().unwrap();
                let [y, z] = g.centroid;
                let yz = g.inertia[2];
                // У равнополочного уголка ось симметрии диагональная.
                if matches!(
                    p.family,
                    Family::Equal
                        | Family::Unequal
                        | Family::BentEqual
                        | Family::BentUnequal
                        | Family::BentUnequalChannel
                ) {
                    assert_ne!(yz, 0., "{} {form:?}", p.name);
                    if matches!(p.family, Family::Equal | Family::BentEqual) {
                        near(g.inertia[0], g.inertia[1]);
                    }
                    continue;
                }
                let centered = p.form().unwrap().centered;
                if centered[0] || centered[1] {
                    assert_eq!(yz, 0., "{} {form:?}", p.name);
                }
                if centered[0] {
                    assert!(y.abs() < 1e-10, "{} {form:?} yc={y}", p.name);
                }
                if centered[1] {
                    assert!(z.abs() < 1e-10, "{} {form:?} zc={z}", p.name);
                }
            }
        }
    }
}

#[test]
fn lookup_and_validation() {
    let beam = Family::Beam.find(" 10б1 ").unwrap();
    let props = beam
        .outline([0.; 2], 0., Original)
        .unwrap()
        .properties()
        .unwrap();
    near(props.area, 1032.32195997);
    near(props.inertia[0], 1710121.29244);
    near(props.inertia[1], 159186.82207);
    assert_eq!(Family::Square.find("40 x 40 х 2").unwrap().name, "40×40×2");
    let header = Family::Square.tsv().lines().next().unwrap();
    let line = Family::Square.tsv().lines().nth(1).unwrap();
    let other = line.replace('×', "x");
    for bad in [
        format!("{header}\n{line}\n{other}"),
        format!("{header}\n{line}\t0"),
        format!("{header}\nA\tNaN\t40\t2\t2\t4\t2\t0"),
        format!("{header}\nA\t40\t40\t2\t2\t4\t0\t0"),
        format!("{header}\nA\t40\t40\t2\t2\t22\t20\t0"),
    ] {
        assert!(Family::Square.parse(&bad).is_err());
    }
}

#[test]
fn open_contour_rejected_and_arc_orientation_independent() {
    let a = [10., 0.];
    let b = [-10., 0.];
    for (u, v) in [(a, b), (b, a)] {
        let mut shape = Outline {
            outer: vec![Curve::Arc([u, [0., 10.], v])],
            holes: vec![],
        };
        assert!(shape.properties().is_err());
        shape.outer.push(Curve::Line([v, u]));
        let p = shape.properties().unwrap();
        near(p.area, 50. * PI);
        near(p.centroid[1], 40. / (3. * PI));
        near(p.inertia[1], 1250. * PI);
    }
}

#[test]
fn profiles_by_subclass() {
    for f in Family::ALL {
        let classes = f.subclasses();
        let counts: Vec<_> = classes
            .iter()
            .map(|c| (c.code, c.profiles().count()))
            .collect();
        let expected: &[(&str, usize)] = match f {
            Family::Beam => &[
                ("Б", 49),
                ("Ш", 74),
                ("К", 89),
                ("С", 14),
                ("ДБ", 77),
                ("ДК", 37),
                ("У", 17),
            ],
            Family::Channel => &[("У", 18), ("П", 18), ("Э", 16), ("Л", 9), ("С", 17)],
            Family::BentChannel => &[("1", 173), ("2", 134)],
            Family::BentUnequalChannel => &[("1", 58), ("2", 58)],
            Family::BentEqual => &[("1", 19), ("2", 10)],
            Family::BentUnequal => &[("1", 13), ("2", 9)],
            _ => &[],
        };
        if !expected.is_empty() {
            assert_eq!(counts, expected);
        }
        if !classes.is_empty() {
            assert_eq!(
                counts.iter().map(|(_, n)| n).sum::<usize>(),
                f.profiles().len()
            )
        }
        for p in f.profiles() {
            assert_eq!(p.subclass().is_none(), classes.is_empty(), "{}", p.name);
        }
    }
    for (name, code) in [("16аУ", "У"), ("18аП", "П"), ("14Са", "С"), ("30Сб", "С")] {
        assert_eq!(
            Family::Channel.find(name).unwrap().subclass().unwrap().code,
            code
        );
    }
    let beam = Family::Beam.find("13С1").unwrap().subclass().unwrap();
    let channel = Family::Channel.find("8С").unwrap().subclass().unwrap();
    assert_ne!(beam, channel);
}

#[cfg(feature = "precomputed")]
#[test]
fn stored_values_require_the_same_section_and_form() {
    let beam = Family::Beam.find("30Б1").unwrap();
    let v = beam.precomputed(Original).unwrap();
    // Independent sectionproperties reference, see verification/comparison.csv.
    assert!((v.it / 85180.55 - 1.).abs() < 0.001);
    assert!(v.i_omega.is_some());
    assert_ne!(v.it, beam.precomputed(Simplified).unwrap().it);
    let mut modified = beam.clone();
    modified.root += 0.1;
    assert!(modified.precomputed(Original).is_none());
    let tube = &Family::Round.profiles()[0];
    assert_eq!(tube.precomputed(Original).unwrap().i_omega, None);
    assert!(tube.precomputed(Simplified).is_none());
}

#[test]
fn standards_are_scoped_by_family() {
    let square = Family::Square.by_standard("gost-30245-2003").unwrap();
    let rect = Family::Rect.by_standard("ГОСТ 30245-2003").unwrap();
    assert_eq!(square.standard_id, rect.standard_id);
    assert_ne!(square.id, rect.id);
    assert!(Family::Beam.by_standard(square.standard_id).is_none());
    for catalog in rconcrete_sections::rolled::CATALOGS {
        let selected = catalog.family.by_standard(catalog.standard_id).unwrap();
        assert_eq!(selected.id, catalog.id);
        let key = catalog.profiles()[0].mechanics_key(Original).unwrap();
        let dataset = key.dataset().unwrap();
        assert_eq!(format!("{}/geometry.tsv", dataset.folder), selected.file);
        assert!(dataset
            .folder
            .ends_with(&format!("/{}", selected.standard_id)));
        assert!(catalog
            .subclasses
            .iter()
            .all(|s| s.catalog_id == catalog.id));
    }
}

#[test]
fn larssen_nominal_geometry() {
    let p = Family::SheetPile.find("Л5-УМ").unwrap();
    let contour = p.outline([0.; 2], 0., Original).unwrap();
    let g = contour.properties().unwrap();
    let depth = p.h / 2. - g.centroid[1];
    assert!((g.area - 14510.).abs() < 29.);
    assert!((depth - 75.8).abs() < 0.1);
    assert_eq!(contour.outer.len(), 32);
}

#[test]
fn secondary_catalogues_and_bend_radii() {
    for (f, standard, expected) in [
        (Family::Beam, "gost-26020-83", 91),
        (Family::Beam, "sto-aschm-20-93", 76),
        (Family::Square, "gost-32931-2015", 415),
        (Family::Rect, "gost-32931-2015", 882),
        (Family::Round, "gost-32931-2015", 353),
        (Family::Round, "gost-8732-78", 1793),
    ] {
        let c = f.by_standard(standard).unwrap();
        assert_eq!(c.profiles().len(), expected);
        assert!(!c.primary);
    }
    let ch = Family::BentUnequalChannel.find("43×106×32×3 · Т2").unwrap();
    let g = ch
        .outline([0.; 2], 0., Original)
        .unwrap()
        .properties()
        .unwrap();
    let t = ch.t;
    let a = t * (ch.h + ch.b + ch.extra["b1"] - 2. * t - (4. - PI) * (ch.root + t / 2.));
    near(g.area, a);
    let mut edited = ch.clone();
    edited.extra.insert("b1".into(), 33.);
    assert_ne!(ch.mechanics_key(Original), edited.mechanics_key(Original));
    edited.extra.clear();
    assert!(edited.outline([0.; 2], 0., Original).is_err());
}
