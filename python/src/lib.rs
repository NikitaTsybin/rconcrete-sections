//! Только преобразование аргументов и результатов. Вычисления выполняет rconcrete-sections.
use pyo3::{exceptions::PyValueError, prelude::*};
use sections::{
    rolled::{Catalog, Family, Representation, CATALOGS},
    torsion::{shear_parts, Shear, ShearSolution, Solution, Torsion},
    Outline, Properties, Shape,
};
use std::collections::BTreeMap;

type Pair = (f64, f64);
type Values = BTreeMap<&'static str, Option<f64>>;
type Sample = (f64, Option<f64>, usize, usize, f64, f64, Pair);
type TorsionData = (&'static str, Sample, Option<Sample>);

fn key(f: Family) -> &'static str {
    f.python_key()
}
fn family(s: &str) -> PyResult<Family> {
    Family::ALL
        .into_iter()
        .find(|f| key(*f) == s)
        .ok_or_else(|| PyValueError::new_err(format!("Нет семейства {s}. См. families()")))
}

#[pyfunction]
fn families() -> Vec<(&'static str, &'static str, &'static str, usize)> {
    Family::ALL
        .into_iter()
        .map(|f| (key(f), f.label(), f.standard(), f.profiles().len()))
        .collect()
}

type CatalogInfo = (
    &'static str,
    &'static str,
    &'static str,
    usize,
    &'static str,
    Option<u32>,
    &'static str,
    &'static str,
    &'static str,
    bool,
);
#[pyfunction]
fn catalogs() -> Vec<CatalogInfo> {
    CATALOGS
        .iter()
        .map(|cat| {
            (
                cat.id,
                key(cat.family),
                cat.standard,
                cat.profiles().len(),
                cat.standard_id,
                cat.revision,
                cat.table,
                cat.source,
                cat.source_table,
                cat.primary,
            )
        })
        .collect()
}

#[pyfunction]
fn standard_catalog(code: &str, standard: &str) -> PyResult<&'static str> {
    family(code)?
        .by_standard(standard)
        .map(|cat| cat.id)
        .ok_or_else(|| {
            PyValueError::new_err(format!("В семействе {code} нет стандарта {standard}"))
        })
}

fn select_catalog(code: &str, id: Option<&str>) -> PyResult<&'static Catalog> {
    let f = family(code)?;
    match id {
        None => Ok(f.primary_catalog()),
        Some(id) => f.catalogs().find(|c| c.id == id).ok_or_else(|| {
            PyValueError::new_err(format!("В семействе {code} нет сортамента {id}"))
        }),
    }
}

#[pyfunction(signature=(code, catalog_id=None))]
fn subclasses(
    code: &str,
    catalog_id: Option<&str>,
) -> PyResult<Vec<(&'static str, &'static str, usize)>> {
    let cat = select_catalog(code, catalog_id)?;
    Ok(cat
        .subclasses
        .iter()
        .filter_map(|s| {
            let n = cat
                .profiles()
                .iter()
                .filter(|p| p.subclass() == Some(*s))
                .count();
            (n > 0).then_some((s.code, s.label, n))
        })
        .collect())
}

fn values(p: Properties) -> Values {
    let [iy, iz, iyz] = p.inertia;
    let [[wy_lo, wy_hi], [wz_lo, wz_hi]] = p.moduli;
    let [[ymin, zmin], [ymax, zmax]] = p.bounds;
    BTreeMap::from([
        ("A", Some(p.area)),
        ("yc", Some(p.centroid[0])),
        ("zc", Some(p.centroid[1])),
        ("Sy", Some(p.statics[0])),
        ("Sz", Some(p.statics[1])),
        ("Iy", Some(iy)),
        ("Iz", Some(iz)),
        ("Iyz", Some(iyz)),
        ("I1", Some(p.principal[0])),
        ("I2", Some(p.principal[1])),
        ("angle_deg", p.angle_deg),
        ("iy", Some(p.radii[0])),
        ("iz", Some(p.radii[1])),
        ("Wy_minus", Some(wy_lo)),
        ("Wy_plus", Some(wy_hi)),
        ("Wz_minus", Some(wz_lo)),
        ("Wz_plus", Some(wz_hi)),
        ("y_min", Some(ymin)),
        ("y_max", Some(ymax)),
        ("z_min", Some(zmin)),
        ("z_max", Some(zmax)),
    ])
}

