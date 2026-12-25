//! Результаты для локальных осей. Поиск не запускает решатель.
use crate::{
    rolled::{Profile, Representation},
    Point, Shape, TEMPLATES,
};
use serde::Deserialize;
use std::{collections::HashMap, sync::OnceLock};

/// Снимок для однородного сечения при ν = 0. Длины в мм.
/// Порядок компонент пар — y, z. Податливость без множителя 1/G.
#[derive(Clone, Copy, Debug, Deserialize, serde::Serialize)]
pub struct Precomputed {
    /// Свободное кручение, мм⁴.
    pub it: f64,
    /// Только для открытых профилей, мм⁶.
    #[serde(rename = "iw")]
    pub i_omega: Option<f64>,
    #[serde(rename = "k")]
    pub kappa: Point,
    #[serde(rename = "as")]
    pub shear_areas: Point,
    /// Cyy, Czz, Cyz в мм⁻².
    #[serde(rename = "c")]
    pub compliance: [f64; 3],
    /// Центр сдвига от центра габарита, мм.
    #[serde(rename = "sc")]
    pub center: Point,
    #[serde(rename = "n")]
    pub elements: usize,
    /// Аналитический расчёт It.
    #[serde(rename = "analytic")]
    pub analytical_it: bool,
    /// Относительные изменения It, Iω, κy, κz при сгущении сетки, в долях.
    #[serde(rename = "diff")]
    pub changes: [Option<f64>; 4],
}

impl Precomputed {
    pub const NU: f64 = 0.;
    pub const TARGET: usize = 2400;
}

type Key<'a> = (&'a str, &'a str, &'a str, bool);
type Dimensions = [f64; 7];

#[derive(Default)]
struct Index {
    rolled: HashMap<Key<'static>, (Dimensions, Precomputed)>,
    examples: Vec<(Shape, bool, Precomputed)>,
}

#[derive(Deserialize)]
struct Sizes {
    #[serde(alias = "d")]
    h: f64,
    b: Option<f64>,
    s: Option<f64>,
    t: f64,
    #[serde(rename = "R", default)]
    root: f64,
    #[serde(default)]
    r: f64,
    #[serde(default)]
    i_pct: f64,
}

impl Sizes {
    fn dimensions(self) -> Dimensions {
        [
            self.h,
            self.b.unwrap_or(self.h),
            self.s.unwrap_or(self.t),
            self.t,
            self.root,
            self.r,
            self.i_pct,
        ]
    }
}

fn index() -> &'static Index {
    static DATA: OnceLock<Index> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut index = Index::default();
        for line in include_str!("../data/mechanics.jsonl").lines() {
            // The fifth key field is a JSON string containing the nominal dimensions.
            type Record<'a> = (
                (&'a str, &'a str, &'a str, &'a str, String),
                serde_json::Value,
            );
            let ((family, standard, name, form, dims), raw): Record<'_> =
                serde_json::from_str(line).expect("Повреждён снимок характеристик");
            if raw.get("error").is_some() {
                continue;
            }
            let value: Precomputed =
                serde_json::from_value(raw).expect("Некорректная запись характеристик");
            let simple = match form {
                "simple" => true,
                "original" => false,
                _ => panic!("Неизвестная форма сечения"),
            };
            if standard.is_empty() {
                let Some(t) = TEMPLATES
                    .iter()
                    .find(|t| t.source == family && t.label == name)
                else {
                    continue;
                };
                let dims = serde_json::from_str(&dims).expect("Некорректные размеры шаблона");
                if let Ok(shape) = Shape::from_dimensions(t.key, dims) {
                    index.examples.push((shape, simple, value));
                }
            } else {
                let dims: Sizes =
                    serde_json::from_str(&dims).expect("Некорректные размеры проката");
                let key = (family, standard, name, simple);
                assert!(
                    index
                        .rolled
                        .insert(key, (dims.dimensions(), value))
                        .is_none(),
                    "Повтор профиля {name}"
                );
            }
        }
        index
    })
}

impl Profile {
    /// Готовые характеристики только при совпадении серии, ГОСТа, обозначения и размеров.
    pub fn precomputed(&self, form: Representation) -> Option<Precomputed> {
        let key = (
            self.family.label(),
            self.family.standard(),
            self.name.as_str(),
            form == Representation::Simplified,
        );
        let (dims, values) = index().rolled.get(&key)?;
        (*dims
            == [
                self.h, self.b, self.s, self.t, self.root, self.toe, self.slope,
            ])
        .then_some(*values)
    }
}
impl Shape {
    /// Для шаблонов доступны только размеры примеров из просмотрщика.
    pub fn precomputed(&self, form: Representation) -> Option<Precomputed> {
        if let Shape::Rolled(p) = self {
            return p.precomputed(form);
        }
        let simple = form == Representation::Simplified;
        index()
            .examples
            .iter()
            .find(|(shape, s, _)| shape == self && *s == simple)
            .map(|(_, _, v)| *v)
    }
}
