use super::Solution;
use geo::{Contains, Polygon};
mod direct;
mod shear;
use crate::{add, mul, sub, Point, Result};
pub(super) use shear::combined;
use spade::{
    AngleLimit, ConstrainedDelaunayTriangulation, Point2, RefinementParameters, Triangulation,
};
use std::collections::{BTreeMap, HashSet};

pub(super) const MAX_VERTICES: usize = 24000;
const MID: [[f64; 3]; 3] = [[0., 0.5, 0.5], [0.5, 0., 0.5], [0.5, 0.5, 0.]];

struct Element {
    part: usize,
    p: [Point; 3],
    nodes: [usize; 6],
    area: f64,
    grad: [Point; 3],
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

impl Element {
    fn new(p: [Point; 3], nodes: [usize; 6]) -> Result<Self> {
        let [u, v] = sub(p[1], p[0]);
        let [x, y] = sub(p[2], p[0]);
        let d = u * y - v * x;
        if !d.is_finite() || d == 0. {
            return Err("Вырожденный треугольник".into());
        }
        let grad = [[v - y, x - u], [y, -x], [-v, u]].map(|g| mul(g, 1. / d));
        Ok(Self {
            part: 0,
            p,
            nodes,
            area: d.abs() / 2.,
            grad,
        })
    }
    fn at(&self, l: [f64; 3]) -> Point {
        add(
            add(mul(self.p[0], l[0]), mul(self.p[1], l[1])),
            mul(self.p[2], l[2]),
        )
    }
    // Квадратичные узлы 0,1,2 — вершины, следующие три — середины 01,12,20.
    fn gradients(&self, l: [f64; 3]) -> [Point; 6] {
        let mut g = [[0.; 2]; 6];
        for i in 0..3 {
            let j = (i + 1) % 3;
            g[i] = mul(self.grad[i], 4. * l[i] - 1.);
            g[i + 3] = add(mul(self.grad[i], 4. * l[j]), mul(self.grad[j], 4. * l[i]));
        }
        g
    }
    fn value(&self, l: [f64; 3], w: &[f64]) -> f64 {
        let mut value = 0.;
        for i in 0..3 {
            value += l[i] * (2. * l[i] - 1.) * w[self.nodes[i]]
                + 4. * l[i] * l[(i + 1) % 3] * w[self.nodes[i + 3]];
        }
        value
    }
}

fn mesh(
    rings: &[Vec<Point>],
    target: usize,
    area: f64,
    parts: &[Polygon<f64>],
) -> Result<(Vec<Element>, usize)> {
    let multi = parts.len() > 1;
    let mut cdt = ConstrainedDelaunayTriangulation::<Point2<f64>>::new();
    let mut boundaries = Vec::new();
    for ring in rings {
        let mut ids = Vec::new();
        for &[x, y] in &ring[..ring.len() - 1] {
            if cdt.num_vertices() >= MAX_VERTICES {
                return Err("Слишком много точек границы".into());
            }
            ids.push(
                cdt.insert(Point2::new(x, y))
                    .map_err(|_| "Неверная координата КЭ")?,
            );
        }
        boundaries.push(ids);
    }
    let mut edges = BTreeMap::new();
    for ids in boundaries {
        for (&a, &b) in ids.iter().zip(ids.iter().cycle().skip(1)) {
            let added = cdt.try_add_constraint(a, b);
            if a == b || added.is_empty() {
                return Err("Пересечение границ КЭ".into());
            }
            if multi {
                for edge in added {
                    let uses = edges.entry(edge.as_undirected()).or_insert(0);
                    *uses += 1;
                    if *uses > 2 {
                        return Err("Несколько совпадающих граней".into());
                    }
                }
            }
        }
    }
    // Правило чётности при уточнении должно видеть только границы материала.
    // Общие отрезки временно снимаем, сохраняя цепочки узлов для швов.
    let max_area = 1.6 * area / target as f64;
    let mut seams = Vec::new();
    for (edge, count) in edges {
        if count != 2 {
            continue;
        }
        let [a, b] = cdt.undirected_edge(edge).vertices().map(|v| v.fix());
        let x = cdt.vertex(a).position();
        let y = cdt.vertex(b).position();
        if !cdt.remove_constraint_edge(edge) {
            return Err("Не удалось выделить общий шов".into());
        }
        let length = (y.x - x.x).hypot(y.y - x.y);
        let spacing = max_area.sqrt();
        // Short interfaces need resolution even if the global mesh would
        // fit a single element across the entire seam. Grade towards both tips.
        let short = length < 0.15 * area.sqrt() && length < 12. * spacing;
        let uniform = (length / spacing).ceil() as usize;
        let segments = if short {
            uniform.max(if target < 2500 { 8 } else { 16 })
        } else {
            uniform.max(1)
        };
        if segments > MAX_VERTICES - cdt.num_vertices() {
            return Err("Слишком много узлов шва".into());
        }
        let mut start = a;
        for i in 1..segments {
            let u = i as f64 / segments as f64;
            let t = if short {
                0.5 * (1. - (std::f64::consts::PI * u).cos())
            } else {
                u
            };
            let p = Point2::new(x.x + (y.x - x.x) * t, x.y + (y.y - x.y) * t);
            let next = cdt.insert(p).map_err(|_| "Неверная координата шва")?;
            seams.push((start, next));
            start = next;
        }
        seams.push((start, b));
    }
    let params = RefinementParameters::new()
        .exclude_outer_faces(true)
        .with_angle_limit(AngleLimit::from_deg(24.))
        .with_max_allowed_area(max_area)
        .with_max_additional_vertices(MAX_VERTICES - cdt.num_vertices());
    let refined = cdt.refine(params);
    if !refined.refinement_complete {
        return Err("Предел уточнения сетки кручения. Уменьшите число КЭ".into());
    }
    for (a, b) in seams {
        if cdt.try_add_constraint(a, b).is_empty() {
            return Err("Не удалось восстановить общий шов".into());
        }
    }
    let outside: HashSet<_> = refined.excluded_faces.into_iter().collect();
    let mut indices = BTreeMap::new();
    let mut elements = Vec::new();
    for f in cdt.inner_faces() {
        if !multi && outside.contains(&f.fix()) {
            continue;
        }
        let vertices = f.vertices();
        let p = vertices
            .each_ref()
            .map(|v| [v.position().x, v.position().y]);
        // Внутренние швы — ограничения триангуляции, но не границы пустот.
        let mut part = 0;
        if multi {
            let [y, z] = mul(add(add(p[0], p[1]), p[2]), 1. / 3.);
            let center = geo::Point::new(y, z);
            let mut owners = parts
                .iter()
                .enumerate()
                .filter(|(_, r)| r.contains(&center));
            let Some((id, _)) = owners.next() else {
                continue;
            };
            if owners.next().is_some() {
                return Err("Части сечения перекрываются".into());
            }
            part = id;
        }
        let ids = vertices.map(|v| v.fix().index());
        let nodes = std::array::from_fn(|i| {
            let a = ids[i % 3];
            let b = if i < 3 { a } else { ids[(i + 1) % 3] };
            let next = indices.len();
            *indices.entry((a.min(b), a.max(b))).or_insert(next)
        });
        let mut element = Element::new(p, nodes)?;
        element.part = part;
        elements.push(element);
    }
    if elements.is_empty() {
        return Err("Пустая сетка кручения".into());
    }
    // Отдельно проверяем область сетки по ломаным, без ошибки аппроксимации дуг.
    let polygon_area: f64 = if multi {
        use geo::Area;
        parts.iter().map(|p| p.unsigned_area()).sum()
    } else {
        rings
            .iter()
            .enumerate()
            .map(|(i, ring)| {
                let double_area: f64 = ring
                    .windows(2)
                    .map(|p| p[0][0] * p[1][1] - p[0][1] * p[1][0])
                    .sum();
                if i == 0 {
                    double_area.abs() / 2.
                } else {
                    -double_area.abs() / 2.
                }
            })
            .sum()
    };
    let integrated: f64 = elements.iter().map(|e| e.area).sum();
    if polygon_area <= 0.
        || !polygon_area.is_finite()
        || (integrated / polygon_area - 1.).abs() > 1e-8
    {
        return Err("Площадь сетки не соответствует контуру с учётом отверстий".into());
    }
    if multi {
        // Узел середины ребра общий только у элементов с общей гранью.
        let mut owner = vec![None; indices.len()];
        let mut neighbours = vec![HashSet::<usize>::new(); parts.len()];
        for e in &elements {
            for &node in &e.nodes[3..] {
                if let Some(other) = owner[node].replace(e.part) {
                    if other != e.part {
                        neighbours[e.part].insert(other);
                        neighbours[other].insert(e.part);
                    }
                }
            }
        }
        let mut connected = HashSet::from([0usize]);
        let mut stack = vec![0];
        while let Some(i) = stack.pop() {
            for &j in &neighbours[i] {
                if connected.insert(j) {
                    stack.push(j);
                }
            }
        }
        if connected.len() != parts.len() {
            return Err(
                "Нужна общая грань. Раздельные части и точечные контакты не поддерживаются".into(),
            );
        }
    }
    Ok((elements, indices.len()))
}

struct System {
    factor: std::cell::OnceCell<Option<direct::Factor>>,
    rows: Vec<Vec<(usize, f64)>>,
    rhs: Vec<f64>,
}

impl System {
    // ∫ grad(v)·grad(ω) dA = ∫ grad(v)·[z,−y] dA.
    fn assemble(elements: &[Element], n: usize) -> Self {
        let mut rows: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
        let mut rhs = vec![0.; n];
        for el in elements {
            let mut k = [[0.; 6]; 6];
            for l in MID {
                let [y, z] = el.at(l);
                let g = el.gradients(l);
                for i in 0..6 {
                    rhs[el.nodes[i]] += el.area / 3. * dot(g[i], [z, -y]);
                    for j in 0..6 {
                        k[i][j] += el.area / 3. * dot(g[i], g[j]);
                    }
                }
            }
            for (i, &a) in el.nodes.iter().enumerate() {
                if a == 0 {
                    continue;
                }
                for (j, &b) in el.nodes.iter().enumerate() {
                    if b == 0 {
                        continue;
                    }
                    if let Some((_, v)) = rows[a].iter_mut().find(|(col, _)| *col == b) {
                        *v += k[i][j];
                    } else {
                        rows[a].push((b, k[i][j]));
                    }
                }
            }
        }
        // Фиксируем одну степень свободы для исключения произвольной постоянной.
        rows[0].push((0, 1.));
        rhs[0] = 0.;
        Self {
            factor: std::cell::OnceCell::new(),
            rows,
            rhs,
        }
    }

