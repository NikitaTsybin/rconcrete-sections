//! Generate a standalone, offline snapshot of the catalogue from the Rust API.
use rconcrete_sections::{
    rolled::{Family, Representation, CATALOGS},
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

// Local coordinates constrained to zero by reflection symmetry of the unrotated section.
fn centered_coordinates(shape: &Shape) -> [bool; 2] {
    use rconcrete_sections::{Parametric as P, Standard as S};
    match shape {
        Shape::Rolled(profile) => match profile.family {
            Family::Beam | Family::Square | Family::Rect | Family::Round => [true, true],
            Family::Channel | Family::BentChannel => [false, true],
            Family::SheetPile => [true, false],
            Family::Equal
            | Family::Unequal
            | Family::BentEqual
            | Family::BentUnequal
            | Family::BentUnequalChannel => [false, false],
        },
        Shape::Standard(S::Triangle { .. }) | Shape::Parametric(P::Tee { .. }) => [true, false],
        Shape::Standard(
            S::Rectangle { .. } | S::Circle { .. } | S::Annulus { .. } | S::Ellipse { .. },
        )
        | Shape::Parametric(P::IBeam { .. } | P::Box { .. }) => [true, true],
        Shape::Parametric(P::Channel { .. }) => [false, true],
        Shape::Parametric(P::Angle { .. }) => [false, false],
    }
}

fn view(shape: &Shape, form: Representation) -> Result<Value, String> {
    let outline = shape.outline([0.; 2], 0., form)?;
    let p = outline.properties()?;
    Ok(
        json!({"path":svg(&outline)?,"bounds":p.bounds,"c":p.centroid,"centered":centered_coordinates(shape),"a":p.area,"statics":p.statics,
        "i":p.inertia,"r":p.radii,"w":p.moduli,"principal":p.principal,"angle":p.angle_deg}),
    )
}

fn entry(
    jobs: &mut Vec<mechanics::Job>,
    name: &str,
    dims: Value,
    shape: Shape,
) -> Result<Value, String> {
    let mut item =
        json!({"name":name,"dims":dims,"original":view(&shape,Representation::Original)?});
    let parts = shape.rectangles()?;
    if parts.len() > 1 {
        item["simple"] = view(&shape, Representation::Simplified)?;
        item["simple"]["parts"] = json!(parts);
    }
    for (field, form) in [
        ("original", Representation::Original),
        ("simple", Representation::Simplified),
    ] {
        if let Some(view) = item.get_mut(field) {
            view["key"] = json!(mechanics::register(jobs, &shape, form));
        }
    }
    Ok(item)
}

#[path = "viewer/mechanics.rs"]
mod mechanics;

fn catalogue(jobs: &mut Vec<mechanics::Job>) -> Result<Vec<Value>, String> {
    let mut groups = Vec::new();
    let mut catalogs = CATALOGS.iter().collect::<Vec<_>>();
    catalogs.sort_by_key(|c| !c.primary);
    for catalog in catalogs {
        let f = catalog.family;
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("data")
            .join(catalog.file);
        let source =
            std::fs::read_to_string(&path).map_err(|e| format!("{} · {e}", path.display()))?;
        let profiles = catalog
            .parse(&source)
            .map_err(|e| format!("{} · {e}", catalog.file))?;
        let mut rows = Vec::new();
        for p in &profiles {
            let mut dims = match f {
                Family::Round => json!({"d":p.h,"t":p.t}),
                Family::SheetPile => json!({"h":p.h,"b":p.b,"s":p.s,"t":p.t,"R":p.root,"r":p.toe}),
                Family::Beam | Family::Channel => {
                    json!({"h":p.h,"b":p.b,"s":p.s,"t":p.t,"R":p.root,"r":p.toe,"i_pct":p.slope})
                }
                _ => json!({"h":p.h,"b":p.b,"t":p.t,"R":p.root,"r":p.toe}),
            };
            for (key, v) in &p.extra {
                dims[key.as_str()] = json!(v);
            }
            let mut row = entry(jobs, &p.name, dims, Shape::Rolled(p.clone()))
                .map_err(|e| format!("{} {}: {e}", f.label(), p.name))?;
            if let Some(class) = p.subclass() {
                row["subclass"] = json!(class.code);
            } else if !catalog.subclasses.is_empty() {
                return Err(format!("Неизвестный подкласс {} {}", f.label(), p.name));
            }
            rows.push(row);
        }
        groups.push(json!({"family":f,"label":f.label(),"standard":catalog.standard,"catalog_id":catalog.id,"standard_id":catalog.standard_id,"table":catalog.table,"source":catalog.source,"title":catalog.title,"subclasses":catalog.subclasses,"rows":rows}));
    }
    for (source, label) in [
        ("standard", "Простые фигуры"),
        ("parametric", "Параметрические профили"),
    ] {
        let mut rows = Vec::new();
        for t in TEMPLATES.iter().filter(|t| t.source == source) {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("data")
                .join(source)
                .join(t.key)
                .join("geometry.json");
            let dims: std::collections::BTreeMap<String, f64> = serde_json::from_slice(
                &std::fs::read(&path).map_err(|e| format!("{} · {e}", path.display()))?,
            )
            .map_err(|e| format!("{} · {e}", path.display()))?;
            let shape = Shape::from_dimensions(t.key, dims.clone())?;
            rows.push(entry(jobs, t.label, json!(dims), shape)?);
        }
        groups.push(json!({"label":label,"rows":rows}));
    }
    Ok(groups)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut jobs = Vec::new();
    let mut groups = catalogue(&mut jobs)?;
    mechanics::attach(&mut groups, &jobs)?;
    if std::env::args().any(|arg| arg == "--data-only") {
        return Ok(());
    }
    let data = serde_json::to_string(&groups)?.replace('<', "\\u003c");
    if std::env::args().any(|arg| arg == "--live-json") {
        println!("{data}");
        return Ok(());
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calculated_catalogue() {
        let mut jobs = Vec::new();
        let mut groups = catalogue(&mut jobs).unwrap();
        mechanics::attach(&mut groups, &jobs).unwrap();
        let mut checked = 0;
        let mut uncached = 0;
        for g in groups {
            for row in g["rows"].as_array().unwrap() {
                for form in ["original", "simple"] {
                    if row.get(form).is_none() {
                        continue;
                    }
                    let m = &row[form]["mech"];
                    if m.is_null() {
                        let id = g["catalog_id"]
                            .as_str()
                            .expect("У шаблонов должны быть готовые значения");
                        let catalog = CATALOGS.iter().find(|c| c.id == id).unwrap();
                        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                            .join("data")
                            .join(catalog.file);
                        assert!(
                            !dir.with_file_name("calculated.jsonl").exists(),
                            "Пропущен результат {id}"
                        );
                        uncached += 1;
                        continue;
                    }
                    let name = row["name"].as_str().unwrap();
                    assert!(m["it"].as_f64().unwrap_or_default() > 0., "{name} {form}");
                    for j in 0..2 {
                        let t = m["tc"][j].as_f64().unwrap();
                        let s0 = m["shear"]["0.0"]["sc"][j].as_f64().unwrap();
                        assert!((t - s0).abs() < 1e-4, "{name} {form}: T={t}, S(0)={s0}");
                    }
                    for nu in rconcrete_sections::CATALOG_NU {
                        let shear = &m["shear"][format!("{nu:.1}")];
                        for j in 0..2 {
                            let k = shear["k"][j].as_f64().unwrap();
                            let area = shear["as"][j].as_f64().unwrap();
                            let compliance = shear["c"][j].as_f64().unwrap();
                            assert!(k > 0. && k <= 1.);
                            assert!((area * compliance - 1.).abs() < 1e-10);
                            if name == "Прямоугольник" && nu == 0. {
                                assert!((k - 5. / 6.).abs() < 1e-6);
                            }
                        }
                    }
                    if name == "30Б1" {
                        assert!(m["iw"].as_f64().unwrap() > 0.);
                    }
                    if g["family"] == "Round" {
                        assert!(m["iw"].is_null());
                    }
                    checked += 1;
                }
            }
        }
        assert_eq!(checked + uncached, jobs.len());
        assert!(checked >= 9657);
    }
}
