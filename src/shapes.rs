//! Геометрические примитивы, профили из сортамента и размеры пользователя.
use crate::{
    add,
    rolled::{Profile, Representation},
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
    /// Additional templates registered in form.json, without a dedicated Rust constructor.
    Defined {
        key: &'static str,
        values: Vec<f64>,
    },
    Parametric(Parametric),
}

impl Shape {
    // Bridge for the typed Rust constructors. See Form::file for the construction drawing.
    pub(crate) fn arguments(&self) -> Result<(&'static str, Vec<f64>)> {
        use Parametric as P;
        use Standard as S;
        Ok(match self {
            Self::Defined { key, values } => (*key, values.clone()),
            Self::Rolled(p) => {
                let spec = p.form()?;
                (
                    spec.id,
                    spec.parameters
                        .iter()
                        .map(|k| p.parameter(k.id))
                        .collect::<Result<_>>()?,
                )
            }
            Self::Standard(s) => match *s {
                S::Circle { d } => ("circle", vec![d]),
                S::Annulus { d, t } => ("annulus", vec![d, t]),
                S::Ellipse { b, h } => ("ellipse", vec![b, h]),
                S::Rectangle { b, h } => ("rectangle", vec![b, h]),
                S::Triangle { b, h } => ("triangle", vec![b, h]),
            },
            Self::Parametric(p) => match *p {
                P::IBeam {
                    b,
                    h,
                    s,
                    t,
                    root,
                    toe,
                    slope,
                } => ("ibeam", vec![b, h, s, t, root, toe, slope]),
                P::Channel {
                    b,
                    h,
                    s,
                    t,
                    root,
                    toe,
                    slope,
                } => ("channel", vec![b, h, s, t, root, toe, slope]),
                P::Angle { b, h, t, root, toe } => ("angle", vec![b, h, t, root, toe]),
                P::Tee {
                    b,
                    h,
                    s,
                    t,
                    root,
                    toe,
                } => ("tee", vec![b, h, s, t, root, toe]),
                P::Box { b, h, t, root } => ("box", vec![b, h, t, root]),
            },
        })
    }
    pub fn form(&self) -> Result<&'static crate::rcs::Form> {
        if let Self::Rolled(p) = self {
            return p.form();
        }
        crate::rcs::Form::find(self.arguments()?.0)
    }
    /// Insertion axes per the RCS centroid directive.
    pub fn drawing(&self, form: Representation) -> Result<crate::rcs::Drawing> {
        self.draw_in(form, true)
    }
    /// Construction axes used by outline(), rectangles() and the mechanics database.
    pub fn source_drawing(&self, form: Representation) -> Result<crate::rcs::Drawing> {
        self.draw_in(form, false)
    }
    pub(crate) fn draw_in(&self, form: Representation, place: bool) -> Result<crate::rcs::Drawing> {
        if let Self::Rolled(p) = self {
            return p.draw_in(form, place);
        }
        let (id, values) = self.arguments()?;
        crate::rcs::Form::find(id)?.draw_in(&values, form, place)
    }
    pub fn outline(&self, center: Point, angle: f64, form: Representation) -> Result<Outline> {
        self.source_drawing(form)?.placed(center, angle)
    }
    pub fn is_open_profile(&self) -> bool {
        self.form().is_ok_and(|f| f.open)
    }
    pub fn rectangles(&self) -> Result<Vec<[Point; 2]>> {
        if !self.form()?.program()?.has_blocks() {
            return Ok(Vec::new());
        }
        Ok(self.source_drawing(Representation::Simplified)?.blocks)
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
