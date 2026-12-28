//! Связь между каталогом и вынесенными из него результатами.
use crate::{
    rolled::{Profile, Representation},
    Shape,
};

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
    // v1 is reusable only for the original document-to-form bindings and
    // the geometry programs verified against the pre-migration snapshot.
    fn checked(mut self, spec: &crate::rcs::Form) -> Self {
        if !spec.legacy
            || (!matches!(self.catalog.as_str(), "standard" | "parametric")
                && !spec.legacy_catalogs.contains(&self.catalog.as_str()))
        {
            self.geometry = format!("rcs-{}-{:016x}-{}", spec.id, spec.signature, self.geometry);
        }
        self
    }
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
        // Preserve the v1 order for valid profiles, but do not let an invalid
        // map with the same sequence of values reuse their cached results.
        self.validate_extra().ok()?;
        let mut dims = vec![
            self.h, self.b, self.s, self.t, self.root, self.toe, self.slope,
        ];
        dims.extend(self.extra.values().copied());
        Some(
            MechanicsKey::new(self.catalog()?.id, &self.name, form, &dims)
                .checked(self.form().ok()?),
        )
    }
}
impl Shape {
    pub fn mechanics_key(&self, form: Representation) -> Option<MechanicsKey> {
        if let Shape::Rolled(p) = self {
            return p.mechanics_key(form);
        }
        let (key, args) = self.arguments().ok()?;
        let source = crate::TEMPLATES.iter().find(|t| t.key == key)?.source;
        Some(MechanicsKey::new(source, key, form, &args).checked(self.form().ok()?))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CacheStatus {
    Current,
    Missing,
    Stale,
}
impl CacheStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Missing => "missing",
            Self::Stale => "stale",
        }
    }
}

/// Папка сортамента или примера шаблона относительно data/.
pub struct Dataset {
    pub id: &'static str,
    pub status: CacheStatus,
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
