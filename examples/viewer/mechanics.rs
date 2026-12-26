use super::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub struct Job {
    key: Key,
    #[cfg(any(feature = "torsion", all(test, feature = "precomputed")))]
    shape: Shape,
    #[cfg(any(feature = "torsion", all(test, feature = "precomputed")))]
    form: Representation,
}

type Key = rconcrete_sections::MechanicsKey;
pub fn register(jobs: &mut Vec<Job>, shape: &Shape, form: Representation) -> usize {
    let index = jobs.len();
    let key = shape.mechanics_key(form).expect("Неизвестный сортамент");
    jobs.push(Job {
        key,
        #[cfg(any(feature = "torsion", all(test, feature = "precomputed")))]
        shape: shape.clone(),
        #[cfg(any(feature = "torsion", all(test, feature = "precomputed")))]
        form,
    });
    index
}

type Results = BTreeMap<Key, Value>;

#[cfg(feature = "torsion")]
fn calculate(job: &Job) -> Value {
    use rconcrete_sections::Standard;
    let shape = &job.shape;
    let form = job.form;
    let exact = match shape {
        Shape::Rolled(p) => p.family == Family::Round,
        Shape::Standard(s) => !matches!(s, Standard::Triangle { .. }),
        _ => false,
    };
    let analytical = if exact {
        shape
            .torsion(form, rconcrete_sections::CATALOG_ELEMENTS)
            .ok()
            .map(|t| t.result.it)
    } else {
        None
    };
    let solutions = shape
        .shear_series(
            form,
            rconcrete_sections::CATALOG_ELEMENTS,
            &rconcrete_sections::CATALOG_NU,
        )
        .unwrap_or_else(|e| panic!("{:?} · {e}", job.key));
    let change = |x: f64, y: f64| ((x - y) / x).abs();
    let a = solutions[0].result.torsion;
    let b = solutions[0].coarse.torsion;
    let tc = rconcrete_sections::add(solutions[0].result.centroid, a.trefftz_offset);
    let mut shear = serde_json::Map::new();
    for solution in solutions {
        let v = solution.result;
        let c = solution.coarse;
        shear.insert(
            format!("{:.1}", solution.nu),
            json!({
                "k":v.kappa,"as":v.shear_areas,"c":v.compliance,"sc":v.center,
                "diff":[change(v.kappa[0],c.kappa[0]),change(v.kappa[1],c.kappa[1])]
            }),
        );
    }
    json!({"it":analytical.unwrap_or(a.it),"iw":a.i_omega,"tc":tc,
        "n":a.elements,"analytic":exact,"shear":shear,
        "diff":[if exact {None} else {Some(change(a.it,b.it))},
        a.i_omega.zip(b.i_omega).map(|(x,y)|change(x,y))]})
}

#[cfg(feature = "torsion")]
fn run(jobs: &[Job], file: &Path) -> Result<(), Box<dyn std::error::Error>> {
    use std::{sync::Mutex, thread, time::Instant};
    let start = Instant::now();
    let queue = Mutex::new(jobs.iter());
    let output = Mutex::new(Results::new());
    let threads = thread::available_parallelism()?.get().min(8);
    thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let Some(job) = queue.lock().unwrap().next() else {
                    break;
                };
                let result = calculate(job);
                let mut out = output.lock().unwrap();
                assert!(
                    out.insert(job.key.clone(), result).is_none(),
                    "Duplicate section"
                );
                if out.len() % 500 == 0 {
                    println!(
                        "{}/{} {:.1}s",
                        out.len(),
                        jobs.len(),
                        start.elapsed().as_secs_f64()
                    );
                }
            });
        }
    });
    let records = output.into_inner().unwrap();
    let mut data = String::new();
    for job in jobs {
        writeln!(data, "{}", json!([job.key, records[&job.key]]))?;
    }
    assert_eq!(jobs.len(), records.len());
    let temp = file.with_extension("jsonl.tmp");
    fs::write(&temp, data)?;
    fs::rename(temp, file)?;
    println!(
        "{} вариантов за {:.1} с",
        jobs.len(),
        start.elapsed().as_secs_f64()
    );
    Ok(())
}

fn read(file: &Path) -> Result<Results, Box<dyn std::error::Error>> {
    let mut records = Results::new();
    for line in fs::read_to_string(file)?.lines() {
        let (key, value) = serde_json::from_str(line)?;
        if records.insert(key, value).is_some() {
            return Err("Повтор результата для одного сечения".into());
        }
    }
    Ok(records)
}

pub fn attach(groups: &mut [Value], jobs: &[Job]) -> Result<(), Box<dyn std::error::Error>> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/mechanics.jsonl");
    if std::env::args().any(|a| a == "--compute") {
        #[cfg(feature = "torsion")]
        run(jobs, &file)?;
        #[cfg(not(feature = "torsion"))]
        return Err("Для расчёта нужна опция --features torsion".into());
    }
    let results = if file.exists() {
        read(&file)?
    } else {
        Results::new()
    };
    let mut count = 0;
    for g in groups {
        for row in g["rows"].as_array_mut().unwrap() {
            for field in ["original", "simple"] {
                if let Some(view) = row.get_mut(field) {
                    let i = view
                        .as_object_mut()
                        .unwrap()
                        .remove("key")
                        .unwrap()
                        .as_u64()
                        .unwrap() as usize;
                    if let Some(m) = results.get(&jobs[i].key) {
                        #[cfg(all(test, feature = "precomputed"))]
                        for nu in rconcrete_sections::CATALOG_NU {
                            let saved = jobs[i].shape.precomputed_at(jobs[i].form, nu).unwrap();
                            let shear = &m["shear"][format!("{nu:.1}")];
                            assert_eq!(json!(saved.it), m["it"]);
                            assert_eq!(json!(saved.i_omega), m["iw"]);
                            assert_eq!(json!(saved.elements), m["n"]);
                            assert_eq!(json!(saved.kappa), shear["k"]);
                            assert_eq!(json!(saved.shear_areas), shear["as"]);
                            assert_eq!(json!(saved.compliance), shear["c"]);
                            assert_eq!(json!(saved.center), shear["sc"]);
                            assert_eq!(json!(saved.trefftz_center), m["tc"]);
                            assert_eq!(
                                json!(saved.changes),
                                json!([
                                    m["diff"][0],
                                    m["diff"][1],
                                    shear["diff"][0],
                                    shear["diff"][1]
                                ])
                            );
                        }
                        view["mech"] = m.clone();
                        if m.get("shear").is_some() {
                            count += 1;
                        }
                    }
                }
            }
        }
    }
    eprintln!("Кручение и сдвиг · {count}/{}", jobs.len());
    Ok(())
}
