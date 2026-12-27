//! Register data folders deterministically. Each standard owns its own series and result file.
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    env,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    id: String,
    family: String,
    standard_id: String,
    standard: String,
    title: String,
    revision: Option<u32>,
    primary: bool,
    units: String,
    table: String,
    source: String,
    source_table: String,
    subclasses: Vec<Class>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Class {
    code: String,
    label: String,
    slope_pct: Option<Slope>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Slope {
    default: f64,
    min: f64,
    max: f64,
}

fn folders(dir: &str) -> Vec<String> {
    let mut names = vec![];
    for file in fs::read_dir(format!("data/{dir}")).unwrap() {
        let file = file.unwrap();
        if file.file_type().unwrap().is_dir() {
            let name = file.file_name().into_string().unwrap();
            assert!(slug(&name), "Invalid data directory {dir}/{name}");
            names.push(name);
        }
    }
    names.sort();
    names
}

fn slug(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|v| v.is_ascii_lowercase() || v.is_ascii_digit() || matches!(v, b'-' | b'_'))
}

fn dataset(data: &mut String, id: &str, folder: &str) {
    let p = format!("data/{folder}/calculated.jsonl");
    let meta = format!("data/{folder}/calculation.json");
    let results = if Path::new(&p).is_file() {
        let v: serde_json::Value =
            serde_json::from_slice(&fs::read(&meta).unwrap_or_else(|e| panic!("{meta}: {e}")))
                .unwrap();
        assert_eq!(v["dataset"], id, "{meta}");
        format!("include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{p}\"))")
    } else {
        "\"\"".into()
    };
    writeln!(data,"Dataset {{ id: {id:?}, folder: {folder:?}, #[cfg(feature=\"precomputed\")] results: {results} }},").unwrap();
}

fn main() {
    println!("cargo:rerun-if-changed=data");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut reg = String::from("pub static CATALOGS: &[Catalog] = &[\n");
    let mut data = String::from("pub static DATASETS: &[Dataset] = &[\n");
    let mut ids = BTreeSet::new();
    // Порядок семейств в API и просмотрщике.
    let families = [
        ("ibeam", "Beam"),
        ("channel", "Channel"),
        ("angle_equal", "Equal"),
        ("angle_unequal", "Unequal"),
        ("tube_square", "Square"),
        ("tube_rectangular", "Rect"),
        ("tube_round", "Round"),
        ("channel_bent", "BentChannel"),
        ("channel_bent_unequal", "BentUnequalChannel"),
        ("angle_bent_equal", "BentEqual"),
        ("angle_bent_unequal", "BentUnequal"),
        ("sheet_pile", "SheetPile"),
    ];
    for dir in folders("rolled") {
        assert!(
            families.iter().any(|(f, _)| *f == dir),
            "Unknown rolled family {dir}"
        );
    }
    for (family, variant) in families {
        let mut primary = 0;
        let mut names = BTreeSet::new();
        for sid in folders(&format!("rolled/{family}")) {
            let folder = format!("rolled/{family}/{sid}");
            let path = format!("data/{folder}/catalog.json");
            let m: Manifest =
                serde_json::from_slice(&fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}")))
                    .unwrap_or_else(|e| panic!("{path}: {e}"));
            assert_eq!(m.family, family, "{path}");
            assert_eq!(m.standard_id, sid, "{path}");
            assert_eq!(m.units, "mm", "{path}");
            assert!(
                slug(&m.id) && ids.insert(m.id.clone()) && names.insert(m.standard.clone()),
                "Duplicate or invalid catalogue {path}"
            );
            assert!(
                [&m.standard, &m.title, &m.source, &m.source_table, &m.table]
                    .iter()
                    .all(|s| !s.trim().is_empty()),
                "Incomplete {path}"
            );
            primary += m.primary as usize;
            let mut classes = String::new();
            let mut codes = BTreeSet::new();
            for c in m.subclasses {
                assert!(
                    !c.code.trim().is_empty()
                        && !c.label.trim().is_empty()
                        && codes.insert(c.code.to_uppercase()),
                    "Duplicate or empty series in {path}"
                );
                let slope = c.slope_pct.map(|s| {
                    assert!(
                        s.min >= 0. && s.min <= s.default && s.default <= s.max,
                        "Slope in {path}"
                    );
                    [s.min, s.default, s.max]
                });
                writeln!(classes,"Subclass {{family:{variant},catalog_id:{:?},code:{:?},label:{:?},slope_pct:{slope:?}}},",m.id,c.code,c.label).unwrap();
            }
            writeln!(reg,"catalog!({:?},{variant},{sid:?},{:?},{:?},{:?},{:?},{:?},{:?},{:?},{},&[{classes}]),",
                m.id,m.standard,m.title,m.revision,m.table,m.source,m.source_table,format!("{folder}/geometry.tsv"),m.primary).unwrap();
            dataset(&mut data, &m.id, &folder);
        }
        assert_eq!(primary, 1, "Expected one primary catalogue for {family}");
    }
    for source in ["standard", "parametric"] {
        for name in folders(source) {
            let path = format!("{source}/{name}");
            assert!(
                Path::new(&format!("data/{path}/geometry.json")).is_file(),
                "Missing example for {path}"
            );
            dataset(&mut data, &path, &path);
        }
    }
    fs::write(out.join("catalogs.rs"), reg + "];").unwrap();
    fs::write(out.join("datasets.rs"), data + "];").unwrap();
}