fn sample(r: Solution) -> Sample {
    (
        r.it,
        r.i_omega,
        r.elements,
        r.iterations,
        r.residual,
        r.area_difference,
        r.trefftz_offset.into(),
    )
}
fn pack(t: Torsion) -> TorsionData {
    (t.method, sample(t.result), t.coarse.map(sample))
}
type Poly = (Vec<Pair>, Vec<Vec<Pair>>);
type Triple = (f64, f64, f64);
type Part = (f64, usize, Triple);
type ShearData = (
    f64,
    Pair,
    Pair,
    Triple,
    Pair,
    Pair,
    (usize, usize),
    Pair,
    Sample,
    Vec<Part>,
);

fn shear_sample(s: ShearSolution) -> ShearData {
    let pair = |[a, b]: [f64; 2]| (a, b);
    let triple = |[a, b, c]: [f64; 3]| (a, b, c);
    (
        s.area,
        pair(s.kappa),
        pair(s.shear_areas),
        triple(s.compliance),
        pair(s.center),
        pair(s.centroid),
        (s.iterations[0], s.iterations[1]),
        pair(s.residuals),
        sample(s.torsion),
        s.parts
            .iter()
            .map(|p| (p.area, p.elements, triple(p.compliance)))
            .collect(),
    )
}
fn shear_data(t: Shear) -> (ShearData, ShearData) {
    (shear_sample(t.result), shear_sample(t.coarse))
}

type Stored = (
    f64,
    Option<f64>,
    Pair,
    Pair,
    (f64, f64, f64),
    Pair,
    usize,
    bool,
    [Option<f64>; 4],
    f64,
    usize,
    Pair,
);

fn form(simple: bool) -> Representation {
    if simple {
        Representation::Simplified
    } else {
        Representation::Original
    }
}

#[pyclass(frozen, module = "rconcrete_sections._core")]
struct Handle {
    shape: Shape,
}

