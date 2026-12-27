//! Геометрические примитивы, профили из сортамента и размеры пользователя.
use crate::{
    add,
    rolled::{rounded, Family, Profile, Representation},
    sketch, sub, Curve, Outline, Point, Result,
};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Standard {
    Rectangle {
        b: f64,
        h: f64,
    },
    Circle {
        d: f64,
    },
    Annulus {
        d: f64,
        t: f64,
    },
    Ellipse {
        b: f64,
        h: f64,
    },
    /// Равнобедренный треугольник, вершина сверху.
    Triangle {
        b: f64,
        h: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Parametric {
    IBeam {
        b: f64,
        h: f64,
        s: f64,
        t: f64,
        root: f64,
        toe: f64,
        slope: f64,
    },
    Channel {
        b: f64,
        h: f64,
        s: f64,
        t: f64,
        root: f64,
        toe: f64,
        slope: f64,
    },
    Tee {
        b: f64,
        h: f64,
        s: f64,
        t: f64,
        root: f64,
        toe: f64,
    },
    Angle {
        b: f64,
        h: f64,
        t: f64,
        root: f64,
        toe: f64,
    },
    Box {
        b: f64,
        h: f64,
        t: f64,
        root: f64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Standard(Standard),
    Rolled(Profile),
    Parametric(Parametric),
}

fn positive(dims: &[f64]) -> Result<()> {
    if dims.iter().all(|v| v.is_finite() && *v > 0.) {
        Ok(())
    } else {
        Err("Нужны положительные конечные размеры в мм".into())
    }
}

fn plain(outer: Vec<Curve>) -> Outline {
    Outline {
        outer,
        holes: Vec::new(),
    }
}

impl Standard {
    fn local(self) -> Result<Outline> {
        let circle = |r| vec![Curve::Circle([[0.; 2], [r, 0.]])];
        Ok(match self {
            Self::Rectangle { b, h } => {
                positive(&[b, h])?;
                plain(rounded(&[
                    (-b / 2., -h / 2., 0.),
                    (b / 2., -h / 2., 0.),
                    (b / 2., h / 2., 0.),
                    (-b / 2., h / 2., 0.),
                ])?)
            }
            Self::Circle { d } => {
                positive(&[d])?;
                plain(circle(d / 2.))
            }
            Self::Annulus { d, t } => {
                positive(&[d, t, d - 2. * t])?;
                Outline {
                    outer: circle(d / 2.),
                    holes: vec![circle(d / 2. - t)],
                }
            }
            Self::Ellipse { b, h } => {
                positive(&[b, h])?;
                plain(vec![Curve::Ellipse([[0.; 2], [b / 2., 0.], [0., h / 2.]])])
            }
            Self::Triangle { b, h } => {
                positive(&[b, h])?;
                plain(rounded(&[
                    (-b / 2., -h / 2., 0.),
                    (b / 2., -h / 2., 0.),
                    (0., h / 2., 0.),
                ])?)
            }
        })
    }
}

impl Parametric {
    // Используем те же построения, что у сортамента. Для тавра отдельный шаблон.
    fn template(self) -> Option<Profile> {
        let (family, b, h, s, t, root, toe, slope) = match self {
            Self::IBeam {
                b,
                h,
                s,
                t,
                root,
                toe,
                slope,
            } => (Family::Beam, b, h, s, t, root, toe, slope),
            Self::Channel {
                b,
                h,
                s,
                t,
                root,
                toe,
                slope,
            } => (Family::Channel, b, h, s, t, root, toe, slope),
            Self::Angle { b, h, t, root, toe } => (Family::Unequal, b, h, t, t, root, toe, 0.),
            Self::Box { b, h, t, root } => (Family::Rect, b, h, t, t, root, (root - t).max(0.), 0.),
            Self::Tee { .. } => return None,
        };
        Some(Profile {
            catalog_id: None,
            extra: Default::default(),
            series_id: None,
            family,
            name: String::new(),
            b,
            h,
            s,
            t,
            root,
            toe,
            slope,
        })
    }

    fn local(self, form: Representation) -> Result<Outline> {
        if let Some(p) = self.template() {
            if p.family == Family::Rect && p.root == 0. {
                return p.outline([0.; 2], 0., Representation::Simplified);
            }
            return p.outline([0.; 2], 0., form);
        }
        let Self::Tee {
            b,
            h,
            s,
            t,
            root,
            toe,
        } = self
        else {
            unreachable!()
        };
        positive(&[b, h, s, t, b - s, h - t])?;
        if ![root, toe].iter().all(|r| r.is_finite() && *r >= 0.) {
            return Err("Проверьте радиусы тавра".into());
        }
        let (r, q) = if form == Representation::Original {
            (root, toe)
        } else {
            (0., 0.)
        };
        let (x, z, m) = (b / 2., h / 2., s / 2.);
        Ok(plain(rounded(&[
            (-m, -z, 0.),
            (m, -z, 0.),
            (m, z - t, r),
            (x, z - t, q),
            (x, z, 0.),
            (-x, z, 0.),
            (-x, z - t, q),
            (-m, z - t, r),
        ])?))
    }
}

impl Shape {
    pub fn outline(&self, center: Point, angle: f64, form: Representation) -> Result<Outline> {
        if !angle.is_finite() || !center.iter().all(|x| x.is_finite()) {
            return Err("Проверьте положение сечения".into());
        }
        let mut shape = match self {
            Self::Rolled(p) => return p.outline(center, angle, form),
            Self::Standard(s) => s.local()?,
            Self::Parametric(p) => p.local(form)?,
        };
        let (sin, cos) = angle.to_radians().sin_cos();
        for edge in shape
            .outer
            .iter_mut()
            .chain(shape.holes.iter_mut().flatten())
        {
            edge.map(|[y, z]| add(center, [y * cos - z * sin, y * sin + z * cos]));
        }
        Ok(shape)
    }

    pub fn is_open_profile(&self) -> bool {
        match self {
            Self::Standard(_) => false,
            Self::Rolled(p) => !matches!(p.family, Family::Square | Family::Rect | Family::Round),
            Self::Parametric(p) => !matches!(p, Parametric::Box { .. }),
        }
    }

    pub fn rectangles(&self) -> Result<Vec<[Point; 2]>> {
        let form = Representation::Simplified;
        match self {
            Self::Standard(Standard::Rectangle { b, h }) => {
                positive(&[*b, *h])?;
                Ok(vec![[[-b / 2., -h / 2.], [b / 2., h / 2.]]])
            }
            Self::Standard(_) => Ok(Vec::new()),
            Self::Rolled(p) if matches!(p.family, Family::Round | Family::SheetPile) => {
                Ok(Vec::new())
            }
            Self::Rolled(p) => {
                p.outline([0.; 2], 0., form)?;
                Ok(p.rectangles())
            }
            Self::Parametric(p) => {
                p.local(form)?;
                if let Some(template) = p.template() {
                    return Ok(template.rectangles());
                }
                let Parametric::Tee { b, h, s, t, .. } = *p else {
                    unreachable!()
                };
                let (x, z, m) = (b / 2., h / 2., s / 2.);
                Ok(vec![
                    [[-x, z - t], [-m, z]],
                    [[-m, z - t], [m, z]],
                    [[m, z - t], [x, z]],
                    [[-m, -z], [m, z - t]],
                ])
            }
        }
    }
}

impl Outline {
    /// Замкнутые ломаные для обмена и триангуляции. Первый контур внешний.
    pub fn rings(&self, angle_step: f64) -> Result<Vec<Vec<Point>>> {
        if !angle_step.is_finite() || !(0.01..=90.).contains(&angle_step) {
            return Err("Шаг дуг должен быть от 0,01 до 90 градусов".into());
        }
        let step = angle_step.to_radians();
        std::iter::once(&self.outer)
            .chain(&self.holes)
            .map(|edges| {
                let mut out = Vec::new();
                for curve in edges {
                    match *curve {
                        Curve::Line([a, _]) => out.push(a),
                        Curve::Arc([a, b, c]) => {
                            let arc = sketch::arc_geometry(a, b, c)?;
                            let n = (arc.sweep.abs() / step).ceil().max(1.) as usize;
                            out.push(a);
                            for j in 1..n {
                                out.push(arc.point(arc.start + arc.sweep * j as f64 / n as f64));
                            }
                        }
                        Curve::Circle([o, p]) | Curve::Ellipse([o, p, _]) => {
                            let u = sub(p, o);
                            let v = if let Curve::Ellipse([_, _, q]) = curve {
                                sub(*q, o)
                            } else {
                                [-u[1], u[0]]
                            };
                            let n = ((TAU / step).ceil() as usize).next_multiple_of(4);
                            for j in 0..n {
                                let (s, c) = (TAU * j as f64 / n as f64).sin_cos();
                                out.push(add(o, [c * u[0] + s * v[0], c * u[1] + s * v[1]]));
                            }
                        }
                        Curve::Spline(_, closed) => {
                            let pts = curve.sample()?;
                            out.extend_from_slice(&pts[..pts.len() - usize::from(!closed)]);
                        }
                    }
                }
                let start = *out.first().ok_or("Пустой контур")?;
                out.push(start);
                Ok(out)
            })
            .collect()
    }
}