    fn apply(&self, x: &[f64], out: &mut [f64]) {
        for (row, v) in self.rows.iter().zip(out) {
            *v = row.iter().map(|&(i, a)| a * x[i]).sum();
        }
    }

    fn direct(&self, rhs: &[f64], norm: f64) -> Option<(Vec<f64>, usize, f64)> {
        let factor = self
            .factor
            .get_or_init(|| direct::Factor::new(&self.rows))
            .as_ref()?;
        let solution = factor.solve(rhs);
        let mut work = vec![0.; rhs.len()];
        self.apply(&solution, &mut work);
        let rel = work
            .iter()
            .zip(rhs)
            .map(|(v, w)| (v - w).powi(2))
            .sum::<f64>()
            .sqrt()
            / norm;
        (rel <= 1e-9).then_some((solution, 1, rel))
    }

    fn solve(&self, rhs: &[f64]) -> Result<(Vec<f64>, usize, f64)> {
        self.solve_with_limit(rhs, 8000)
    }

    fn solve_with_limit(&self, rhs: &[f64], limit: usize) -> Result<(Vec<f64>, usize, f64)> {
        fn product(a: &[f64], b: &[f64]) -> f64 {
            a.iter().zip(b).map(|(x, y)| x * y).sum()
        }
        let n = rhs.len();
        let inv: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                row.iter()
                    .find(|(j, _)| i == *j)
                    .map_or(0., |&(_, a)| 1. / a)
            })
            .collect();
        if inv.iter().any(|d| *d <= 0. || !d.is_finite()) {
            return Err("Вырожденная матрица кручения".into());
        }
        let mut x = vec![0.; n];
        let mut r = rhs.to_vec();
        let norm = product(&r, &r).sqrt();
        if norm == 0. {
            return Ok((x, 0, 0.));
        }
        // A successful fallback also serves the remaining RHS on this mesh.
        let tried_direct = cfg!(feature = "catalog-direct") || self.factor.get().is_some();
        if tried_direct {
            if let Some(result) = self.direct(rhs, norm) {
                return Ok(result);
            }
        }
        let mut attempted = 0;
        let mut p: Vec<_> = inv.iter().zip(&r).map(|(a, b)| a * b).collect();
        let mut work = vec![0.; n];
        let mut rz = product(&r, &p);
        for it in 1..=limit {
            attempted = it;
            self.apply(&p, &mut work);
            let d = product(&p, &work);
            if d <= 0. || !d.is_finite() {
                break;
            }
            let alpha = rz / d;
            for i in 0..n {
                x[i] += alpha * p[i];
                r[i] -= alpha * work[i];
            }
            if product(&r, &r).sqrt() <= norm * 1e-10 {
                self.apply(&x, &mut work);
                for i in 0..n {
                    r[i] = rhs[i] - work[i];
                }
                let rel = product(&r, &r).sqrt() / norm;
                if rel <= 1e-9 {
                    return Ok((x, it, rel));
                }
                for i in 0..n {
                    p[i] = inv[i] * r[i];
                }
                rz = product(&r, &p);
                continue;
            }
            for i in 0..n {
                work[i] = inv[i] * r[i];
            }
            let next = product(&r, &work);
            let beta = next / rz;
            for i in 0..n {
                p[i] = work[i] + beta * p[i];
            }
            rz = next;
        }
        if !tried_direct {
            if let Some((x, n, rel)) = self.direct(rhs, norm) {
                return Ok((x, attempted + n, rel));
            }
        }
        Err("Не достигнута сходимость решения системы КЭ сечения".into())
    }
}

