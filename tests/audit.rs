use rconcrete_sections::{
    rcs::Program,
    rolled::{
        Family,
        Representation::{Original, Simplified},
    },
    CacheStatus, CalculationRecipe, DATASETS,
};

fn model(outer: &str, holes: &[&str], blocks: &str) -> Program {
    let mut src = format!("\\parameters{{b}}\n\\begin{{outline}}\n{outer}\n\\end{{outline}}\n");
    for hole in holes {
        src.push_str(&format!("\\begin{{hole}}\n{hole}\n\\end{{hole}}\n"));
    }
    if !blocks.is_empty() {
        src.push_str(&format!(
            "\\begin{{simplified}}\n{blocks}\n\\end{{simplified}}\n"
        ));
    }
    Program::parse(&src).unwrap()
}
const RECT: &str = r"\rectangle{0}{0}{b}{100}";
#[test]
fn topology_before_area_or_placement() {
    for holes in [
        vec![r"\rectangle{110}{45}{120}{55}"],
        vec![r"\rectangle{95}{45}{105}{55}"],
        vec![r"\rectangle{90}{45}{100}{55}"],
        vec![r"\rectangle{40}{40}{60}{60}", r"\rectangle{45}{45}{55}{55}"],
        vec![r"\rectangle{45}{45}{55}{55}", r"\rectangle{50}{45}{60}{55}"],
        vec![r"\circle{40}{45}{10}", r"\circle{60}{45}{10}"],
        vec![r"\ellipse{50}{94}{10}{6}"],
    ] {
        let p = model(RECT, &holes, "");
        for d in [
            p.evaluate_source(&[100.], Original),
            p.evaluate(&[100.], Original),
        ] {
            assert!(d.err().unwrap().contains("Отверст"), "{holes:?}");
        }
    }
    let valid = model(RECT, &[r"\rectangle{45}{45}{55}{55}"], "")
        .evaluate_source(&[100.], Original)
        .unwrap();
    assert_eq!(valid.outline.properties().unwrap().area, 9900.);
    let crossed = model(
        r"\moveto{0}{0}
\lineto{10}{10}
\lineto{0}{10}
\lineto{30}{0}
\closepath",
        &[],
        "",
    );
    assert!(crossed.evaluate_source(&[100.], Original).is_err());
}
#[test]
fn contact_between_sample_points() {
    let outer = r"\circle{0}{0}{50}";
    // Non-axial tangency at (30,40), then a real clearance of 0.001 mm.
    let p = model(outer, &[r"\circle{24}{32}{b}"], "");
    assert!(p.evaluate(&[10.], Original).is_err());
    assert!(p.evaluate(&[9.999], Original).is_ok());
    let arc = r"\moveto{-50}{0}
\arc{0}{50}{50}{0}
\closepath";
    let p = model(arc, &[r"\circle{24}{32}{b}"], "");
    assert!(p.evaluate(&[10.], Original).is_err());
    assert!(p.evaluate(&[9.999], Original).is_ok());
}
#[test]
fn verify_whole_partition() {
    for s in [
        r"\rectangle{1}{0}{101}{100}",
        r"\rectangle{0}{0}{50}{100}
\rectangle{49}{0}{99}{100}",
        r"\rectangle{0}{0}{99}{100}",
    ] {
        assert!(model(RECT, &[], s).evaluate(&[100.], Simplified).is_err());
    }
    assert!(model(
        RECT,
        &[],
        r"\rectangle{0}{0}{50}{100}
\rectangle{50}{0}{100}{100}"
    )
    .evaluate(&[100.], Simplified)
    .is_ok());
}
#[test]
fn check_recipe_and_datasets() {
    let current = CalculationRecipe::current();
    for field in ["format", "geometry", "mesh", "torsion", "shear"] {
        let mut v = serde_json::to_value(&current).unwrap();
        v["versions"][field] = serde_json::json!(999);
        assert_ne!(
            serde_json::from_value::<CalculationRecipe>(v).unwrap(),
            current
        );
    }
    for dataset in DATASETS {
        assert_ne!(dataset.status, CacheStatus::Stale, "{}", dataset.id);
    }
}
#[test]
fn piles_from_dxf() {
    let c = Family::SheetPile
        .by_standard("tu-u-27-1-26524137-1375-2008")
        .unwrap();
    // Areas from the DXF polyline shoelace sum plus signed arc segments.
    for (name, area) in [("Л4", 9447.64354257405), ("Л5", 12757.242172573102)] {
        let p = c.find(name).unwrap();
        let g = p
            .outline([0.; 2], 0., Original)
            .unwrap()
            .properties()
            .unwrap();
        assert!((g.area - area).abs() < 0.0001);
        assert!(g.centroid[0].abs() < 1e-8);
        assert!(p.drawing(Simplified).is_err());
        #[cfg(feature = "precomputed")]
        for nu in rconcrete_sections::CATALOG_NU {
            let m = p.precomputed_at(Original, nu).unwrap();
            assert!(m.it > 0. && m.i_omega.unwrap() > 0.);
        }
    }
}
