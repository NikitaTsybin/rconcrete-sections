//! Generate a standalone, offline snapshot of the catalogue from the Rust API.
use rconcrete_sections::{
    rolled::{Family, Representation},
    sketch, Curve, Outline, Point, Shape, TEMPLATES,
};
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

fn view(shape: &Shape, form: Representation) -> Result<Value, String> {
    let outline = shape.outline([0.; 2], 0., form)?;
    let p = outline.properties()?;
    Ok(
        json!({"path":svg(&outline)?,"bounds":p.bounds,"c":p.centroid,"a":p.area,"statics":p.statics,
        "i":p.inertia,"r":p.radii,"w":p.moduli,"principal":p.principal,"angle":p.angle_deg}),
    )
}

fn entry(name: &str, dims: Value, shape: Shape) -> Result<Value, String> {
    let mut item =
        json!({"name":name,"dims":dims,"original":view(&shape,Representation::Original)?});
    let parts = shape.rectangles()?;
    if parts.len() > 1 {
        item["simple"] = view(&shape, Representation::Simplified)?;
        item["simple"]["parts"] = json!(parts);
    }
    Ok(item)
}

fn catalogue() -> Result<Vec<Value>, String> {
    let mut groups = Vec::new();
    for f in Family::ALL {
        let mut rows = Vec::new();
        for p in f.profiles() {
            let dims = match f {
                Family::Round => json!({"d":p.h,"t":p.t}),
                Family::Beam | Family::Channel => {
                    json!({"h":p.h,"b":p.b,"s":p.s,"t":p.t,"R":p.root,"r":p.toe,"i_pct":p.slope})
                }
                _ => json!({"h":p.h,"b":p.b,"t":p.t,"R":p.root,"r":p.toe}),
            };
            let mut row = entry(&p.name, dims, Shape::Rolled(p.clone()))
                .map_err(|e| format!("{} {}: {e}", f.label(), p.name))?;
            if let Some(class) = p.subclass() {
                row["subclass"] = json!(class.code);
            } else if !f.subclasses().is_empty() {
                return Err(format!("Неизвестный подкласс {} {}", f.label(), p.name));
            }
            rows.push(row);
        }
        groups.push(json!({"family":f,"label":f.label(),"standard":f.standard(),"subclasses":f.subclasses(),"rows":rows}));
    }
    for (source, label) in [
        ("standard", "Простые фигуры"),
        ("parametric", "Параметрические профили"),
    ] {
        let mut rows = Vec::new();
        for t in TEMPLATES.iter().filter(|t| t.source == source) {
            let mut dims = std::collections::BTreeMap::new();
            for &key in t.required.iter().chain(t.optional) {
                let value = match key {
                    "h" => 200.,
                    "b" => 140.,
                    "d" => 120.,
                    "t" => 10.,
                    "s" => 7.,
                    "R" => 12.,
                    "r" => 3.,
                    "i_pct" => 0.,
                    _ => return Err(format!("Задайте пример для {key}")),
                };
                dims.insert(key.into(), value);
            }
            let shape = Shape::from_dimensions(t.key, dims.clone())?;
            rows.push(entry(t.label, json!(dims), shape)?);
        }
        groups.push(json!({"label":label,"rows":rows}));
    }
    Ok(groups)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let groups = catalogue()?;
    let data = serde_json::to_string(&groups)?.replace('<', "\\u003c");
    let html = include_str!("viewer.html.in").replace("__CATALOGUE__", &data);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/viewer.html");
    std::fs::write(path, html)?;
    println!(
        "{path} · {} позиций",
        groups
            .iter()
            .map(|g| g["rows"].as_array().unwrap().len())
            .sum::<usize>()
    );
    Ok(())
}