// Квадрат депланации имеет степень 4. Шесть точек интегрирования по треугольнику.
fn integrate(elements: &[Element], w: &[f64], mut visit: impl FnMut(f64, Point, f64)) {
    for el in elements {
        for (a, weight) in [
            (0.445948490915965, 0.223381589678011),
            (0.091576213509771, 0.109951743655322),
        ] {
            for i in 0..3 {
                let mut l = [a; 3];
                l[i] = 1. - 2. * a;
                visit(el.area * weight, el.at(l), el.value(l, w));
            }
        }
    }
}

fn warping(elements: &[Element], w: &[f64], open: bool) -> Result<(Point, Option<f64>)> {
    // Проекция на дополнение к {1,y,z} задаёт нулевое среднее и главную секториальную координату.
    let mut a = 0.;
    let mut y0 = 0.;
    let mut z0 = 0.;
    let mut w0 = 0.;
    integrate(elements, w, |d, [y, z], v| {
        a += d;
        y0 += y * d;
        z0 += z * d;
        w0 += v * d;
    });
    y0 /= a;
    z0 /= a;
    w0 /= a;
    let (mut yy, mut yz, mut zz, mut yw, mut zw) = (0., 0., 0., 0., 0.);
    integrate(elements, w, |d, [y, z], v| {
        let (y, z, v) = (y - y0, z - z0, v - w0);
        yy += d * y * y;
        yz += d * y * z;
        zz += d * z * z;
        yw += d * y * v;
        zw += d * z * v;
    });
    let det = yy * zz - yz * yz;
    if det <= 0. {
        return Err("Вырожденные оси сечения".into());
    }
    let u = (yw * zz - zw * yz) / det;
    let v = (zw * yy - yw * yz) / det;
    // При переносе полюса в T функция депланации меняется на -zT*y + yT*z.
    // Начало координат сетки может не совпадать с её центром тяжести.
    let offset = [-v - y0, u - z0];
    if !offset.iter().all(|x| x.is_finite()) {
        return Err("Не определён полюс Треффца".into());
    }
    if !open {
        return Ok((offset, None));
    }
    let mut iw = 0.;
    integrate(elements, w, |d, [y, z], value| {
        iw += d * (value - w0 - u * (y - y0) - v * (z - z0)).powi(2);
    });
    Ok((offset, Some(iw)))
}

