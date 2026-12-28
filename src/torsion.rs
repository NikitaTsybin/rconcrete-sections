//! Однородное сечение. Свободное кручение Сен-Венана и нормированная депланация.
//! Метод и источники приведены в TORSION.md.
use crate::{
    rolled::{Family, Representation},
    sub, Curve, Outline, Point, Result, Shape, Standard,
};
use geo::{Intersects, LineString, Polygon, Validation};
use std::f64::consts::PI;
mod fem;
mod joints;

#[derive(Debug, Clone, Copy)]
pub struct Solution {
    pub it: f64,
    pub i_omega: Option<f64>,
    /// Смещение полюса Треффца от центра тяжести сетки, мм, в осях расчёта.
    pub trefftz_offset: Point,
    pub elements: usize,
    pub iterations: usize,
    pub residual: f64,
    pub area_difference: f64,
}

#[derive(Debug)]
pub struct Torsion {
    pub method: &'static str,
    pub result: Solution,
    pub coarse: Option<Solution>,
}

fn analytical(it: f64, method: &'static str) -> Result<Torsion> {
    if !it.is_finite() || it <= 0. {
        return Err("Проверьте размеры сечения".into());
    }
    Ok(Torsion {
        method,
        result: Solution {
            it,
            i_omega: None,
            trefftz_offset: [0.; 2],
            elements: 0,
            iterations: 0,
            residual: 0.,
            area_difference: 0.,
        },
        coarse: None,
    })
}

fn tube(d: f64, t: f64) -> Result<Torsion> {
    let inner = d - 2. * t;
    analytical(
        PI / 32. * (2. * t) * (d + inner) * (d * d + inner * inner),
        "annulus",
    )
}

impl Shape {
    /// Расчёт в локальных осях. target задаёт ориентир числа треугольников мелкой сетки.
    pub fn torsion(&self, form: Representation, target: usize) -> Result<Torsion> {
        let shape = self.outline([0.; 2], 0., form)?;
        match self {
            Shape::Standard(Standard::Circle { d }) => analytical(PI * d.powi(4) / 32., "circle"),
            Shape::Standard(Standard::Annulus { d, t }) => tube(*d, *t),
            Shape::Rolled(p) if p.family == Family::Round => tube(p.h, p.t),
            Shape::Standard(Standard::Ellipse { b, h }) => {
                let (u, v) = (*b / 2., *h / 2.);
                analytical(PI * u.powi(3) * v.powi(3) / (u * u + v * v), "ellipse")
            }
            Shape::Standard(Standard::Rectangle { b, h }) => {
                let (a, b) = (b.min(*h), b.max(*h));
                let sum: f64 = (1..=511)
                    .step_by(2)
                    .map(|k| {
                        let n = k as f64;
                        (n * PI * b / (2. * a)).tanh() / n.powi(5)
                    })
                    .sum();
                analytical(
                    b * a.powi(3) / 3. * (1. - 192. * a * sum / (PI.powi(5) * b)),
                    "rectangle_series",
                )
            }
            _ => shape.torsion_fem(self.is_open_profile(), target),
        }
    }
}

fn validate(rings: &[Vec<Point>]) -> Result<Polygon<f64>> {
    let mut paths = Vec::new();
    for ring in rings {
        if ring.len() < 4
            || ring.first() != ring.last()
            || ring.windows(2).any(|p| p[0] == p[1])
            || ring.iter().flatten().any(|x| !x.is_finite())
        {
            return Err("Проверьте координаты, замыкание и повторяющиеся точки контура".into());
        }
        paths.push(LineString::<f64>::from(ring.clone()));
    }
    let mut paths = paths.into_iter();
    let outer = paths.next().ok_or("Нет внешнего контура")?;
    let holes: Vec<_> = paths.collect();
    if holes
        .iter()
        .enumerate()
        .any(|(i, h)| outer.intersects(h) || holes[..i].iter().any(|g| g.intersects(h)))
    {
        return Err("Проверьте самопересечения, вложенность и касание отверстий".into());
    }
    let poly = Polygon::new(outer, holes);
    if !poly.is_valid() {
        return Err("Недопустимый контур или вложенность отверстий".into());
    }
    Ok(poly)
}

// Iω and A·(Iy+Iz) both scale as length to the sixth power. A fixed
// absolute threshold would change the mesh when changing units.
fn arc_step(props: &crate::Properties, estimate: Solution) -> f64 {
    let step = crate::recipe::ARC_STEP;
    let Some(iw) = estimate.i_omega else {
        return step;
    };
    let [iy, iz, _] = props.inertia;
    let relative = iw / (props.area * (iy + iz));
    if relative < 1e-7 {
        step / 8.
    } else if relative < 1e-5 {
        step / 4.
    } else {
        step
    }
}

impl Outline {
    /// Последнюю вершину можно не дублировать. Вложенность отверстий проверяется.
    pub fn polygon(outer: Vec<Point>, holes: Vec<Vec<Point>>) -> Result<Self> {
        let mut rings: Vec<_> = std::iter::once(outer).chain(holes).collect();
        for r in &mut rings {
            if !r.is_empty() && r.first() != r.last() {
                r.push(r[0]);
            }
        }
        validate(&rings)?;
        let mut paths = rings.into_iter().map(|r| {
            r.windows(2)
                .map(|w| Curve::Line([w[0], w[1]]))
                .collect::<Vec<_>>()
        });
        Ok(Self {
            outer: paths.next().ok_or("Нет внешней границы")?,
            holes: paths.collect(),
        })
    }

