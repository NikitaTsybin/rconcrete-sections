//! RConcrete Sections geometry language. Parse once, evaluate at arbitrary sizes.
mod expr;
mod parse;
mod rounding;
mod topology;
use crate::{add, rolled::Representation, sub, Curve, Outline, Point, Result};
use parse::{Command, Section};
use rounding::rounded;
use std::sync::OnceLock;

#[derive(Debug)]
pub struct Program {
    parameters: Vec<String>,
    code: Vec<(usize, Command, Vec<expr::Expr>)>,
    blocks: bool,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Dimension {
    pub side: String,
    pub label: String,
    pub a: Point,
    pub b: Point,
    pub value: f64,
}

#[derive(Clone)]
pub struct Drawing {
    /// Local insertion point in the original construction coordinates (mm).
    pub source_origin: Point,
    pub outline: Outline,
    pub blocks: Vec<[Point; 2]>,
    pub dimensions: Vec<Dimension>,
}
#[derive(Clone, Copy)]
struct Transform {
    origin: Point,
    u: Point,
    v: Point,
}
impl Transform {
    const ID: Self = Self {
        origin: [0.; 2],
        u: [1., 0.],
        v: [0., 1.],
    };
    fn apply(self, y: f64, z: f64) -> Point {
        [
            self.origin[0] + y * self.u[0] + z * self.v[0],
            self.origin[1] + y * self.u[1] + z * self.v[1],
        ]
    }
    fn rotate(&mut self, deg: f64) {
        let (s, c) = deg.to_radians().sin_cos();
        for p in [&mut self.u, &mut self.v] {
            let [y, z] = *p;
            *p = [c * y - s * z, s * y + c * z];
        }
    }
}

#[derive(Default)]
struct Path {
    vertices: Vec<(f64, f64, f64)>,
    curves: Vec<Curve>,
    sealed: bool,
}
impl Path {
    fn ready(&self) -> Result<()> {
        if self.sealed || !self.vertices.is_empty() || !self.curves.is_empty() {
            return Err("Путь уже задан".into());
        }
        Ok(())
    }
    fn point(&mut self, p: Point, r: f64, start: bool) -> Result<()> {
        if start {
            self.ready()?
        }
        if r < 0. || self.sealed || (!start && self.vertices.is_empty()) {
            return Err("Неверная вершина или радиус".into());
        }
        if !self.curves.is_empty() {
            if r != 0. {
                return Err("Скругление вместе с явной дугой".into());
            }
            self.curves.push(Curve::Line([self.last(), p]));
        }
        self.vertices.push((p[0], p[1], r));
        Ok(())
    }
    fn last(&self) -> Point {
        let &(y, z, _) = self.vertices.last().unwrap();
        [y, z]
    }
    fn arc(&mut self, mid: Point, end: Point) -> Result<()> {
        if self.vertices.is_empty() || self.sealed || self.vertices.iter().any(|v| v.2 != 0.) {
            return Err("Для arc нужен открытый путь без fillet".into());
        }
        if self.curves.is_empty() {
            for p in self.vertices.windows(2) {
                self.curves
                    .push(Curve::Line([[p[0].0, p[0].1], [p[1].0, p[1].1]]))
            }
        }
        let a = self.last();
        crate::sketch::arc_geometry(a, mid, end)?;
        self.curves.push(Curve::Arc([a, mid, end]));
        self.vertices.push((end[0], end[1], 0.));
        Ok(())
    }
    fn close(&mut self) -> Result<()> {
        if self.sealed || self.vertices.is_empty() {
            return Err("Путь не начат или закрыт".into());
        }
        if self.curves.is_empty() {
            if self.vertices.len() < 3 {
                return Err("Мало вершин".into());
            }
            self.curves = rounded(&self.vertices)?;
        } else {
            let (y, z, _) = self.vertices[0];
            if self.last() != [y, z] {
                self.curves.push(Curve::Line([self.last(), [y, z]]))
            }
        }
        self.sealed = true;
        Ok(())
    }
}
impl Program {
    pub fn parameters(&self) -> &[String] {
        &self.parameters
    }
    pub fn has_blocks(&self) -> bool {
        self.blocks
    }

    pub fn has_centroid(&self) -> bool {
        self.code
            .iter()
            .any(|(_, op, _)| matches!(op, Command::Centroid))
    }

    /// Retain the construction axes, including for dimensions and blocks.
    pub fn evaluate_source(&self, args: &[f64], form: Representation) -> Result<Drawing> {
        self.evaluate_in(args, form, false, true)
    }

    /// The insertion point is the declared centroid, defaulting to (0,0).
    pub fn evaluate(&self, args: &[f64], form: Representation) -> Result<Drawing> {
        self.evaluate_in(args, form, true, true)
    }

