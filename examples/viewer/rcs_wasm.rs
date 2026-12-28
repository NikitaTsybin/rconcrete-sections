//! Offline viewer bridge. A single synchronous UTF-8 request and reply share a buffer.
mod geometry;
use rconcrete_sections::{rcs::Program, rolled::Representation};
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::RefCell;

#[derive(Deserialize)]
struct Request {
    source: String,
    args: Option<Vec<f64>>,
}

fn run(input: &[u8]) -> Result<Value, String> {
    let req: Request = serde_json::from_slice(input).map_err(|e| e.to_string())?;
    let program = Program::parse(req.source.trim_start_matches('\u{feff}'))?;
    let mut result = json!({"names":program.parameters(),"declared":program.has_centroid()});
    if let Some(args) = req.args {
        for (key, form) in [
            ("original", Representation::Original),
            ("simple", Representation::Simplified),
        ] {
            if key == "simple" && !program.has_blocks() {
                continue;
            }
            let mut drawing = program.evaluate_source(&args, form)?;
            let parts = std::mem::take(&mut drawing.blocks);
            let mut view = geometry::view(drawing, [false; 2])?;
            if !program.has_centroid() {
                view["anchor"] = json!([0, 0]);
            }
            if key == "simple" {
                view["parts"] = json!(parts);
            }
            result[key] = view;
        }
    }
    Ok(result)
}

thread_local! {
    static DATA:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};
}
#[no_mangle]
pub extern "C" fn reserve(size: usize) -> *mut u8 {
    DATA.with(|data| {
        let mut buf = data.borrow_mut();
        buf.resize(size, 0);
        buf.as_mut_ptr()
    })
}
#[no_mangle]
pub extern "C" fn evaluate() -> usize {
    DATA.with(|data| {
        let mut buf = data.borrow_mut();
        let reply = run(&buf).unwrap_or_else(|error| json!({"error":error}));
        *buf = reply.to_string().into_bytes();
        buf.len()
    })
}
#[no_mangle]
pub extern "C" fn output() -> *const u8 {
    DATA.with(|data| data.borrow().as_ptr())
}
