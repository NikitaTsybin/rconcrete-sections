//! Характеристики исходных контуров, без сетки и приведения по модулям.
//! Оси y вправо, z вверх. Длины в мм. Iyz = ∫(y-yc)(z-zc) dA.
use crate::sketch;
use crate::{add, mul, sub, Curve, Point, Result};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, Debug)]
pub struct Properties {
    pub area: f64,
    pub centroid: Point,
    /// Sy, Sz относительно начала координат.
    pub statics: Point,
    /// Центральные моменты Iy, Iz, Iyz.
    pub inertia: [f64; 3],
    pub radii: Point,
    /// [Wy по z min/max, Wz по y min/max], положительные величины.
    pub moduli: [Point; 2],
    /// Главные центральные моменты по убыванию.
    pub principal: Point,
    /// Угол оси Imax от +y против часовой стрелки. При равных моментах ось не выделена.
    pub angle_deg: Option<f64>,
    pub bounds: [Point; 2],
    pub regions: usize,
}

// Интегралы в порядке 1, y, z, z², y², yz. Суммирование с компенсацией
// потерь при вычитании полости из внешнего контура тонкостенного профиля.
#[derive(Default)]
struct Sums {
    sum: [f64; 6],
    correction: [f64; 6],
}

impl Sums {
    fn push(&mut self, values: [f64; 6]) {
        for (i, x) in values.into_iter().enumerate() {
            let a = self.sum[i];
            let t = a + x;
            self.correction[i] += if a.abs() >= x.abs() {
                (a - t) + x
            } else {
                (x - t) + a
            };
            self.sum[i] = t;
        }
    }

    fn values(&self) -> [f64; 6] {
        std::array::from_fn(|i| self.sum[i] + self.correction[i])
    }

    // Симметричная форма теоремы Грина для однородного монома степени k:
    // ∫ f dA = ∮ f(y dz − z dy)/(k+2). Для отрезка интегрируем явно.
    fn line(&mut self, [y, z]: Point, [u, v]: Point) {
        let d = y * v - z * u;
        self.push([
            d / 2.,
            d * (y + u) / 6.,
            d * (z + v) / 6.,
            d * (z * z + z * v + v * v) / 12.,
            d * (y * y + y * u + u * u) / 12.,
            d * (2. * y * z + y * v + u * z + 2. * u * v) / 24.,
        ]);
    }

    fn node(&mut self, [y, z]: Point, [dy, dz]: Point, weight: f64) {
        let d = weight * (y * dz - z * dy);
        self.push([
            d / 2.,
            d * y / 3.,
            d * z / 3.,
            d * z * z / 4.,
            d * y * y / 4.,
            d * y * z / 4.,
        ]);
    }
}

struct Ring {
    sums: Sums,
    lo: Point,
    hi: Point,
}

impl Ring {
    fn new() -> Self {
        Self {
            sums: Sums::default(),
            lo: [f64::INFINITY; 2],
            hi: [f64::NEG_INFINITY; 2],
        }
    }
    fn include(&mut self, p: Point) {
        for (i, v) in p.into_iter().enumerate() {
            self.lo[i] = self.lo[i].min(v);
            self.hi[i] = self.hi[i].max(v);
        }
    }

    // Полный круг и эллипс. u, v — векторы полуосей.
    fn ellipse(&mut self, [y, z]: Point, u: Point, v: Point) {
        let a = PI * (u[0] * v[1] - u[1] * v[0]).abs();
        let delta = [u[0].hypot(v[0]), u[1].hypot(v[1])];
        self.include(sub([y, z], delta));
        self.include(add([y, z], delta));
        self.sums.push([
            a,
            a * y,
            a * z,
            a * (z * z + delta[1] * delta[1] / 4.),
            a * (y * y + delta[0] * delta[0] / 4.),
            a * (y * z + (u[0] * u[1] + v[0] * v[1]) / 4.),
        ]);
    }