    fn evaluate_in(
        &self,
        args: &[f64],
        form: Representation,
        place: bool,
        validate: bool,
    ) -> Result<Drawing> {
        if self.parameters.len() != args.len() || args.iter().any(|v| !v.is_finite()) {
            return Err("Проверьте число и значения параметров".into());
        }
        let mut centroid = None;
        let mut drawing = Drawing {
            source_origin: [0.; 2],
            outline: Outline {
                outer: vec![],
                holes: vec![],
            },
            blocks: vec![],
            dimensions: vec![],
        };
        let mut vars = vec![(form == Representation::Simplified) as u8 as f64];
        vars.extend_from_slice(args);
        let mut tr = Transform::ID;
        let mut stack = vec![];
        let mut path = Path::default();
        let mut blocks = false;
        for (line, op, exprs) in &self.code {
            let mut step = || -> Result<()> {
                use Command::*;
                let mut v = [0.; 5];
                for (value, expr) in v.iter_mut().zip(exprs) {
                    *value = expr.eval(&vars)?;
                }
                let [a, b, c, d, r] = v;
                let p = tr.apply(a, b);
                let q = tr.apply(c, d);
                match op {
                    Bind => vars.extend_from_slice(&v[..exprs.len()]),
                    // Coordinates refer to the construction frame, independent of scopes.
                    // Defer until every hole, dimension and rectangular part is available.
                    Centroid => centroid = Some((*line, (!exprs.is_empty()).then_some([a, b]))),
                    Require(msg) => {
                        if a == 0. {
                            return Err(msg.clone());
                        }
                    }
                    Begin(kind) => match kind {
                        Section::Scope => stack.push(tr),
                        Section::Simple => blocks = true,
                        Section::Outline | Section::Hole => path = Path::default(),
                        _ => {}
                    },
                    End(kind) => match kind {
                        Section::Scope => tr = stack.pop().ok_or("Лишний конец области")?,
                        Section::Simple => blocks = false,
                        Section::Outline | Section::Hole => {
                            if !path.sealed || path.curves.is_empty() {
                                return Err("Контур пуст или не замкнут".into());
                            }
                            let curves = std::mem::take(&mut path.curves);
                            if *kind == Section::Outline {
                                drawing.outline.outer = curves
                            } else {
                                drawing.outline.holes.push(curves)
                            }
                        }
                        _ => {}
                    },
                    Move | Line => path.point(p, c, matches!(op, Move))?,
                    Arc => path.arc(p, q)?,
                    Close => path.close()?,
                    Circle | Ellipse => {
                        path.ready()?;
                        if c <= 0. || matches!(op, Ellipse) && d <= 0. {
                            return Err("Проверьте полуоси".into());
                        }
                        let rim = tr.apply(a + c, b);
                        path.curves.push(if matches!(op, Circle) {
                            Curve::Circle([p, rim])
                        } else {
                            Curve::Ellipse([p, rim, tr.apply(a, b + d)])
                        });
                        path.sealed = true;
                    }
                    Rectangle => {
                        if c <= a || d <= b || r < 0. {
                            return Err("Проверьте границы прямоугольника".into());
                        }
                        if blocks {
                            if r != 0. || tr.u[0].abs().min(tr.u[1].abs()) > 1e-12 {
                                return Err("Блок должен быть прямоугольником вдоль осей".into());
                            }
                            drawing.blocks.push([
                                [p[0].min(q[0]), p[1].min(q[1])],
                                [p[0].max(q[0]), p[1].max(q[1])],
                            ]);
                        } else {
                            path.ready()?;
                            path.curves = rounded(
                                &[p, tr.apply(c, b), q, tr.apply(a, d)].map(|[y, z]| (y, z, r)),
                            )?;
                            path.sealed = true;
                        }
                    }
                    Translate => tr.origin = p,
                    Mirror(y) => {
                        if *y {
                            tr.u[1] *= -1.;
                            tr.v[1] *= -1.
                        } else {
                            tr.u[0] *= -1.;
                            tr.v[0] *= -1.
                        }
                    }
                    Rotate => tr.rotate(a),
                    Dimension(side, label) => drawing.dimensions.push(crate::rcs::Dimension {
                        side: side.clone(),
                        label: label.clone(),
                        a: p,
                        b: q,
                        value: if matches!(side.as_str(), "above" | "below") {
                            (p[0] - q[0]).abs()
                        } else {
                            (p[1] - q[1]).abs()
                        },
                    }),
                    Radius(label) => {
                        if a > 0. && form == Representation::Original {
                            let at = tr.apply(b, c);
                            drawing.dimensions.push(crate::rcs::Dimension {
                                side: "radius".into(),
                                label: label.clone(),
                                a: at,
                                b: at,
                                value: a,
                            });
                        }
                    }
                }
                Ok(())
            };
            step().map_err(|why| format!("Строка {line} · {why}"))?;
        }
        if drawing
            .outline
            .outer
            .iter()
            .chain(drawing.outline.holes.iter().flatten())
            .flat_map(Curve::controls)
            .flatten()
            .any(|x| !x.is_finite())
        {
            return Err("Переполнение координат".into());
        }
        if self.blocks && drawing.blocks.is_empty() {
            return Err("Не заданы блоки упрощённого сечения".into());
        }
        if validate {
            drawing.validate_topology(form == Representation::Simplified)?;
        }
        if let Some((line, expected)) = centroid {
            let error = |why: String| format!("Строка {line} · {why}");
            if place {
                drawing.recenter(expected).map_err(error)?;
            } else if expected.is_some() {
                // Check an explicit formula even when retaining the source axes.
                drawing.clone().recenter(expected).map_err(error)?;
            }
        }
        Ok(drawing)
    }
}
impl Drawing {
    /// Shift contours, dimensions and block corners together. Preserve dimension lengths.
    fn subtract_origin(&mut self, delta: Point) {
        for edge in self
            .outline
            .outer
            .iter_mut()
            .chain(self.outline.holes.iter_mut().flatten())
        {
            edge.map(|v| sub(v, delta));
        }
        for p in self.blocks.iter_mut().flatten() {
            *p = sub(*p, delta);
        }
        for d in &mut self.dimensions {
            d.a = sub(d.a, delta);
            d.b = sub(d.b, delta);
        }
        self.source_origin = add(self.source_origin, delta);
    }

