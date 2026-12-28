//! RConcrete Sections. Координаты [y,z] в мм, положительный поворот от y к z.
#[cfg(feature = "precomputed")]
mod precomputed;
#[cfg(feature = "precomputed")]
pub use precomputed::Precomputed;
mod mechanics_key;
pub mod recipe;
pub use mechanics_key::{CacheStatus, Dataset, MechanicsKey, DATASETS};
pub use recipe::{CalculationRecipe, CATALOG_ELEMENTS, CATALOG_NU};
mod properties;
pub mod rcs;
pub mod rolled;
mod shapes;
mod templates;
pub use shapes::{Parametric, Shape, Standard};
pub use templates::{Template, TEMPLATES};
pub mod sketch;
#[cfg(feature = "torsion")]
pub mod torsion;
pub use properties::{properties, Properties};
pub type Point = [f64; 2];
pub type Result<T> = std::result::Result<T, String>;
pub fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}
pub fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
pub fn mul(a: Point, s: f64) -> Point {
    [a[0] * s, a[1] * s]
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Curve {
    Line([Point; 2]),
    Arc([Point; 3]),
    Spline(Vec<Point>, bool),
    Ellipse([Point; 3]),
    Circle([Point; 2]),
}

impl Curve {
    pub fn controls(&self) -> &[Point] {
        match self {
            Self::Arc(p) | Self::Ellipse(p) => p,
            Self::Line(p) | Self::Circle(p) => p,
            Self::Spline(p, _) => p,
        }
    }
    pub fn map(&mut self, mut f: impl FnMut(Point) -> Point) {
        let pts: &mut [Point] = match self {
            Self::Arc(p) | Self::Ellipse(p) => p,
            Self::Line(p) | Self::Circle(p) => p,
            Self::Spline(p, _) => p,
        };
        for p in pts {
            *p = f(*p);
        }
    }
    pub fn sample(&self) -> Result<Vec<Point>> {
        match self {
            Self::Line([a, b]) => Ok(vec![*a, *b]),
            Self::Arc([a, b, c]) => sketch::arc(*a, *b, *c),
            Self::Spline(points, closed) => sketch::spline(points, *closed),
            Self::Ellipse([c, a, b]) => sketch::ellipse(*c, *a, *b),
            Self::Circle([c, a]) => {
                let [x, y] = sub(*a, *c);
                sketch::ellipse(*c, *a, add(*c, [-y, x]))
            }
        }
    }
}

/// Плоская область без связи с ID, материалами или расчётными элементами.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub outer: Vec<Curve>,
    pub holes: Vec<Vec<Curve>>,
}
impl Outline {
    pub fn properties(&self) -> Result<Properties> {
        properties(
            std::iter::once((self.outer.as_slice(), false))
                .chain(self.holes.iter().map(|ring| (ring.as_slice(), true))),
        )
    }
}
