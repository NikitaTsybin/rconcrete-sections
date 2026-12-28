//! Validation of RCS paths in construction coordinates. Only validation uses
//! subdivided arcs. Integration always receives the original analytical curves.
use super::Drawing;
use crate::{
    add, mul,
    sketch::{arc_geometry, dist},
    sub, Curve, Point, Result,
};
use std::f64::consts::TAU;

fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

#[derive(Clone, Copy)]
struct Part {
    a: Point,
    b: Point,
    // Vector from the centre to the middle of this arc, and half its sweep.
    mid: Point,
    angle: f64,
    error: f64,
}
impl Part {
    fn line(a: Point, b: Point) -> Self {
        Self {
            a,
            b,
            mid: [0.; 2],
            angle: 0.,
            error: 0.,
        }
    }
    fn split(self) -> [Self; 2] {
        let c = self.angle.cos();
        let m = add(
            add(self.a, mul(sub(self.b, self.a), 0.5)),
            mul(self.mid, 1. - c),
        );
        let next = |a, b| Self {
            a,
            b,
            mid: mul(
                add(self.mid, sub(add(a, mul(sub(b, a), 0.5)), m)),
                1. / (self.angle / 2.).cos(),
            ),
            angle: self.angle / 2.,
            error: self.error / 4.,
        };
        [next(self.a, m), next(m, self.b)]
    }
    fn distance(self, p: Point) -> f64 {
        let d = sub(self.b, self.a);
        let t = dot(sub(p, self.a), d) / dot(d, d);
        dist(p, add(self.a, mul(d, t.clamp(0., 1.))))
    }
    fn side(self, p: Point) -> f64 {
        cross(sub(self.b, self.a), sub(p, self.a))
    }
    fn crosses_ray(self, p: Point, tol: f64) -> bool {
        if self.error > tol && self.distance(p) <= self.error + tol {
            let [a, b] = self.split();
            return a.crosses_ray(p, tol) ^ b.crosses_ray(p, tol);
        }
        (self.a[1] > p[1]) != (self.b[1] > p[1]) && (self.side(p) > 0.) == (self.b[1] > self.a[1])
    }
}
// The chord deviation is bounded by max |r''| * span² / 8. Refine only
// close pairs so a small gap is not lost and tangency is not missed.
fn contact(a: Part, b: Part, tol: f64, shared: Option<Point>) -> bool {
    let margin = tol + a.error + b.error;
    for k in 0..2 {
        if a.a[k].max(a.b[k]) + margin < b.a[k].min(b.b[k])
            || b.a[k].max(b.b[k]) + margin < a.a[k].min(a.b[k])
        {
            return false;
        }
    }
    let near = a
        .distance(b.a)
        .min(a.distance(b.b))
        .min(b.distance(a.a))
        .min(b.distance(a.b))
        <= margin;
    if !near && !(a.side(b.a) * a.side(b.b) < 0. && b.side(a.a) * b.side(a.b) < 0.) {
        return false;
    }
    if a.error.max(b.error) > tol {
        let (p, q) = if a.error > b.error { (a, b) } else { (b, a) };
        return p.split().into_iter().any(|s| contact(s, q, tol, shared));
    }
    if let Some(p) = shared {
        let other = |s: Part| {
            if s.a == p {
                Some(s.b)
            } else if s.b == p {
                Some(s.a)
            } else {
                None
            }
        };
        if let (Some(u), Some(v)) = (other(a), other(b)) {
            // Adjacent edges may share their vertex but cannot double back.
            return dot(sub(u, p), sub(v, p)) > 0.
                && (a.distance(v) <= tol || b.distance(u) <= tol);
        }
    }
    true
}

fn parts(ring: &[Curve], tol: f64) -> Result<Vec<Part>> {
    let mut out = Vec::new();
    for curve in ring {
        let (o, u, v, start, span, first, last) = match *curve {
            Curve::Line([a, b]) => {
                out.push(Part::line(a, b));
                continue;
            }
            Curve::Arc([a, m, b]) => {
                let g = arc_geometry(a, m, b)?;
                (
                    g.center,
                    [g.radius, 0.],
                    [0., g.radius],
                    g.start,
                    g.sweep,
                    a,
                    b,
                )
            }
            Curve::Circle([o, p]) => {
                let u = sub(p, o);
                (o, u, [-u[1], u[0]], 0., TAU, p, p)
            }
            Curve::Ellipse([o, p, q]) => (o, sub(p, o), sub(q, o), 0., TAU, p, p),
            Curve::Spline(..) => return Err("Сплайн не входит в формат RCS".into()),
        };
        let n = (span.abs() * 24. / TAU).ceil().max(2.) as usize;
        let step = span / n as f64;
        let error = dist(u, [0.; 2]).max(dist(v, [0.; 2])) * step * step / 8.;
        let vector = |t: f64| add(mul(u, t.cos()), mul(v, t.sin()));
        let mut a = first;
        for i in 1..=n {
            let t = start + step * i as f64;
            let b = if i == n { last } else { add(o, vector(t)) };
            if !error.is_finite() || !dist(a, b).is_finite() {
                return Err("Некорректная дуга".into());
            }
            out.push(Part {
                a,
                b,
                mid: vector(t - step / 2.),
                angle: step / 2.,
                error,
            });
            a = b;
        }
    }
    if out.len() < 3 || out.iter().any(|s| dist(s.a, s.b) <= tol) {
        return Err("Вырожденная грань".into());
    }
    for (i, &a) in out.iter().enumerate() {
        for (j, &b) in out[..i].iter().enumerate() {
            let joint = if j + 1 == i {
                Some(a.a)
            } else if j == 0 && i + 1 == out.len() {
                Some(a.b)
            } else {
                None
            };
            if contact(a, b, tol, joint) {
                return Err("Самопересечение или касание контура".into());
            }
        }
    }
    Ok(out)
}