    fn recenter(&mut self, expected: Option<Point>) -> Result<()> {
        // Remove a possibly large common offset first. Subtracting the absolute
        // centroid directly could discard its fractional part at large coordinates.
        let reference = *self
            .outline
            .outer
            .first()
            .and_then(|edge| edge.controls().first())
            .ok_or("Нет внешнего контура")?;
        self.subtract_origin(reference);
        let props = self.outline.properties()?;
        let center = add(self.source_origin, props.centroid);
        if !center.iter().all(|v| v.is_finite()) {
            return Err("Переполнение координат центра тяжести".into());
        }
        if let Some(given) = expected {
            let [lo, hi] = props.bounds;
            let span = (hi[0] - lo[0]).max(hi[1] - lo[1]);
            for i in 0..2 {
                let tolerance = 1e-9 * span + 8. * f64::EPSILON * center[i].abs();
                if (center[i] - given[i]).abs() > tolerance {
                    return Err(format!("Заданный центр тяжести ({}, {}) не совпадает с вычисленным по контуру ({}, {}) мм",given[0],given[1],center[0],center[1]));
                }
            }
        }
        self.subtract_origin(props.centroid);
        Ok(())
    }

    /// Use the geometric centroid as the insertion point, including for built-in forms.
    /// The original coordinates of this point are available in source_origin.
    pub fn centered_on_centroid(mut self) -> Result<Self> {
        self.recenter(None)?;
        Ok(self)
    }

    pub fn placed(mut self, center: Point, angle: f64) -> Result<Outline> {
        if !angle.is_finite() || center.iter().any(|x| !x.is_finite()) {
            return Err("Проверьте положение сечения".into());
        }
        let (s, c) = angle.to_radians().sin_cos();
        for edge in self
            .outline
            .outer
            .iter_mut()
            .chain(self.outline.holes.iter_mut().flatten())
        {
            edge.map(|[y, z]| add(center, [y * c - z * s, y * s + z * c]));
            if edge.controls().iter().flatten().any(|v| !v.is_finite()) {
                return Err("Переполнение координат".into());
            }
        }
        Ok(self.outline)
    }
}
pub struct Form {
    pub file: &'static str,
    pub id: &'static str,
    pub label: &'static str,
    pub open: bool,
    pub centered: [bool; 2],
    pub parameters: &'static [Parameter],
    pub source: &'static str,
    pub note: &'static str,
    pub signature: u64,
    pub(crate) legacy: bool,
    pub(crate) legacy_catalogs: &'static [&'static str],
    compiled: OnceLock<Result<Program>>,
}
pub struct Parameter {
    pub id: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
}
include!(concat!(env!("OUT_DIR"), "/forms.rs"));
impl Form {
    pub fn find(id: &str) -> Result<&'static Self> {
        FORMS
            .iter()
            .find(|f| f.id == id)
            .ok_or_else(|| format!("Неизвестная форма {id}"))
    }
    pub fn program(&self) -> Result<&Program> {
        self.compiled
            .get_or_init(|| {
                let program =
                    Program::parse(self.source).map_err(|e| format!("{} · {e}", self.id))?;
                if !program
                    .parameters
                    .iter()
                    .map(String::as_str)
                    .eq(self.parameters.iter().map(|p| p.id))
                {
                    return Err(format!("{} · параметры не совпадают с паспортом", self.id));
                }
                Ok(program)
            })
            .as_ref()
            .map_err(Clone::clone)
    }
    pub fn draw(&self, args: &[f64], form: Representation) -> Result<Drawing> {
        self.draw_in(args, form, true)
    }
    // Trusted embedded catalogues are validated in full by the catalogue tests.
    pub(crate) fn draw_catalog(
        &self,
        args: &[f64],
        form: Representation,
        place: bool,
    ) -> Result<Drawing> {
        self.program()?
            .evaluate_in(args, form, place, false)
            .map_err(|e| format!("{} · {e}", self.id))
    }
    pub(crate) fn draw_in(
        &self,
        args: &[f64],
        form: Representation,
        place: bool,
    ) -> Result<Drawing> {
        self.program()?
            .evaluate_in(args, form, place, true)
            .map_err(|e| format!("{} · {e}", self.id))
    }
}
