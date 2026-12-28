//! Register data folders deterministically. Each standard owns its own series and result file.
#[path = "src/recipe.rs"]
mod recipe;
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
    form: String,
    template: String,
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
    let mut status = "Missing";
    let mut results = "\"\"".to_string();
    if Path::new(&p).is_file() && !Path::new(&meta).is_file() {
        status = "Stale";
        println!("cargo:warning={meta}: missing calculation metadata, skipping");
    } else if Path::new(&p).is_file() {
        let v: serde_json::Value = read(&meta);
        assert_eq!(v["dataset"], id, "{meta}");
        let compatible = serde_json::from_value::<recipe::CalculationRecipe>(v)
            .is_ok_and(|r| r == recipe::CalculationRecipe::current());
        if compatible {
            status = "Current";
            results = format!("include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{p}\"))");
        } else {
            status = "Stale";
            println!("cargo:warning={meta}: incompatible mechanical data, skipping");
        }
    }
    writeln!(data,"Dataset {{ id: {id:?}, folder: {folder:?}, status: CacheStatus::{status}, #[cfg(feature=\"precomputed\")] results: {results} }},").unwrap();
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FamilySpec {
    variant: String,
    label: String,
    python: String,
    order: u32,
    extra: Vec<String>,
    equal_axes: bool,
    uniform: bool,
    inner_radius: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Passport {
    #[serde(skip)]
    file: String,
    id: String,
    label: String,
    open: bool,
    centered: [bool; 2],
    parameters: Vec<Parameter>,
    note: String,
    template: Option<TemplateInfo>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TemplateInfo {
    source: String,
    order: u32,
    optional: Vec<String>,
}
#[derive(Deserialize)]
struct Verified {
    signatures: std::collections::BTreeMap<String, String>,
    catalogs: std::collections::BTreeMap<String, String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Parameter {
    id: String,
    label: String,
    unit: String,
}
fn read<T: serde::de::DeserializeOwned>(p: &str) -> T {
    serde_json::from_slice(&fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}")))
        .unwrap_or_else(|e| panic!("{p}: {e}"))
}
#[derive(Deserialize)]
struct TemplateLink {
    form: String,
    template: String,
}
fn check_link(folder: &str, link: &str, file: &str) {
    assert!(
        Path::new(link).is_relative() && !link.contains('\\'),
        "{folder}: relative path required"
    );
    let resolved = Path::new(folder).join(link);
    assert_eq!(
        resolved
            .canonicalize()
            .unwrap_or_else(|e| panic!("{}: {e}", resolved.display())),
        Path::new(file).canonicalize().unwrap(),
        "{folder}: template and form disagree"
    );
}
fn forms(out: &Path) -> std::collections::BTreeMap<String, Passport> {
    let mut entries = std::collections::BTreeMap::new();
    let mut templates = Vec::new();
    let verified: Verified = read("data/forms/verified-v1.json");
    let mut locations = Vec::new();
    for group in ["standard", "parametric", "rolled"] {
        for family in folders(group) {
            let path = format!("{group}/{family}");
            if group == "rolled" {
                for sid in folders(&path) {
                    locations.push(format!("data/{path}/{sid}"));
                }
            }
            locations.push(format!("data/{path}"));
        }
    }
    locations.retain(|p| Path::new(p).join("form.json").is_file());
    let mut reg = format!("pub static FORMS:[Form;{}]=[\n", locations.len());
    for path in locations {
        let mut m: Passport = read(&format!("{path}/form.json"));
        let id = m.id.clone();
        assert!(
            slug(&id) && !entries.contains_key(&id),
            "Invalid or duplicate form in {path}"
        );
        m.file = format!("{path}/geometry.rcs");
        let mut params = String::new();
        let mut ids = BTreeSet::new();
        for p in &m.parameters {
            assert!(
                p.id.starts_with(|c: char| c.is_ascii_alphabetic())
                    && p.id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                    && ids.insert(p.id.clone())
                    && !p.label.is_empty()
                    && matches!(p.unit.as_str(), "mm" | "%"),
                "{path}"
            );
            writeln!(
                params,
                "Parameter{{id:{:?},label:{:?},unit:{:?}}},",
                p.id, p.label, p.unit
            )
            .unwrap();
        }
        let src = fs::read_to_string(format!("{path}/geometry.rcs"))
            .unwrap()
            .replace("\r\n", "\n");
        // The catalogue keeps source coordinates for both contours and cached
        // mechanical centres. The final placement directive only moves drawings.
        let signature = src
            .strip_suffix("\\centroid{auto}\n")
            .unwrap_or(&src)
            .bytes()
            .chain([u8::from(m.open)])
            .fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ b as u64).wrapping_mul(0x100000001b3)
            });
        if let Some(t) = &m.template {
            assert!(matches!(t.source.as_str(), "standard" | "parametric"));
            assert!(
                Path::new(&format!("data/{}/{id}/geometry.json", t.source)).is_file(),
                "{path}"
            );
            let example = format!("data/{}/{id}", t.source);
            if path != example {
                let link: TemplateLink = read(&format!("{example}/template.json"));
                assert_eq!(link.form, id);
                check_link(&example, &link.template, &m.file);
            }
            let required = m
                .parameters
                .iter()
                .filter(|p| !t.optional.contains(&p.id))
                .map(|p| p.id.as_str())
                .collect::<Vec<_>>();
            assert_eq!(
                required
                    .iter()
                    .copied()
                    .chain(t.optional.iter().map(String::as_str))
                    .collect::<Vec<_>>(),
                m.parameters
                    .iter()
                    .map(|p| p.id.as_str())
                    .collect::<Vec<_>>(),
                "{path}: optional dimensions must be last"
            );
            templates.push((
                t.order,
                format!(
                    "Template{{source:{:?},key:{id:?},label:{:?},required:&{:?},optional:&{:?}}},",
                    t.source, m.label, required, t.optional
                ),
            ));
        }
        let legacy = verified.signatures.get(&id) == Some(&format!("{signature:016x}"));
        let legacy_catalogs = verified
            .catalogs
            .iter()
            .filter(|(_, key)| **key == id)
            .map(|(k, _)| k)
            .collect::<Vec<_>>();
        writeln!(reg,"Form{{id:{id:?},file:\"{path}/geometry.rcs\",label:{:?},open:{},centered:{:?},parameters:&[{params}],source:{src:?},note:{:?},signature:{signature},legacy:{legacy},legacy_catalogs:&{legacy_catalogs:?},compiled:OnceLock::new()}},",m.label,m.open,m.centered,m.note).unwrap();
        entries.insert(id, m);
    }
    templates.sort();
    let rows = templates.into_iter().map(|(_, v)| v).collect::<String>();
    fs::write(
        out.join("templates.rs"),
        format!("pub const TEMPLATES:&[Template]=&[{rows}];"),
    )
    .unwrap();
    fs::write(out.join("forms.rs"), reg + "];").unwrap();
    entries
}
fn registry(out: &Path) -> Vec<(String, FamilySpec)> {
    let mut entries: Vec<(String, FamilySpec)> = folders("rolled")
        .into_iter()
        .map(|dir| {
            let spec = read(&format!("data/rolled/{dir}/family.json"));
            (dir, spec)
        })
        .collect();
    entries.sort_by_key(|(_, m)| m.order);
    let mut variants = BTreeSet::new();
    let mut codes = BTreeSet::new();
    let mut content = String::new();
    let mut info = String::new();
    for (id, m) in &entries {
        let v = &m.variant;
        assert!(
            v.starts_with(|c: char| c.is_ascii_uppercase())
                && v.bytes().all(|b| b.is_ascii_alphanumeric())
                && variants.insert(v),
            "{id}"
        );
        assert!(
            slug(&m.python) && codes.insert(&m.python) && !m.label.trim().is_empty(),
            "{id}"
        );
        let mut keys = BTreeSet::new();
        for k in &m.extra {
            assert!(
                slug(k)
                    && !["d", "b", "h", "s", "t", "i_pct", "r", "series_id", "name"]
                        .contains(&k.as_str())
                    && keys.insert(k),
                "{id}"
            );
        }
        write!(content, "{v},").unwrap();
        writeln!(info,"FamilyInfo{{label:{:?},python:{:?},extra:&{:?},equal_axes:{},uniform:{},inner_radius:{}}},",m.label,m.python,m.extra,m.equal_axes,m.uniform,m.inner_radius).unwrap();
    }
    fs::write(out.join("families.rs"),format!(
        "#[derive(Clone,Copy,PartialEq,Debug,serde::Serialize,serde::Deserialize)] pub enum Family{{{content}}}
        use Family::*;
        const INFO:&[FamilyInfo]=&[{info}];
        impl Family{{pub const ALL:[Self;{}]=[{content}];}}",entries.len())).unwrap();
    entries
}

fn main() {
    println!("cargo:rerun-if-changed=data");
    println!("cargo:rerun-if-changed=src/recipe.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut reg = String::from("pub static CATALOGS: &[Catalog] = &[\n");
    let mut data = String::from("pub static DATASETS: &[Dataset] = &[\n");
    let mut ids = BTreeSet::new();
    let forms = forms(&out);
    for (family, spec) in registry(&out) {
        let variant = &spec.variant;
        let mut primary = 0;
        let mut names = BTreeSet::new();
        for sid in folders(&format!("rolled/{family}")) {
            let folder = format!("rolled/{family}/{sid}");
            let path = format!("data/{folder}/catalog.json");
            let m: Manifest =
                serde_json::from_slice(&fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}")))
                    .unwrap_or_else(|e| panic!("{path}: {e}"));
            assert_eq!(m.family, family, "{path}");
            let form = forms
                .get(&m.form)
                .unwrap_or_else(|| panic!("Unknown form in {path}"));
            check_link(&format!("data/{folder}"), &m.template, &form.file);
            let extra: Vec<_> = form
                .parameters
                .iter()
                .map(|p| p.id.as_str())
                .filter(|&k| !matches!(k, "d" | "b" | "h" | "s" | "t" | "R" | "r" | "i_pct"))
                .collect();
            if m.primary {
                assert_eq!(extra, spec.extra, "Primary extra columns in {path}");
            }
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
            writeln!(reg,"catalog!({:?},{variant},{:?},&{extra:?},{sid:?},{:?},{:?},{:?},{:?},{:?},{:?},{:?},{},&[{classes}]),",
                m.id,m.form,m.standard,m.title,m.revision,m.table,m.source,m.source_table,format!("{folder}/geometry.tsv"),m.primary).unwrap();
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
