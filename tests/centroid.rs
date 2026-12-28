use rconcrete_sections::{
    rcs::Program,
    rolled::{
        Family,
        Representation::{Original, Simplified},
    },
};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-10 * b.abs().max(1.), "{a} != {b}");
}
fn point(p: [f64; 2], q: [f64; 2]) {
    near(p[0], q[0]);
    near(p[1], q[1]);
}

const TRIANGLE: &str = r"\parameters{b,h}
\begin{outline}
  \moveto{0}{0}
  \lineto{b}{0}
  \lineto{b/2}{h}
  \closepath
\end{outline}";

#[test]
fn exact_expressions_auto_and_placement() {
    let manual = Program::parse(&format!("{TRIANGLE}\n\\centroid{{b/2}}{{h/3}}")).unwrap();
    let auto = Program::parse(&format!("{TRIANGLE}\n\\centroid{{auto}}")).unwrap();
    let args = [145., 200.];
    let d = manual.evaluate(&args, Original).unwrap();
    point(d.source_origin, [72.5, 200. / 3.]);
    assert_eq!(d.outline, auto.evaluate(&args, Original).unwrap().outline);
    let g = d.outline.properties().unwrap();
    point(g.centroid, [0.; 2]);
    near(g.inertia[0], 145. * 200_f64.powi(3) / 36.);
    near(g.inertia[1], 200. * 145_f64.powi(3) / 48.);
    point(
        d.placed([400., -58.], 37.)
            .unwrap()
            .properties()
            .unwrap()
            .centroid,
        [400., -58.],
    );
}

#[test]
fn offset_hole_dimensions_and_blocks_share_one_origin() {
    let src = r"\parameters{w}
\begin{outline}
\rectangle{20}{10}{20+w}{70}
\end{outline}
\centroid{auto}
\begin{hole}
\rectangle{30}{20}{50}{40}
\end{hole}
\begin{simplified}
\rectangle{20}{10}{20+w}{20}
\rectangle{20}{20}{30}{40}
\rectangle{50}{20}{20+w}{40}
\rectangle{20}{40}{20+w}{70}
\end{simplified}
\begin{dimensions}
\dimension[above]{20}{70}{20+w}{70}{w}
\end{dimensions}";
    let d = Program::parse(src)
        .unwrap()
        .evaluate(&[100.], Simplified)
        .unwrap();
    let cy = (6000. * 70. - 400. * 40.) / 5600.;
    let cz = (6000. * 40. - 400. * 30.) / 5600.;
    point(d.source_origin, [cy, cz]);
    let g = d.outline.properties().unwrap();
    near(g.area, 5600.);
    point(g.centroid, [0.; 2]);
    point(d.outline.holes[0][0].controls()[0], [30. - cy, 20. - cz]);
    point(d.dimensions[0].a, [20. - cy, 70. - cz]);
    point(d.dimensions[0].b, d.blocks[3][1]);
    near(d.dimensions[0].value, 100.);
    point(d.blocks[0][0], g.bounds[0]);
}

#[test]
fn centroid_far_from_zero_keeps_fractional_part() {
    let shifted = TRIANGLE.replace(
        "\\begin{outline}",
        "\\translate{1e12}{-1e12}\n\\begin{outline}",
    );
    let eval = |s: &str| {
        Program::parse(&format!("{s}\n\\centroid{{auto}}"))
            .unwrap()
            .evaluate(&[145., 200.], Original)
            .unwrap()
            .outline
    };
    assert_eq!(eval(TRIANGLE), eval(&shifted));
}
#[test]
fn original_and_simplified_center_independently() {
    let p = Family::Channel.find("30Сб").unwrap();
    let mut coords = Vec::new();
    for form in [Original, Simplified] {
        let d = p.source_drawing(form).unwrap();
        assert_eq!(d.source_origin, [0.; 2]);
        let old = d.outline.properties().unwrap();
        let centered = p.drawing(form).unwrap();
        point(centered.source_origin, old.centroid);
        coords.push(centered.source_origin[0]);
        let now = centered.outline.properties().unwrap();
        point(now.centroid, [0.; 2]);
        near(now.area, old.area);
        near(now.inertia[0], old.inertia[0]);
        near(now.inertia[1], old.inertia[1]);
    }
    assert!((coords[0] - coords[1]).abs() > 1e-5);
}
#[test]
fn wrong_or_duplicate_centroid_is_rejected() {
    let src = format!("{TRIANGLE}\n\\centroid{{b/2}}{{h/2}}");
    let err = Program::parse(&src)
        .unwrap()
        .evaluate(&[100., 200.], Original)
        .err()
        .unwrap();
    assert!(
        err.contains("Строка 8") && err.contains("по контуру"),
        "{err}"
    );
    for invalid in [
        format!("{src}\n\\centroid{{auto}}"),
        format!("{TRIANGLE}\n\\centroid{{bad}}"),
        TRIANGLE.replace("\\closepath", "\\centroid{auto}\n\\closepath"),
    ] {
        assert!(Program::parse(&invalid).is_err());
    }
}

#[test]
fn omitted_centroid_keeps_origin_and_computed_properties() {
    let program = Program::parse(TRIANGLE).unwrap();
    assert!(!program.has_centroid());
    let drawing = program.evaluate(&[100., 200.], Original).unwrap();
    point(drawing.source_origin, [0., 0.]);
    point(
        drawing.outline.properties().unwrap().centroid,
        [50., 200. / 3.],
    );
    assert_eq!(
        drawing.outline,
        program
            .evaluate_source(&[100., 200.], Original)
            .unwrap()
            .outline
    );
}