#[pymethods]
impl Handle {
    fn calculation_status(&self) -> &'static str {
        self.shape
            .mechanics_key(form(false))
            .and_then(|k| k.dataset())
            .map_or("missing", |d| d.status.as_str())
    }
    #[pyo3(signature=(simple,nu=0.0))]
    fn precomputed(&self, simple: bool, nu: f64) -> Option<Stored> {
        let v = self.shape.precomputed_at(form(simple), nu)?;
        Some((
            v.it,
            v.i_omega,
            v.kappa.into(),
            v.shear_areas.into(),
            v.compliance.into(),
            v.center.into(),
            v.elements,
            v.analytical_it,
            v.changes,
            v.nu,
            sections::Precomputed::TARGET,
            v.trefftz_center.into(),
        ))
    }
    fn catalog_id(&self) -> Option<&'static str> {
        match &self.shape {
            Shape::Rolled(p) => p.catalog().map(|cat| cat.id),
            _ => None,
        }
    }
    fn subclass(&self) -> Option<&'static str> {
        match &self.shape {
            Shape::Rolled(p) => p.subclass().map(|s| s.code),
            _ => None,
        }
    }

    fn metadata(&self) -> PyResult<(String, &'static str, BTreeMap<&'static str, f64>)> {
        let Shape::Rolled(p) = &self.shape else {
            return Err(PyValueError::new_err("Требуется профиль сортамента"));
        };
        let mut dims = BTreeMap::from([
            ("h", p.h),
            ("b", p.b),
            ("s", p.s),
            ("t", p.t),
            ("R", p.root),
            ("r", p.toe),
            ("i_pct", p.slope),
        ]);
        for &key in p
            .catalog()
            .ok_or_else(|| PyValueError::new_err("Неизвестный сортамент"))?
            .extra
        {
            dims.insert(key, p.extra[key]);
        }
        Ok((p.name.clone(), p.catalog().map_or("", |c| c.standard), dims))
    }
    fn properties(&self, center: Pair, angle: f64, simple: bool) -> PyResult<Values> {
        self.shape
            .outline([center.0, center.1], angle, form(simple))
            .and_then(|o| o.properties())
            .map(values)
            .map_err(PyValueError::new_err)
    }
    fn rings(&self, center: Pair, angle: f64, simple: bool, step: f64) -> PyResult<Vec<Vec<Pair>>> {
        let outline = self
            .shape
            .outline(center.into(), angle, form(simple))
            .map_err(PyValueError::new_err)?;
        outline_rings(outline, step)
    }
    fn rectangles(&self) -> PyResult<Vec<(Pair, Pair)>> {
        Ok(self
            .shape
            .rectangles()
            .map_err(PyValueError::new_err)?
            .into_iter()
            .map(|[a, b]| ((a[0], a[1]), (b[0], b[1])))
            .collect())
    }
    fn shear(
        &self,
        py: Python<'_>,
        center: Pair,
        angle: f64,
        simple: bool,
        target: usize,
        nu: f64,
    ) -> PyResult<(ShearData, ShearData)> {
        py.detach(|| {
            self.shape
                .shear_at([center.0, center.1], angle, form(simple), target, nu)
        })
        .map(shear_data)
        .map_err(PyValueError::new_err)
    }
    fn torsion(&self, py: Python<'_>, simple: bool, target: usize) -> PyResult<TorsionData> {
        py.detach(|| self.shape.torsion(form(simple), target))
            .map(pack)
            .map_err(PyValueError::new_err)
    }
}

#[pyfunction(signature=(code, subclass=None, catalog_id=None))]
fn catalog(code: &str, subclass: Option<&str>, catalog_id: Option<&str>) -> PyResult<Vec<Handle>> {
    let cat = select_catalog(code, catalog_id)?;
    let selected = subclass
        .map(|s| {
            let key = s.trim().to_uppercase();
            cat.subclasses
                .iter()
                .copied()
                .find(|c| c.code == key)
                .ok_or_else(|| {
                    PyValueError::new_err(format!("В семействе {code} нет подкласса {s}"))
                })
        })
        .transpose()?;
    Ok(cat
        .profiles()
        .iter()
        .filter(|p| selected.is_none() || p.subclass() == selected)
        .map(|p| Handle {
            shape: Shape::Rolled(p.clone()),
        })
        .collect())
}

#[pyfunction(signature=(code, name, catalog_id=None))]
fn profile(code: &str, name: &str, catalog_id: Option<&str>) -> PyResult<Handle> {
    let p = select_catalog(code, catalog_id)?
        .find(name)
        .ok_or_else(|| PyValueError::new_err(format!("Профиль {name} не найден в {code}")))?;
    Ok(Handle {
        shape: Shape::Rolled(p.clone()),
    })
}

type TemplateRow = (
    &'static str,
    &'static str,
    &'static str,
    Vec<&'static str>,
    Vec<&'static str>,
);

#[pyfunction]
fn templates() -> Vec<TemplateRow> {
    sections::TEMPLATES
        .iter()
        .map(|t| {
            (
                t.source,
                t.key,
                t.label,
                t.required.to_vec(),
                t.optional.to_vec(),
            )
        })
        .collect()
}