    fn arc(&mut self, [a, b, c]: [Point; 3]) -> Result<()> {
        let arc = sketch::arc_geometry(a, b, c)?;
        self.include(a);
        self.include(c);
        // Для W нужны истинные крайние волокна, узлы квадратуры их не содержат.
        for i in 0..4 {
            let t = i as f64 * FRAC_PI_2;
            if ((t - arc.start) * arc.sweep.signum()).rem_euclid(TAU) <= arc.sweep.abs() {
                self.include(arc.point(t));
            }
        }
        // При восстановлении дуги по трём точкам один и тот же угол может
        // оказаться по разные стороны от кратного 10°. Зеркальным дугам нужна
        // одинаковая квадратура. Сам угол и пределы интегрирования не меняем.
        let steps = arc.sweep.abs() / (PI / 18.);
        let count = (steps - 1024. * f64::EPSILON * steps).ceil().max(1.) as usize;
        let half = arc.sweep / (2. * count as f64);
        let x = (3.0_f64 / 5.).sqrt();
        for j in 0..count {
            let mid = arc.start + (2 * j + 1) as f64 * half;
            for (node, w) in [(-x, 5. / 9.), (0., 8. / 9.), (x, 5. / 9.)] {
                let (s, c) = (mid + node * half).sin_cos();
                let radial = mul([c, s], arc.radius);
                self.sums
                    .node(add(arc.center, radial), [-radial[1], radial[0]], half * w);
            }
        }
        Ok(())
    }

    fn cubic(&mut self, [a, b, c, d]: [Point; 4]) {
        // Коэффициенты Безье в степенном базисе.
        let u = mul(sub(b, a), 3.);
        let v = mul(sub(sub(c, b), sub(b, a)), 3.);
        let w = sub(sub(d, a), add(u, v));
        let at = |t: f64| add(a, mul(add(u, mul(add(v, mul(w, t)), t)), t));
        self.include(a);
        self.include(d);
        for i in 0..2 {
            let (p, q, r) = (3. * w[i], 2. * v[i], u[i]);
            let disc = q * q - 4. * p * r;
            if disc < 0. {
                continue;
            }
            let h = -0.5 * (q + disc.sqrt().copysign(q));
            // Линейная производная или кратный корень в начале сегмента.
            let roots = if p == 0. {
                [if q == 0. { 0. } else { -r / q }, 0.]
            } else {
                [h / p, if h == 0. { 0. } else { r / h }]
            };
            for t in roots {
                if t > 0. && t < 1. {
                    self.include(at(t));
                }
            }
        }
        // Степень подынтегрального полинома не выше 11.
        for (x, weight) in [
            (0.2386191860831969, 0.4679139345726910),
            (0.6612093864662645, 0.3607615730481386),
            (0.9324695142031521, 0.1713244923791704),
        ] {
            for t in [(1. - x) / 2., (1. + x) / 2.] {
                self.sums.node(
                    at(t),
                    add(u, mul(add(mul(v, 2.), mul(w, 3. * t)), t)),
                    weight / 2.,
                );
            }
        }
    }

    fn integrate(curves: &[Curve], origin: Point) -> Result<Self> {
        let mut ring = Self::new();
        let local = |p| sub(p, origin);
        for curve in curves {
            match curve {
                Curve::Line(points) => {
                    let [a, b] = points.map(local);
                    ring.include(a);
                    ring.include(b);
                    ring.sums.line(a, b);
                }
                Curve::Arc(points) => ring.arc(points.map(local))?,
                Curve::Circle([o, p]) => {
                    let u = sub(*p, *o);
                    ring.ellipse(local(*o), u, [-u[1], u[0]]);
                }
                Curve::Ellipse([o, p, q]) => ring.ellipse(local(*o), sub(*p, *o), sub(*q, *o)),
                Curve::Spline(points, closed) => {
                    sketch::spline_segments(points, *closed, |part| {
                        ring.cubic(part.map(local));
                        Ok(())
                    })?
                }
            }
        }
        Ok(ring)
    }
}

