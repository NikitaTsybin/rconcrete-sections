use super::*;
use rconcrete_sections::{Dataset, DATASETS};
use std::collections::BTreeMap;
#[cfg(feature = "torsion")]
use std::fmt::Write;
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
fn run(jobs: &[&Job], root: &Path) -> Result<(), Box<dyn std::error::Error>> {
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
    assert_eq!(jobs.len(), records.len());
    let mut files = BTreeMap::<&str, (String, usize)>::new();
    for job in jobs {
        let dataset = job.key.dataset().ok_or("Неизвестный набор данных")?;
        let (data, variants) = files.entry(dataset.id).or_default();
        writeln!(data, "{}", json!([job.key, records[&job.key]]))?;
        *variants += 1;
    }
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    for dataset in DATASETS {
        let Some((results, count)) = files.remove(dataset.id) else {
            continue;
        };
        let path = root.join(dataset.folder);
        let mut info = serde_json::to_value(rconcrete_sections::CalculationRecipe::current())?;
        info["dataset"] = json!(dataset.id);
        info["calculated_at"] = json!(timestamp);
        info["variants"] = json!(count);
        let metadata = serde_json::to_string_pretty(&info)? + "\n";
        for (file, data) in [
            ("calculated.jsonl", results),
            ("calculation.json", metadata),
        ] {
            let tmp = path.join(format!("{file}.tmp"));
            fs::write(&tmp, data)?;
            fs::rename(tmp, path.join(file))?;
        }
    }
    println!(
        "{} вариантов за {:.1} с",
        jobs.len(),
        start.elapsed().as_secs_f64()
    );
    Ok(())
}

fn read(
    root: &Path,
    dataset: &Dataset,
    records: &mut Results,
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = root.join(dataset.folder);
    let file = dir.join("calculated.jsonl");
    if !file.exists() {
        return Ok(());
    }
    let passport = dir.join("calculation.json");
    if !passport.is_file() {
        eprintln!("{} · нет паспорта расчёта", dataset.id);
        return Ok(());
    }
    let meta: Value = serde_json::from_slice(&fs::read(passport)?)?;
    if meta["dataset"] != dataset.id {
        return Err(format!("Неверная привязка {}", dataset.folder).into());
    }
    if !serde_json::from_value::<rconcrete_sections::CalculationRecipe>(meta.clone())
        .is_ok_and(|r| r == rconcrete_sections::CalculationRecipe::current())
    {
        eprintln!("{} · устаревшие расчётные данные", dataset.id);
        return Ok(());
    }
    let start = records.len();
    for line in fs::read_to_string(file)?.lines() {
        let (key, value): (Key, Value) = serde_json::from_str(line)?;
        if key.dataset().map(|d| d.id) != Some(dataset.id) {
            return Err(format!("Чужой результат в {}", dataset.folder).into());
        }
        if records.insert(key, value).is_some() {
            return Err("Повтор результата для одного сечения".into());
        }
    }
    if meta["variants"] != records.len() - start {
        return Err(format!("Проверьте число расчётных записей в {}", dataset.folder).into());
    }
    Ok(())
}

pub fn attach(groups: &mut [Value], jobs: &[Job]) -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
    let requested = std::env::args().find_map(|s| s.strip_prefix("--dataset=").map(str::to_owned));
    if std::env::args().any(|a| a == "--dataset") {
        return Err("Укажите --dataset=ID".into());
    }
    if std::env::args().any(|a| a == "--compute") {
        #[cfg(feature = "torsion")]
        {
            let selected: Vec<_> = jobs
                .iter()
                .filter(|j| {
                    requested
                        .as_deref()
                        .is_none_or(|id| j.key.dataset().is_some_and(|d| d.id == id))
                })
                .collect();
            if selected.is_empty() {
                return Err("Нет выбранного набора данных".into());
            }
            run(&selected, &root)?;
            if std::env::args().any(|a| a == "--data-only") {
                return Ok(());
            }
        }
        #[cfg(not(feature = "torsion"))]
        return Err("Для расчёта нужна опция --features torsion".into());
    } else if requested.is_some() {
        return Err("Параметр --dataset требует --compute".into());
    }
    let mut results = Results::new();
    for dataset in DATASETS {
        read(&root, dataset, &mut results)?;
    }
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
                    } else if jobs[i]
                        .key
                        .dataset()
                        .is_some_and(|d| root.join(d.folder).join("calculated.jsonl").exists())
                    {
                        view["stale"] = json!(true);
                    }
                }
            }
        }
    }
    eprintln!("Кручение и сдвиг · {count}/{}", jobs.len());
    Ok(())
}

#[test]
fn stale_results_are_skipped_before_parsing() {
    let dir = std::env::temp_dir().join(format!(
        "rcs-view-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let dataset = &DATASETS[0];
    let path = dir.join(dataset.folder);
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("calculated.jsonl"), "invalid result").unwrap();
    let mut records = Results::new();
    read(&dir, dataset, &mut records).unwrap();
    let mut metadata = json!(rconcrete_sections::CalculationRecipe::current());
    metadata["dataset"] = json!(dataset.id);
    let passport = path.join("calculation.json");
    fs::write(&passport, metadata.to_string()).unwrap();
    assert!(read(&dir, dataset, &mut records).is_err());
    for key in ["format", "geometry", "mesh", "torsion", "shear"] {
        let mut stale = metadata.clone();
        stale["versions"][key] = json!(999);
        fs::write(&passport, stale.to_string()).unwrap();
        read(&dir, dataset, &mut records).unwrap();
    }
    assert!(records.is_empty());
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(all(test, feature = "precomputed"))]
#[test]
fn catalog_013_keeps_original_arc_step() {
    // The v0.1.3 rule uses *coarse* Iω. The cache stores fine Iω and
    // |fine - coarse| / fine, so even the smaller possible value must pass.
    let mut jobs = Vec::new();
    catalogue(&mut jobs).unwrap();
    let mut checked = 0;
    let mut minimum = f64::INFINITY;
    for job in jobs {
        if !job.shape.is_open_profile() {
            continue;
        }
        let Some(saved) = job.shape.precomputed(job.form) else {
            continue;
        };
        let g = job
            .shape
            .outline([0.; 2], 0., job.form)
            .unwrap()
            .properties()
            .unwrap();
        let lower = saved.i_omega.unwrap() * (1. - saved.changes[1].unwrap());
        let eta = lower / (g.area * (g.inertia[0] + g.inertia[1]));
        assert!(
            eta.is_finite() && eta >= 1e-5,
            "{:?}: η ≥ {eta}, check arc refinement",
            job.key
        );
        minimum = minimum.min(eta);
        checked += 1;
    }
    assert!(checked > 0);
    eprintln!("Open sections: {checked}, minimum lower bound: {minimum:e}");
}