pub(super) fn solve(
    rings: &[Vec<Point>],
    area: f64,
    target: usize,
    open: bool,
) -> Result<Solution> {
    let (elements, n) = mesh(rings, target, area, &[])?;
    torsion(&elements, &System::assemble(&elements, n), area, open)
}

fn torsion(elements: &[Element], system: &System, area: f64, open: bool) -> Result<Solution> {
    let (w, iterations, residual) = system.solve(&system.rhs)?;
    // Интеграл энергии без вычитания двух больших близких величин для тонких стенок.
    let mut it = 0.;
    let mut mesh_area = 0.;
    for e in elements {
        mesh_area += e.area;
        for l in MID {
            let [y, z] = e.at(l);
            let mut v = [-z, y];
            for (g, i) in e.gradients(l).into_iter().zip(e.nodes) {
                v = add(v, mul(g, w[i]));
            }
            it += dot(v, v) * e.area / 3.;
        }
    }
    let (trefftz_offset, i_omega) = warping(elements, &w, open)?;
    if !it.is_finite() || it <= 0. || i_omega.is_some_and(|v| !v.is_finite()) {
        return Err("Некорректный результат кручения".into());
    }
    Ok(Solution {
        it,
        i_omega,
        trefftz_offset,
        elements: elements.len(),
        iterations,
        residual,
        area_difference: mesh_area / area - 1.,
    })
}

