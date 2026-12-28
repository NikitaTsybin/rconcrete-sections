use rconcrete_sections::{
    rcs::{Form, Program, FORMS},
    rolled::{
        Representation::{Original, Simplified},
        CATALOGS,
    },
    Curve, Shape, TEMPLATES,
};
#[test]
fn same_form_for_three_beam_standards_and_template() {
    let beam = Form::find("ibeam").unwrap();
    let mut count = 0;
    for c in CATALOGS.iter().filter(|c| c.form == "ibeam") {
        count += 1;
        let p = &c.profiles()[0];
        let dims = beam
            .parameters
            .iter()
            .map(|d| (d.id.to_string(), p.parameter(d.id).unwrap()))
            .collect();
        let other = Shape::from_dimensions("ibeam", dims).unwrap();
        for form in [Original, Simplified] {
            let d = other.drawing(form).unwrap();
            let r = p.drawing(form).unwrap();
            assert_eq!(r.blocks.len(), 7);
            assert_eq!(r.blocks, d.blocks);
            assert_eq!(r.outline, d.outline);
            assert_eq!(d.dimensions[0].value, p.b);
            assert_eq!(d.dimensions[1].value, p.h);
        }
    }
    assert!(count >= 3);
}
#[test]
fn custom_points_arc_scope_and_expressions() {
    let code = r"\parameters{w}
\require{w>0}{Проверьте ширину}
\set{r}{sqrt(w^2)/2}
\point{A}{-r}{0}
\point{B}{r}{0}
\begin{outline}
  \moveto{A}
  \lineto{B}
  \arc{0}{r}{-r}{0}
  \closepath
\end{outline}
\begin{scope}
  \translate{0}{r/2}
  \rotate{90}
  \mirror{z}
  \begin{hole}
    \ellipse{0}{0}{w/10}{w/20}
  \end{hole}
\end{scope}
\begin{dimensions}
  \dimension[below]{A.y}{A.z}{B.y}{B.z}{w}
  \radius{r}{0}{r}
\end{dimensions}";
    let program = Program::parse(code).unwrap();
    let d = program.evaluate(&[20.], Original).unwrap();
    assert!(matches!(d.outline.outer[1], Curve::Arc(_)));
    assert_eq!(d.dimensions.len(), 2);
    assert_eq!(d.dimensions[0].value, 20.);
    let p = d.outline.properties().unwrap();
    assert!((p.area - 48. * std::f64::consts::PI).abs() < 1e-7);
    assert!((p.bounds[1][1] - 10.).abs() < 1e-8);
    assert!(program
        .evaluate(&[-1.], Original)
        .err()
        .unwrap()
        .contains("Строка 2"));
    assert!(program.evaluate(&[f64::NAN], Original).is_err());
}
#[test]
fn transforms_and_fillet() {
    let program = Program::parse(
        r"\parameters{b}
\set{u}{cos(pi)+sin(pi/2)+abs(-b)/2}
\set{v}{max(1,min(3,atan2(1,1)*8/pi))+tan(0)}
\begin{scope}
\mirror{z}
\rotate{90}
\begin{outline}
\rectangle[fillet=1]{0}{0}{u}{v}
\end{outline}
\end{scope}",
    )
    .unwrap();
    let d = program.evaluate(&[12.], Original).unwrap();
    let p = d.outline.properties().unwrap();
    assert!((p.centroid[0] + 1.).abs() < 1e-8 && (p.centroid[1] + 3.).abs() < 1e-8);
    assert!((p.area - 8. - std::f64::consts::PI).abs() < 1e-7);
}
#[test]
fn malformed_programs_are_errors() {
    for s in [
        r"\set{b}{3}",
        r"\set{k}{missing}",
        r"\set{k}{1+}",
        r"\set{k}{1e}",
        r"\set{k}{a(}",
        r"\foo{2}",
        r"\end{hole}",
        r"\set{k}{max(2)}",
        r"\point{a}{2}{ }",
        r"\input{file}",
    ] {
        assert!(Program::parse(&format!(
            "\\parameters{{b}}\n{s}\n\\begin{{outline}}\n\\circle{{0}}{{0}}{{b}}\n\\end{{outline}}"
        ))
        .unwrap_err()
        .contains("Строка 2"));
    }
    for s in [
        r"\rectangle{0}{0}{b}{1/0}",
        r"\circle{0}{0}{sqrt(-1)}",
        r"\moveto{1}{1}",
        r"\rectangle[fillet=8]{0}{0}{b}{b}",
    ] {
        let p = Program::parse(&format!(
            "\\parameters{{b}}\n\\begin{{outline}}\n{s}\n\\end{{outline}}"
        ))
        .unwrap();
        assert!(p.evaluate(&[1.], Original).is_err());
    }
}
#[test]
fn all_passports_have_compatible_contours_and_blocks() {
    for f in &FORMS {
        assert!(f.program().unwrap().has_centroid(), "{}", f.id);
        assert!(TEMPLATES.iter().any(|t| t.key == f.id) || CATALOGS.iter().any(|c| c.form == f.id));
    }
    for c in CATALOGS {
        for p in c.profiles() {
            let spec = p.form().unwrap();
            let d = p.drawing(Original).unwrap();
            d.validate_topology(false)
                .unwrap_or_else(|e| panic!("{} {} {e}", c.id, p.name));
            let g = d.outline.properties().unwrap();
            assert!(
                g.centroid.iter().all(|v| v.abs() < 1e-8),
                "{} {:?}",
                p.name,
                g.centroid
            );
            let source = p
                .source_drawing(Original)
                .unwrap()
                .outline
                .properties()
                .unwrap();
            for (v, w) in source.centroid.into_iter().zip(d.source_origin) {
                assert!((v - w).abs() < 1e-8);
            }
            assert!(g.area > 0. && g.principal[1] > 0.);
            if spec.program().unwrap().has_blocks() {
                let simple = p.drawing(Simplified).unwrap();
                simple
                    .validate_topology(true)
                    .unwrap_or_else(|e| panic!("{} {} {e}", c.id, p.name));
                let mut area = 0.;
                for (i, &[a, b]) in simple.blocks.iter().enumerate() {
                    area += (b[0] - a[0]) * (b[1] - a[1]);
                    for &[x, y] in &simple.blocks[..i] {
                        assert!(b[0] <= x[0] || y[0] <= a[0] || b[1] <= x[1] || y[1] <= a[1])
                    }
                }
                assert!((simple.outline.properties().unwrap().area - area).abs() < 1e-6);
            }
        }
    }
}
