//! Результаты для локальных осей. Поиск не запускает решатель.
use crate::{
    rolled::{Profile, Representation},
    MechanicsKey, Point, Shape, CATALOG_NU,
};
use serde::Deserialize;
use std::{collections::HashMap, sync::OnceLock};

/// Снимок для однородного сечения при заданном ν. Длины в мм.
/// Порядок компонент пар — y, z. Податливость без множителя 1/G.
#[derive(Clone, Copy, Debug, Deserialize, serde::Serialize)]
pub struct Precomputed {
    pub nu: f64,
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
    /// Полюс Треффца в той же системе, что и центр сдвига, мм.
    #[serde(rename = "tc")]
    pub trefftz_center: Point,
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
    /// Значение для вызова precomputed без указания ν.
    pub const NU: f64 = 0.;
    pub const AVAILABLE_NU: [f64; 6] = CATALOG_NU;
    pub const TARGET: usize = crate::CATALOG_ELEMENTS;
}

#[derive(Deserialize)]
struct Sample {
    k: Point,
    #[serde(rename = "as")]
    areas: Point,
    c: [f64; 3],
    sc: Point,
    diff: [Option<f64>; 2],
}

#[derive(Deserialize)]
struct Series {
    it: f64,
    iw: Option<f64>,
    tc: Point,
    n: usize,
    analytic: bool,
    diff: [Option<f64>; 2],
    shear: std::collections::BTreeMap<String, Sample>,
}

fn lookup(key: MechanicsKey, nu: f64) -> Option<Precomputed> {
    // Небольшой допуск только на округление при операциях вроде 0.1+0.2.
    let nu = CATALOG_NU
        .into_iter()
        .find(|&v| (v - nu).abs() <= 4. * f64::EPSILON)?;
    // Разбираем только запрошенный сортамент. Кэш независим для каждой редакции.
    type Index = OnceLock<HashMap<MechanicsKey, Series>>;
    static INDICES: OnceLock<HashMap<&'static str, Index>> = OnceLock::new();
    let dataset = key.dataset()?;
    if dataset.status != crate::CacheStatus::Current {
        return None;
    }
    let indices = INDICES.get_or_init(|| {
        crate::DATASETS
            .iter()
            .map(|d| (d.id, Index::new()))
            .collect()
    });
    let data = indices[dataset.id].get_or_init(|| {
        let mut map = HashMap::new();
        for line in dataset.results.lines() {
            let (key, value): (MechanicsKey, Series) =
                serde_json::from_str(line).expect("Повреждён файл характеристик");
            assert_eq!(
                key.dataset().map(|d| d.id),
                Some(dataset.id),
                "Чужой результат в {}",
                dataset.folder
            );
            assert!(map.insert(key, value).is_none(), "Повтор варианта сечения");
        }
        map
    });
    let row = data.get(&key)?;
    let v = row.shear.get(&format!("{nu:.1}"))?;
    Some(Precomputed {
        nu,
        it: row.it,
        i_omega: row.iw,
        kappa: v.k,
        shear_areas: v.areas,
        compliance: v.c,
        center: v.sc,
        trefftz_center: row.tc,
        elements: row.n,
        analytical_it: row.analytic,
        changes: [row.diff[0], row.diff[1], v.diff[0], v.diff[1]],
    })
}

impl Profile {
    pub fn precomputed(&self, form: Representation) -> Option<Precomputed> {
        self.precomputed_at(form, Precomputed::NU)
    }
    /// Готовые характеристики для выбранной формы и ν. Без интерполяции и МКЭ.
    pub fn precomputed_at(&self, form: Representation, nu: f64) -> Option<Precomputed> {
        lookup(self.mechanics_key(form)?, nu)
    }
}

impl Shape {
    pub fn precomputed(&self, form: Representation) -> Option<Precomputed> {
        self.precomputed_at(form, Precomputed::NU)
    }
    /// Для шаблонов доступны только размеры примеров из просмотрщика.
    pub fn precomputed_at(&self, form: Representation, nu: f64) -> Option<Precomputed> {
        lookup(self.mechanics_key(form)?, nu)
    }
}