#[pyfunction]
fn create(kind: &str, dims: BTreeMap<String, f64>) -> PyResult<Handle> {
    Shape::from_dimensions(kind, dims)
        .map(|shape| Handle { shape })
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn rcs(
    source: &str,
    dimensions: BTreeMap<String, f64>,
    center: Pair,
    angle: f64,
    simple: bool,
    step: f64,
) -> PyResult<(Values, Vec<Vec<Pair>>)> {
    let program = sections::rcs::Program::parse(source.trim_start_matches('\u{feff}'))
        .map_err(PyValueError::new_err)?;
    if simple && !program.has_blocks() {
        return Err(PyValueError::new_err("В шаблоне нет упрощённой формы"));
    }
    let args = program
        .parameters()
        .iter()
        .map(|name| {
            dimensions
                .get(name)
                .copied()
                .ok_or_else(|| PyValueError::new_err(format!("Не задан параметр {name}")))
        })
        .collect::<PyResult<Vec<_>>>()?;
    if let Some(name) = dimensions
        .keys()
        .find(|k| !program.parameters().contains(k))
    {
        return Err(PyValueError::new_err(format!("Лишний параметр {name}")));
    }
    let outline = program
        .evaluate(&args, form(simple))
        .and_then(|drawing| drawing.placed(center.into(), angle))
        .map_err(PyValueError::new_err)?;
    let props = outline.properties().map_err(PyValueError::new_err)?;
    Ok((values(props), outline_rings(outline, step)?))
}

fn outline_rings(outline: Outline, step: f64) -> PyResult<Vec<Vec<Pair>>> {
    Ok(outline
        .rings(step)
        .map_err(PyValueError::new_err)?
        .into_iter()
        .map(|r| r.into_iter().map(|[y, z]| (y, z)).collect())
        .collect())
}

fn polygon(outer: Vec<Pair>, holes: Vec<Vec<Pair>>) -> PyResult<Outline> {
    let points = |r: Vec<Pair>| r.into_iter().map(|(y, z)| [y, z]).collect::<Vec<_>>();
    Outline::polygon(points(outer), holes.into_iter().map(points).collect())
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn properties(outer: Vec<Pair>, holes: Vec<Vec<Pair>>) -> PyResult<Values> {
    polygon(outer, holes)?
        .properties()
        .map(values)
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn torsion(
    py: Python<'_>,
    outer: Vec<Pair>,
    holes: Vec<Vec<Pair>>,
    open_profile: bool,
    target: usize,
) -> PyResult<TorsionData> {
    let shape = polygon(outer, holes)?;
    py.detach(|| shape.torsion_fem(open_profile, target))
        .map(pack)
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn shear(
    py: Python<'_>,
    parts: Vec<Poly>,
    target: usize,
    nu: f64,
) -> PyResult<(ShearData, ShearData)> {
    let outlines = parts
        .into_iter()
        .map(|(outer, holes)| polygon(outer, holes))
        .collect::<PyResult<Vec<_>>>()?;
    py.detach(|| shear_parts(&outlines, target, nu))
        .map(shear_data)
        .map_err(PyValueError::new_err)
}

#[pymodule]
fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_class::<Handle>()?;
    m.add_function(wrap_pyfunction!(templates, m)?)?;
    m.add("CATALOG_ELEMENTS", sections::CATALOG_ELEMENTS)?;
    m.add("CATALOG_NU", sections::CATALOG_NU.to_vec())?;
    m.add_function(wrap_pyfunction!(families, m)?)?;
    m.add_function(wrap_pyfunction!(catalogs, m)?)?;
    m.add_function(wrap_pyfunction!(standard_catalog, m)?)?;
    m.add_function(wrap_pyfunction!(subclasses, m)?)?;
    m.add_function(wrap_pyfunction!(catalog, m)?)?;
    m.add_function(wrap_pyfunction!(profile, m)?)?;
    m.add_function(wrap_pyfunction!(rcs, m)?)?;
    m.add_function(wrap_pyfunction!(create, m)?)?;
    m.add_function(wrap_pyfunction!(properties, m)?)?;
    m.add_function(wrap_pyfunction!(torsion, m)?)?;
    m.add_function(wrap_pyfunction!(shear, m)?)?;
    Ok(())
}
