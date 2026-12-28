use rconcrete_sections::{rcs::Drawing, sketch, Curve, Outline, Point};
use serde_json::{json, Value};
use std::fmt::Write;

fn num(x: f64) -> String {
    let s = format!("{x:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}
fn xy([y, z]: Point) -> String {
    format!("{} {}", num(y), num(-z))
}

fn svg(outline: &Outline) -> Result<String, String> {
    let mut path = String::new();
    for ring in std::iter::once(&outline.outer).chain(&outline.holes) {
        for (i, c) in ring.iter().enumerate() {
            if i == 0 && matches!(c, Curve::Line(_) | Curve::Arc(_)) {
                write!(path, "M{}", xy(c.controls()[0])).unwrap();
            }
            match *c {
                Curve::Line([_, b]) => write!(path, "L{}", xy(b)).unwrap(),
                Curve::Arc([a, b, c]) => {
                    let g = sketch::arc_geometry(a, b, c)?;
                    let r = num(g.radius);
                    let large = u8::from(g.sweep.abs() > std::f64::consts::PI);
                    let sweep = u8::from(g.sweep < 0.);
                    write!(path, "A{r} {r} 0 {large} {sweep} {}", xy(c)).unwrap();
                }
                Curve::Circle([o, p]) | Curve::Ellipse([o, p, _]) => {
                    // Explicit quadrant endpoints also fix the SVG bounds of large circles.
                    let a = sketch::dist(o, p);
                    let b = match *c {
                        Curve::Ellipse([_, _, q]) => sketch::dist(o, q),
                        _ => a,
                    };
                    let angle = num(-(p[1] - o[1]).atan2(p[0] - o[0]).to_degrees());
                    let opposite = |q: Point| [2. * o[0] - q[0], 2. * o[1] - q[1]];
                    let q = [o[0] + (p[1] - o[1]) * b / a, o[1] - (p[0] - o[0]) * b / a];
                    write!(path, "M{}", xy(p)).unwrap();
                    for end in [q, opposite(p), opposite(q), p] {
                        write!(path, "A{} {} {angle} 0 1 {}", num(a), num(b), xy(end)).unwrap();
                    }
                }
                Curve::Spline(..) => {
                    return Err("Для сплайна требуется преобразование в SVG".into())
                }
            }
        }
        path.push('Z');
    }
    Ok(path)
}

pub fn view(mut drawing: Drawing, centered: [bool; 2]) -> Result<Value, String> {
    // A radius callout names a construction corner. Snap its leader to
    // the nearest matching arc on the finished contour.
    for dim in drawing.dimensions.iter_mut().filter(|d| d.side == "radius") {
        let arcs = drawing
            .outline
            .outer
            .iter()
            .chain(drawing.outline.holes.iter().flatten());
        if let Some(mid) = arcs
            .filter_map(|curve| {
                let Curve::Arc([a, m, b]) = *curve else {
                    return None;
                };
                let g = sketch::arc_geometry(a, m, b).ok()?;
                ((g.radius - dim.value).abs() <= 1e-6 * dim.value.max(1.)).then_some(m)
            })
            .min_by(|a, b| sketch::dist(*a, dim.a).total_cmp(&sketch::dist(*b, dim.a)))
        {
            dim.a = mid;
        }
    }
    let outline = drawing.outline;
    let p = outline.properties()?;
    Ok(
        json!({"path":svg(&outline)?,"bounds":p.bounds,"c":p.centroid,"centered":centered,"dimensions":drawing.dimensions,"a":p.area,"statics":p.statics,
        "i":p.inertia,"r":p.radii,"w":p.moduli,"principal":p.principal,"angle":p.angle_deg}),
    )
}
