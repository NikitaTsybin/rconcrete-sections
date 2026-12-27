//! Связь между каталогом и вынесенными из него результатами.
use crate::{
    rolled::{Profile, Representation},
    Parametric, Shape, Standard,
};

/// Ориентир числа треугольников мелкой сетки для расчёта каталога.
pub const CATALOG_ELEMENTS: usize = 5000;

pub const CATALOG_NU: [f64; 6] = [0., 0.1, 0.2, 0.3, 0.4, 0.5];

#[derive(
    Clone, Debug, Eq, PartialEq, Hash, Ord, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub struct MechanicsKey {
    pub catalog: String,
    pub profile: String,
    pub form: String,
    pub geometry: String,
}

impl MechanicsKey {
    fn new(catalog: &str, profile: &str, form: Representation, dims: &[f64]) -> Self {
        // Контроль изменений размеров (FNV-1a). Единицы мм, уклон в процентах.
        let mut h = 0xcbf29ce484222325u64;
        for v in dims {
            for b in v.to_le_bytes() {
                h = (h ^ b as u64).wrapping_mul(0x100000001b3);
            }
        }
        Self {
            catalog: catalog.into(),
            profile: profile.into(),
            form: if form == Representation::Original {
                "original"
            } else {
                "simple"
            }
            .into(),
            geometry: format!("v1-{h:016x}"),
        }
    }
}

impl Profile {
    pub fn mechanics_key(&self, form: Representation) -> Option<MechanicsKey> {
        let mut dims = vec![
            self.h, self.b, self.s, self.t, self.root, self.toe, self.slope,
        ];
        dims.extend(self.extra.values().copied());
        Some(MechanicsKey::new(
            self.catalog()?.id,
            &self.name,
            form,
            &dims,
        ))
    }
}

impl Shape {
    pub fn mechanics_key(&self, form: Representation) -> Option<MechanicsKey> {
        let basic = |key, values: &[f64]| MechanicsKey::new("standard", key, form, values);
        let param = |key, values: &[f64]| MechanicsKey::new("parametric", key, form, values);
        Some(match self {
            Shape::Rolled(p) => return p.mechanics_key(form),
            Shape::Standard(x) => match *x {
                Standard::Rectangle { b, h } => basic("rectangle", &[b, h]),
                Standard::Ellipse { b, h } => basic("ellipse", &[b, h]),
                Standard::Triangle { b, h } => basic("triangle", &[b, h]),
                Standard::Circle { d } => basic("circle", &[d]),
                Standard::Annulus { d, t } => basic("annulus", &[d, t]),
            },
            Shape::Parametric(x) => match *x {
                Parametric::IBeam {
                    b,
                    h,
                    s,
                    t,
                    root,
                    toe,
                    slope,
                } => param("ibeam", &[b, h, s, t, root, toe, slope]),
                Parametric::Channel {
                    b,
                    h,
                    s,
                    t,
                    root,
                    toe,
                    slope,
                } => param("channel", &[b, h, s, t, root, toe, slope]),
                Parametric::Tee {
                    b,
                    h,
                    s,
                    t,
                    root,
                    toe,
                } => param("tee", &[b, h, s, t, root, toe]),
                Parametric::Angle { b, h, t, root, toe } => param("angle", &[b, h, t, root, toe]),
                Parametric::Box { b, h, t, root } => param("box", &[b, h, t, root]),
            },
        })
    }
}

/// Папка сортамента или примера шаблона относительно data/.
pub struct Dataset {
    pub id: &'static str,
    pub folder: &'static str,
    #[cfg(feature = "precomputed")]
    pub(crate) results: &'static str,
}
include!(concat!(env!("OUT_DIR"), "/datasets.rs"));

impl MechanicsKey {
    pub fn dataset(&self) -> Option<&'static Dataset> {
        let template = matches!(self.catalog.as_str(), "standard" | "parametric");
        DATASETS.iter().find(|d| {
            if template {
                d.id.split_once('/') == Some((&self.catalog[..], &self.profile[..]))
            } else {
                d.id == self.catalog
            }
        })
    }
}