    pub fn torsion_fem(&self, open_profile: bool, target: usize) -> Result<Torsion> {
        if !(200..=20000).contains(&target) {
            return Err("Число КЭ должно быть от 200 до 20000".into());
        }
        if open_profile && !self.holes.is_empty() {
            return Err("Iω открытого профиля нельзя запросить для контура с полостями".into());
        }
        let props = self.properties()?;
        let solve = |n, step| {
            let mut rings = self.rings(step)?;
            for p in rings.iter_mut().flatten() {
                *p = sub(*p, props.centroid);
            }
            validate(&rings)?;
            fem::solve(&rings, props.area, n, open_profile)
        };
        let coarse = solve(target / 4, crate::recipe::COARSE_ARC_STEP)?;
        let result = solve(target, arc_step(&props, coarse))?;
        Ok(Torsion {
            result,
            coarse: Some(coarse),
            method: "fem_p2",
        })
    }
}

/// Вклад части в интеграл энергии для единичных сил на всё сечение.
/// compliance = [Cyy, Czz, Cyz] в 1/мм² без множителя 1/G.
#[derive(Debug, Default, Clone, Copy)]
pub struct ShearPart {
    pub area: f64,
    pub compliance: [f64; 3],
    pub elements: usize,
}

#[derive(Debug, Clone)]
pub struct ShearSolution {
    pub torsion: Solution,
    pub area: f64,
    pub kappa: Point,
    pub shear_areas: Point,
    pub compliance: [f64; 3],
    /// Центр сдвига в исходных координатах y,z.
    pub center: Point,
    pub centroid: Point,
    pub iterations: [usize; 2],
    pub residuals: Point,
    pub parts: Vec<ShearPart>,
}

#[derive(Debug, Clone)]
pub struct Shear {
    pub nu: f64,
    pub result: ShearSolution,
    pub coarse: ShearSolution,
}

impl Shape {
    pub fn shear(&self, form: Representation, target: usize, nu: f64) -> Result<Shear> {
        self.shear_at([0.; 2], 0., form, target, nu)
    }
    /// Общая пара сеток, матрицы и депланация для всех значений ν.
    pub fn shear_series(
        &self,
        form: Representation,
        target: usize,
        values: &[f64],
    ) -> Result<Vec<Shear>> {
        let outline = self.outline([0.; 2], 0., form)?;
        calculate_series(&[outline], target, values, self.is_open_profile())
    }
    pub fn shear_at(
        &self,
        center: Point,
        angle: f64,
        form: Representation,
        target: usize,
        nu: f64,
    ) -> Result<Shear> {
        let outline = self.outline(center, angle, form)?;
        calculate_shear(&[outline], target, nu, self.is_open_profile())
    }
}
impl Outline {
    pub fn shear(&self, target: usize, nu: f64) -> Result<Shear> {
        shear_parts(std::slice::from_ref(self), target, nu)
    }
}

/// Однородные части с идеальной связью вдоль общих граней.
/// Вся область имеет общую функцию депланации и две сдвиговые функции.
pub fn shear_parts(parts: &[Outline], target: usize, nu: f64) -> Result<Shear> {
    calculate_shear(parts, target, nu, false)
}

fn calculate_shear(parts: &[Outline], target: usize, nu: f64, open: bool) -> Result<Shear> {
    Ok(calculate_series(parts, target, &[nu], open)?.remove(0))
}

fn calculate_series(
    parts: &[Outline],
    target: usize,
    values: &[f64],
    open: bool,
) -> Result<Vec<Shear>> {
    if parts.is_empty() {
        return Err("Нет частей сечения".into());
    }
    if !(200..=20000).contains(&target) {
        return Err("Число КЭ должно быть от 200 до 20000".into());
    }
    // В нормированной постановке сдвига ν входит через ν/(4(1+ν)).
    // Значение 0.5 вычисляем как предел, без замены на 0.499...
    if values.is_empty()
        || values
            .iter()
            .any(|&nu| !nu.is_finite() || nu <= -1. || nu > 0.5)
    {
        return Err("Коэффициент Пуассона должен быть в интервале (−1, 0.5]".into());
    }
    let props = crate::properties(parts.iter().flat_map(|p| {
        std::iter::once((p.outer.as_slice(), false))
            .chain(p.holes.iter().map(|h| (h.as_slice(), true)))
    }))?;
    let solve = |n, step| {
        let mut rings = Vec::new();
        let mut polygons = Vec::new();
        let mut paths_by_part = Vec::with_capacity(parts.len());
        for part in parts {
            let mut paths = part.rings(step)?;
            for p in paths.iter_mut().flatten() {
                *p = sub(*p, props.centroid);
            }
            paths_by_part.push(paths);
        }
        if parts.len() > 1 {
            joints::reconcile(&mut paths_by_part)?;
        }
        for paths in paths_by_part {
            polygons.push(validate(&paths)?);
            rings.extend(paths);
        }
        fem::combined(
            &rings,
            &polygons,
            props.area,
            props.centroid,
            n,
            values,
            open,
        )
    };
    let coarse = solve(target / 4, crate::recipe::COARSE_ARC_STEP)?;
    let fine = solve(target, arc_step(&props, coarse[0].torsion))?;
    Ok(values
        .iter()
        .zip(coarse)
        .zip(fine)
        .map(|((&nu, coarse), result)| Shear { nu, coarse, result })
        .collect())
}
