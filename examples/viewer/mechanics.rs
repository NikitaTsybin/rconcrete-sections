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

// Family, standard, designation, representation and nominal dimensions.
type Key = (String, String, String, String, String);
pub fn register(
    jobs: &mut Vec<Job>,
    shape: &Shape,
    name: &str,
    dims: &Value,
    form: Representation,
) -> usize {
    let index = jobs.len();
    let (family, standard) = match shape {
        Shape::Rolled(p) => (p.family.label(), p.family.standard()),
        Shape::Standard(_) => ("standard", ""),
        Shape::Parametric(_) => ("parametric", ""),
    };
    let repr = match form {
        Representation::Original => "original",
        Representation::Simplified => "simple",
    };
    let key = (
        family.into(),
        standard.into(),
        name.into(),
        repr.into(),
        dims.to_string(),
    );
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
        shape.torsion(form, 2400).ok().map(|t| t.result.it)
    } else {
        None
    };
    let shear = match shape.shear(form, 2400, 0.) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{:?} · {e}", job.key);
            return json!({"it":analytical,"error":e});
        }
    };
    let a = shear.result;
    let b = shear.coarse;
    let change = |x: f64, y: f64| ((x - y) / x).abs();
    json!({"it":analytical.unwrap_or(a.torsion.it),"iw":a.torsion.i_omega,
        "k":a.kappa,"as":a.shear_areas,"c":a.compliance,"sc":a.center,
        "n":a.torsion.elements,"analytic":exact,
        "diff":[if exact {None} else {Some(change(a.torsion.it,b.torsion.it))},
        a.torsion.i_omega.zip(b.torsion.i_omega).map(|(x,y)|change(x,y)),
        change(a.kappa[0],b.kappa[0]),change(a.kappa[1],b.kappa[1])]})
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
    fs::write(file, data)?;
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
                        assert_eq!(
                            json!(jobs[i].shape.precomputed(jobs[i].form)),
                            *m,
                            "{:?}",
                            jobs[i].key
                        );
                        view["mech"] = m.clone();
                        if m.get("k").is_some() {
                            count += 1;
                        }
                    }
                }
            }
        }
    }
    println!("Кручение и сдвиг · {count}/{}", jobs.len());
    Ok(())
}
