//! Generate a standalone, offline snapshot of the catalogue from the Rust API.
use rconcrete_sections::{
    rolled::{Family, Representation, CATALOGS},
    Shape, TEMPLATES,
};
use serde_json::{json, Value};
#[path = "viewer/geometry.rs"]
mod geometry;

fn view(shape: &Shape, form: Representation) -> Result<Value, String> {
    let drawing = shape.source_drawing(form)?;
    drawing.validate_topology(form == Representation::Simplified)?;
    geometry::view(drawing, shape.form()?.centered)
}

fn entry(
    jobs: &mut Vec<mechanics::Job>,
    name: &str,
    dims: Value,
    shape: Shape,
) -> Result<Value, String> {
    let mut item = json!({"name":name,"dims":dims,"form":shape.form()?.id,"original":view(&shape,Representation::Original)?});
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
            let mut dims = json!({});
            for key in ["h", "b", "s", "t", "R", "r", "i_pct", "d"]
                .into_iter()
                .chain(catalog.extra.iter().copied())
            {
                if p.form()?.parameters.iter().any(|a| a.id == key)
                    || (key == "r" && matches!(f, Family::Rect | Family::Square))
                {
                    dims[key] = json!(p.parameter(key)?);
                }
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
        groups.push(json!({"note":rconcrete_sections::rcs::Form::find(catalog.form)?.note,"family":f,"label":f.label(),"standard":catalog.standard,"catalog_id":catalog.id,"standard_id":catalog.standard_id,"table":catalog.table,"source":catalog.source,"title":catalog.title,"subclasses":catalog.subclasses,"rows":rows}));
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
    groups[0]["templates"] = json!(rconcrete_sections::rcs::FORMS
        .iter()
        .map(|form| (form.id, form.source))
        .collect::<std::collections::BTreeMap<_, _>>());
    groups[0]["templatePaths"] = json!(rconcrete_sections::rcs::FORMS
        .iter()
        .map(|form| (form.id, form.file))
        .collect::<std::collections::BTreeMap<_, _>>());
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
    let html = include_str!("viewer.html.in")
        .replace("__RCS_WASM__", include_str!("viewer/rcs.wasm.b64"))
        .replace("__CATALOGUE__", &data);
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
                        let Some(id) = g["catalog_id"].as_str() else {
                            let key = row["form"].as_str().unwrap();
                            let source = TEMPLATES.iter().find(|t| t.key == key).unwrap().source;
                            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                                .join("data")
                                .join(source)
                                .join(key)
                                .join("calculated.jsonl");
                            assert!(!path.exists(), "Пропущен результат {key}");
                            uncached += 1;
                            continue;
                        };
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
        assert!(checked >= 9659);
    }
}
