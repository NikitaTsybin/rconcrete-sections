//! Адаптировано из Mini FEM, src/plan_trace/sketch.rs. Все размеры в мм.
use crate::Point;
pub const TOLERANCE: f64 = 0.1;
const LIMIT: usize = 4096;
pub fn dist(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
pub fn mid(a: Point, b: Point) -> Point {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
}
pub fn rectangle(a: Point, b: Point) -> Result<Vec<Point>, String> {
    if (a[0] - b[0]).abs() < 1e-6 || (a[1] - b[1]).abs() < 1e-6 {
        return Err("Прямоугольник имеет нулевую ширину или высоту".into());
    }
    Ok(vec![a, [b[0], a[1]], b, [a[0], b[1]]])
}
pub fn ellipse(c: Point, a: Point, b: Point) -> Result<Vec<Point>, String> {
    let r = dist(c, a);
    if r < 1e-6 {
        return Err("Укажите ненулевую первую полуось".into());
    }
    let u = [(a[0] - c[0]) / r, (a[1] - c[1]) / r];
    let v = [-u[1], u[0]];
    let s = ((b[0] - c[0]) * v[0] + (b[1] - c[1]) * v[1]).abs();
    if s < 1e-6 {
        return Err("Укажите ненулевую вторую полуось".into());
    }
    let n = ((std::f64::consts::TAU / (2. * (1. - TOLERANCE / r.max(s)).clamp(-1., 1.).acos()))
        .ceil() as usize)
        .max(96);
    if n > LIMIT {
        return Err("Слишком большой эллипс для точности 0,1 мм".into());
    }
    let n = n.next_multiple_of(4);
    Ok((0..n)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / n as f64;
            [
                c[0] + r * t.cos() * u[0] + s * t.sin() * v[0],
                c[1] + r * t.cos() * u[1] + s * t.sin() * v[1],
            ]
        })
        .collect())
}
#[derive(Clone, Copy)]
pub struct ArcGeometry {
    pub center: Point,
    pub radius: f64,
    pub start: f64,
    pub sweep: f64,
}
impl ArcGeometry {
    pub fn point(self, angle: f64) -> Point {
        let (s, c) = angle.sin_cos();
        [
            self.center[0] + self.radius * c,
            self.center[1] + self.radius * s,
        ]
    }
}
pub fn arc_geometry(a: Point, b: Point, c: Point) -> Result<ArcGeometry, String> {
    let u = [b[0] - a[0], b[1] - a[1]];
    let v = [c[0] - a[0], c[1] - a[1]];
    let d = 2. * (u[0] * v[1] - u[1] * v[0]);
    if d.abs() <= 1e-9 * dist(a, b) * dist(a, c) {
        return Err("Три точки дуги не должны лежать на одной прямой".into());
    }
    let uu = u[0] * u[0] + u[1] * u[1];
    let vv = v[0] * v[0] + v[1] * v[1];
    let o = [
        a[0] + (uu * v[1] - vv * u[1]) / d,
        a[1] + (u[0] * vv - v[0] * uu) / d,
    ];
    let r = dist(a, o);
    if !r.is_finite() || r < 1e-6 {
        return Err("Некорректная дуга".into());
    }
    let angle = |p: Point| (p[1] - o[1]).atan2(p[0] - o[0]);
    let t = angle(a);
    let end = (angle(c) - t).rem_euclid(std::f64::consts::TAU);
    let sweep = if (angle(b) - t).rem_euclid(std::f64::consts::TAU) <= end {
        end
    } else {
        end - std::f64::consts::TAU
    };
    Ok(ArcGeometry {
        center: o,
        radius: r,
        start: t,
        sweep,
    })
}
pub fn arc(a: Point, b: Point, c: Point) -> Result<Vec<Point>, String> {
    let arc = arc_geometry(a, b, c)?;
    let step =
        (2. * (1. - TOLERANCE / arc.radius).clamp(-1., 1.).acos()).min(std::f64::consts::FRAC_PI_6);
    let n = ((arc.sweep.abs() / step).ceil() as usize).max(2);
    if n >= LIMIT {
        return Err("Слишком большая дуга для точности 0,1 мм".into());
    }
    let mut points = (0..=n)
        .map(|i| arc.point(arc.start + arc.sweep * i as f64 / n as f64))
        .collect::<Vec<_>>();
    points[0] = a;
    points[n] = c;
    Ok(points)
}
fn segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = d[0] * d[0] + d[1] * d[1];
    if len < 1e-20 {
        return dist(p, a);
    }
    let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len).clamp(0., 1.);
    dist(p, [a[0] + t * d[0], a[1] + t * d[1]])
}
fn bezier(p: [Point; 4], depth: usize, out: &mut Vec<Point>) -> Result<(), String> {
    if out.len() >= LIMIT {
        return Err("Слишком сложный сплайн (лимит 4096 точек)".into());
    }
    if segment_distance(p[1], p[0], p[3]).max(segment_distance(p[2], p[0], p[3])) <= TOLERANCE {
        out.push(p[3]);
        return Ok(());
    }
    if depth >= 20 {
        return Err("Не удалось аппроксимировать сплайн с точностью 0,1 мм".into());
    }
    let a = mid(p[0], p[1]);
    let b = mid(p[1], p[2]);
    let c = mid(p[2], p[3]);
    let d = mid(a, b);
    let e = mid(b, c);
    let f = mid(d, e);
    bezier([p[0], a, d, f], depth + 1, out)?;
    bezier([f, e, c, p[3]], depth + 1, out)
}
// Один набор кубических сегментов для отрисовки и интегрирования по контуру.
pub(crate) fn spline_segments(
    p: &[Point],
    closed: bool,
    mut visit: impl FnMut([Point; 4]) -> Result<(), String>,
) -> Result<(), String> {
    if p.len() < if closed { 3 } else { 2 } {
        return Err("Недостаточно точек сплайна".into());
    }
    for i in 0..if closed { p.len() } else { p.len() - 1 } {
        let a = p[i];
        let b = p[(i + 1) % p.len()];
        let prev = if i > 0 {
            p[i - 1]
        } else if closed {
            p[p.len() - 1]
        } else {
            [2. * a[0] - b[0], 2. * a[1] - b[1]]
        };
        let next = if i + 2 < p.len() {
            p[i + 2]
        } else if closed {
            p[(i + 2) % p.len()]
        } else {
            [2. * b[0] - a[0], 2. * b[1] - a[1]]
        };
        visit([
            a,
            [a[0] + (b[0] - prev[0]) / 6., a[1] + (b[1] - prev[1]) / 6.],
            [b[0] - (next[0] - a[0]) / 6., b[1] - (next[1] - a[1]) / 6.],
            b,
        ])?;
    }
    Ok(())
}

pub fn spline(p: &[Point], closed: bool) -> Result<Vec<Point>, String> {
    let mut out = Vec::new();
    spline_segments(p, closed, |segment| {
        if out.is_empty() {
            out.push(segment[0]);
        }
        bezier(segment, 0, &mut out)
    })?;
    if closed {
        out.pop();
    }
    Ok(out)
}