/// Интегрирует замкнутые контуры. Второй компонент пары — признак отверстия.
/// Внешняя область и отверстие могут иметь любое направление обхода.
/// Геометрическую корректность взаимного расположения областей проверяет вызывающая программа.
pub fn properties<'a>(input: impl IntoIterator<Item = (&'a [Curve], bool)>) -> Result<Properties> {
    let contours: Vec<_> = input.into_iter().collect();
    let mut bounds = Ring::new();
    let mut regions = 0;
    for &(curves, hole) in &contours {
        validate_ring(curves)?;
        if hole {
            continue;
        }
        regions += 1;
        match curves {
            [Curve::Circle([o, _])] | [Curve::Ellipse([o, _, _])] => bounds.include(*o),
            _ => {
                for p in curves.iter().flat_map(Curve::controls) {
                    bounds.include(*p);
                }
            }
        }
    }
    if regions == 0 {
        return Err("Нет внешнего контура".into());
    }
    let origin = mul(add(bounds.lo, bounds.hi), 0.5);
    let mut total = Sums::default();
    let mut extents = Ring::new();
    for (curves, hole) in contours {
        let ring = Ring::integrate(curves, origin)?;
        let m = ring.sums.values();
        if !m[0].is_finite() || m[0] == 0. {
            return Err("Вырожденный контур".into());
        }
        let sign = if hole {
            -m[0].signum()
        } else {
            extents.include(ring.lo);
            extents.include(ring.hi);
            m[0].signum()
        };
        total.push(m.map(|v| sign * v));
    }
    let [area, sy_coord, sz_coord, zz, yy, yz] = total.values();
    if !area.is_finite() || area <= 0. {
        return Err("Площадь должна быть положительной".into());
    }
    let local = [sy_coord / area, sz_coord / area];
    let centroid = add(origin, local);
    let iy = zz - sz_coord * local[1];
    let iz = yy - sy_coord * local[0];
    let iyz = yz - sy_coord * local[1];
    // Не показываем шум округления для осей симметрии.
    let iyz = if iyz.abs() <= 64. * f64::EPSILON * iy.abs().sqrt() * iz.abs().sqrt() {
        0.
    } else {
        iyz
    };
    let mid = (iy + iz) * 0.5;
    let span = ((iy - iz) * 0.5).hypot(iyz);
    // Для вытянутого осевого сечения не вычитать два почти равных числа.
    let principal = if iyz == 0. {
        [iy.max(iz), iy.min(iz)]
    } else {
        [mid + span, mid - span]
    };
    let angle_deg = if span <= mid * 1e-12 {
        None
    } else if iyz == 0. {
        Some(if iy > iz { 0. } else { 90. })
    } else {
        Some(0.5 * (-2. * iyz).atan2(iy - iz).to_degrees())
    };
    let low = sub(local, extents.lo);
    let high = sub(extents.hi, local);
    if !(principal[1] > 0. && principal[0].is_finite())
        || low
            .into_iter()
            .chain(high)
            .any(|v| !v.is_finite() || v <= 0.)
    {
        return Err("Не удалось определить центральные характеристики сечения".into());
    }
    Ok(Properties {
        area,
        centroid,
        statics: [area * centroid[1], area * centroid[0]],
        inertia: [iy, iz, iyz],
        radii: [(iy / area).sqrt(), (iz / area).sqrt()],
        moduli: [[iy / low[1], iy / high[1]], [iz / low[0], iz / high[0]]],
        principal,
        angle_deg,
        bounds: [add(extents.lo, origin), add(extents.hi, origin)],
        regions,
    })
}

fn validate_ring(curves: &[Curve]) -> Result<()> {
    if curves.is_empty()
        || curves
            .iter()
            .flat_map(Curve::controls)
            .flatten()
            .any(|v| !v.is_finite())
    {
        return Err("Пустой контур или некорректные координаты".into());
    }
    if matches!(
        curves,
        [Curve::Circle(_) | Curve::Ellipse(_) | Curve::Spline(_, true)]
    ) {
        return Ok(());
    }
    for (a, b) in curves.iter().zip(curves.iter().cycle().skip(1)) {
        if matches!(
            a,
            Curve::Circle(_) | Curve::Ellipse(_) | Curve::Spline(_, true)
        ) || a.controls().is_empty()
            || a.controls().last() != b.controls().first()
        {
            return Err("Контур не замкнут или имеет разрывы".into());
        }
    }
    Ok(())
}
