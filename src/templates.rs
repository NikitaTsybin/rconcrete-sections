//! Формы с вводом размеров. Для сортамента см. rolled::Family.
use crate::{rolled::Representation, Parametric, Result, Shape, Standard};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub struct Template {
    pub key: &'static str,
    pub label: &'static str,
    pub source: &'static str,
    pub required: &'static [&'static str],
    /// При отсутствии принимаются равными нулю.
    pub optional: &'static [&'static str],
}

include!(concat!(env!("OUT_DIR"), "/templates.rs"));

impl Shape {
    pub fn from_dimensions(kind: &str, mut dims: BTreeMap<String, f64>) -> Result<Self> {
        let spec = TEMPLATES
            .iter()
            .find(|t| t.key == kind)
            .ok_or_else(|| format!("Неизвестный тип {kind}"))?;
        let mut take = |key: &str| {
            dims.remove(key)
                .or_else(|| spec.optional.contains(&key).then_some(0.))
                .ok_or_else(|| format!("Не задан размер {key}"))
        };
        let shape = match kind {
            "circle" => Shape::Standard(Standard::Circle { d: take("d")? }),
            "annulus" => Shape::Standard(Standard::Annulus {
                d: take("d")?,
                t: take("t")?,
            }),
            "rectangle" => Shape::Standard(Standard::Rectangle {
                b: take("b")?,
                h: take("h")?,
            }),
            "ellipse" => Shape::Standard(Standard::Ellipse {
                b: take("b")?,
                h: take("h")?,
            }),
            "triangle" => Shape::Standard(Standard::Triangle {
                b: take("b")?,
                h: take("h")?,
            }),
            "ibeam" => Shape::Parametric(Parametric::IBeam {
                b: take("b")?,
                h: take("h")?,
                s: take("s")?,
                t: take("t")?,
                root: take("R")?,
                toe: take("r")?,
                slope: take("i_pct")?,
            }),
            "channel" => Shape::Parametric(Parametric::Channel {
                b: take("b")?,
                h: take("h")?,
                s: take("s")?,
                t: take("t")?,
                root: take("R")?,
                toe: take("r")?,
                slope: take("i_pct")?,
            }),
            "tee" => Shape::Parametric(Parametric::Tee {
                b: take("b")?,
                h: take("h")?,
                s: take("s")?,
                t: take("t")?,
                root: take("R")?,
                toe: take("r")?,
            }),
            "angle" => Shape::Parametric(Parametric::Angle {
                b: take("b")?,
                h: take("h")?,
                t: take("t")?,
                root: take("R")?,
                toe: take("r")?,
            }),
            "box" => Shape::Parametric(Parametric::Box {
                b: take("b")?,
                h: take("h")?,
                t: take("t")?,
                root: take("R")?,
            }),
            _ => Shape::Defined {
                key: spec.key,
                values: spec
                    .required
                    .iter()
                    .chain(spec.optional)
                    .map(|name| take(name))
                    .collect::<Result<_>>()?,
            },
        };
        if let Some(key) = dims.keys().next() {
            return Err(format!("Лишний параметр {key}"));
        }
        shape
            .outline([0.; 2], 0., Representation::Original)?
            .properties()?;
        Ok(shape)
    }
}