#[cfg(all(test, not(feature = "catalog-direct")))]
mod tests {
    use super::*;
    #[test]
    fn fallback_reuses_factor_and_checks_residual() {
        let system = System {
            factor: Default::default(),
            rows: vec![vec![(0, 2.), (1, -1.)], vec![(0, -1.), (1, 2.)]],
            rhs: vec![1., 0.],
        };
        let (_, it, _) = system.solve(&[1., 1.]).unwrap();
        assert_eq!(it, 1);
        assert!(system.factor.get().is_none());
        let (x, it, r) = system.solve_with_limit(&system.rhs, 1).unwrap();
        assert_eq!(it, 2);
        assert!((x[0] - 2. / 3.).abs() < 1e-12 && (x[1] - 1. / 3.).abs() < 1e-12);
        assert!(r < 1e-12 && system.factor.get().unwrap().is_some());
        let (_, it, r) = system.solve(&[0., 1.]).unwrap();
        assert!(it == 1 && r < 1e-12);
        let singular = System {
            factor: Default::default(),
            rows: vec![vec![(0, 1.), (1, 1.)], vec![(0, 1.), (1, 1.)]],
            rhs: vec![1., 0.],
        };
        assert!(singular.solve_with_limit(&singular.rhs, 0).is_err());
    }
}