impl Drawing {
    /// Check the geometry of a finished RCS drawing, independently of winding.
    pub fn validate_topology(&self, simple: bool) -> Result<()> {
        let first = self
            .outline
            .outer
            .first()
            .ok_or("Пустой контур")?
            .controls()[0];
        let size = self
            .outline
            .outer
            .iter()
            .flat_map(Curve::controls)
            .map(|p| dist(*p, first))
            .fold(0., f64::max);
        if !size.is_finite() || size <= 0. {
            return Err("Вырожденное сечение".into());
        }
        let tol = 1e-10 * size;
        let outer = parts(&self.outline.outer, tol)?;
        let inside =
            |ring: &[Part], p: Point| ring.iter().fold(false, |v, s| v ^ s.crosses_ray(p, tol));
        let touches = |a: &[Part], b: &[Part]| {
            a.iter()
                .any(|s| b.iter().any(|t| contact(*s, *t, tol, None)))
        };
        let mut holes: Vec<Vec<Part>> = vec![];
        for (i, ring) in self.outline.holes.iter().enumerate() {
            let hole = parts(ring, tol).map_err(|e| format!("Отверстие {} · {e}", i + 1))?;
            if !inside(&outer, hole[0].a) || touches(&outer, &hole) {
                return Err(format!(
                    "Отверстие {} должно находиться строго внутри внешнего контура",
                    i + 1
                ));
            }
            for (j, h) in holes.iter().enumerate() {
                if touches(h, &hole) || inside(h, hole[0].a) || inside(&hole, h[0].a) {
                    return Err(format!(
                        "Отверстия {} и {} пересекаются, касаются или вложены",
                        j + 1,
                        i + 1
                    ));
                }
            }
            holes.push(hole);
        }
        if simple && !self.blocks.is_empty() {
            let edges = outer
                .into_iter()
                .chain(holes.into_iter().flatten())
                .collect::<Vec<_>>();
            check_blocks(&edges, &self.blocks, tol)?;
        }
        Ok(())
    }
}

// On each open strip between consecutive vertex ordinates the intervals of
// an orthogonal section are constant. Compare their complete union, not area.
fn check_blocks(edges: &[Part], blocks: &[[Point; 2]], tol: f64) -> Result<()> {
    let mut cuts = Vec::new();
    for e in edges {
        if e.error != 0. || ((e.a[0] - e.b[0]).abs() > tol && (e.a[1] - e.b[1]).abs() > tol) {
            return Err("Для блоков нужен прямоугольный ступенчатый контур".into());
        }
        cuts.push(e.a[0]);
    }
    for &[a, b] in blocks {
        if (0..2).any(|k| !a[k].is_finite() || !b[k].is_finite() || b[k] - a[k] <= tol) {
            return Err("Вырожденный блок".into());
        }
        cuts.extend([a[0], b[0]]);
    }
    cuts.sort_by(f64::total_cmp);
    for pair in cuts.windows(2) {
        if pair[1] - pair[0] <= tol {
            continue;
        }
        let x = pair[0] + (pair[1] - pair[0]) / 2.;
        let mut ends = edges
            .iter()
            .filter(|e| (e.a[0] < x) != (e.b[0] < x))
            .map(|e| e.a[1])
            .collect::<Vec<_>>();
        ends.sort_by(f64::total_cmp);
        let mut spans = blocks
            .iter()
            .filter(|[a, b]| a[0] < x && x < b[0])
            .map(|[a, b]| (a[1], b[1]))
            .collect::<Vec<_>>();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut union: Vec<f64> = vec![];
        for (lo, hi) in spans {
            if let Some(last) = union.last_mut() {
                if lo < *last - tol {
                    return Err("Блоки перекрываются".into());
                }
                if lo <= *last + tol {
                    *last = hi;
                    continue;
                }
            }
            union.extend([lo, hi]);
        }
        if union.len() != ends.len() || union.iter().zip(ends).any(|(a, b)| (a - b).abs() > tol) {
            return Err("Блоки не совпадают с упрощённым контуром".into());
        }
    }
    Ok(())
}
