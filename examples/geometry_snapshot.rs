//! Run with --release --example geometry_snapshot -- <output.jsonl>
use rconcrete_sections::{
    rolled::{Representation::*, CATALOGS},
    Shape, TEMPLATES,
};
use serde_json::json;
use std::{
    fs::File,
    io::{BufWriter, Write},
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = BufWriter::new(File::create(std::env::args().nth(1).ok_or("output path")?)?);
    let mut n = 0;
    let mut capture = |group: &str,
                       name: &str,
                       shape: Shape|
     -> Result<(), Box<dyn std::error::Error>> {
        let blocks = shape.rectangles()?;
        for (label, form) in [("original", Original), ("simple", Simplified)] {
            if label == "simple" && blocks.len() < 2 {
                continue;
            }
            let outline = shape.outline([0.; 2], 0., form)?;
            let g = outline
                .properties()
                .map_err(|e| format!("{group} {name} {label}: {e}"))?;
            let placed = shape.outline([130., -47.], 23., form)?;
            let data = json!({"id":[group,name,label],"p":[g.area,g.centroid,g.statics,g.inertia,g.radii,g.moduli,g.principal,g.angle_deg,g.bounds,g.regions],"outer":outline.outer,"holes":outline.holes,"blocks":blocks,"placed":[placed.outer,placed.holes],"open":shape.is_open_profile()});
            serde_json::to_writer(&mut out, &data)?;
            writeln!(out)?;
            n += 1;
        }
        Ok(())
    };
    for c in CATALOGS {
        for p in c.profiles() {
            capture(c.id, &p.name, Shape::Rolled(p.clone()))?;
        }
    }
    for t in TEMPLATES {
        let path = format!("data/{}/{}/geometry.json", t.source, t.key);
        let dims = serde_json::from_slice(&std::fs::read(path)?)?;
        capture(t.source, t.key, Shape::from_dimensions(t.key, dims)?)?;
    }
    out.flush()?;
    println!("{n} variants");
    Ok(())
}
