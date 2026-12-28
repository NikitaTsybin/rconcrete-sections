//! Номинальные размеры профилей в мм. Координаты отсчитываются от точки вставки формы (у встроенных профилей — центр габарита).
use crate::{Outline, Point, Result};

struct FamilyInfo {
    label: &'static str,
    python: &'static str,
    extra: &'static [&'static str],
    equal_axes: bool,
    uniform: bool,
    inner_radius: bool,
}
include!(concat!(env!("OUT_DIR"), "/families.rs"));

/// Серия сортамента. Код имеет смысл только в пределах сортамента.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize)]
pub struct Subclass {
    pub family: Family,
    pub catalog_id: &'static str,
    #[serde(skip)]
    pub slope_pct: Option<[f64; 3]>,
    pub code: &'static str,
    pub label: &'static str,
}

impl Subclass {
    pub fn profiles(self) -> impl Iterator<Item = &'static Profile> {
        Catalog::by_id(self.catalog_id)
            .into_iter()
            .flat_map(|c| c.profiles())
            .filter(move |p| p.subclass() == Some(self))
    }
}

mod catalog;
pub use catalog::{Catalog, CATALOGS};

impl Profile {
    pub fn subclass(&self) -> Option<Subclass> {
        let classes = self.catalog()?.subclasses;
        if classes.is_empty() {
            return None;
        }
        let code = match self.series_id.as_deref() {
            Some(code) => code,
            // Старый проект хранит только семейство, полное обозначение и размеры.
            None if self.catalog_id.is_none() && !self.name.is_empty() => {
                self.family.find(&self.name)?.series_id.as_deref()?
            }
            None => return None,
        };
        classes.iter().copied().find(|class| class.code == code)
    }
}

impl Family {
    fn info(self) -> &'static FamilyInfo {
        &INFO[self as usize]
    }
    pub fn extra_keys(self) -> &'static [&'static str] {
        self.info().extra
    }
    pub fn python_key(self) -> &'static str {
        self.info().python
    }
    pub fn label(self) -> &'static str {
        self.info().label
    }
    pub fn subclasses(self) -> &'static [Subclass] {
        self.primary_catalog().subclasses
    }
    pub fn parse(self, tsv: &str) -> Result<Vec<Profile>> {
        self.primary_catalog().parse(tsv)
    }
    fn parse_catalog(self, tsv: &str, catalog: &Catalog) -> Result<Vec<Profile>> {
        let mut lines = tsv.trim_start_matches('\u{feff}').lines();
        let has_series = !catalog.subclasses.is_empty();
        let mut header = if has_series {
            "name\th\tb\ts\tt\tR\tr\ti_pct\tseries_id"
        } else {
            "name\th\tb\ts\tt\tR\tr\ti_pct"
        }
        .to_owned();
        for &key in catalog.extra {
            header.push('\t');
            header.push_str(key);
        }
        if lines.next() != Some(header.as_str()) {
            return Err(format!("{} · неверная шапка TSV", self.label()));
        }
        let mut names = std::collections::HashSet::new();
        let mut profiles = Vec::new();
        for (index, line) in lines.enumerate() {
            let err = |why: &str| format!("{} · строка {} · {why}", self.label(), index + 2);
            let mut cells = line.split('\t');
            let name = cells.next().unwrap_or_default();
            if name.trim().is_empty() || name.trim() != name || !names.insert(normalized(name)) {
                return Err(err(
                    "Пустое или повторное обозначение либо пробелы по краям",
                ));
            }
            let mut dims = [0.0_f64; 7];
            for v in &mut dims {
                *v = cells
                    .next()
                    .and_then(|c| c.parse().ok())
                    .ok_or_else(|| err("Проверьте число и формат размеров"))?;
                if !v.is_finite() || *v < 0. {
                    return Err(err("Недопустимый размер"));
                }
            }
            let [h, b, s, t, root, toe, mut slope] = dims;
            let series_id = if has_series {
                let code = cells.next().unwrap_or_default();
                if !catalog.subclasses.iter().any(|c| c.code == code) {
                    return Err(err("Не указан или неизвестен series_id"));
                }
                Some(code.to_owned())
            } else {
                None
            };
            let mut extra = std::collections::BTreeMap::new();
            for &key in catalog.extra {
                let v = cells
                    .next()
                    .and_then(|c| c.parse::<f64>().ok())
                    .ok_or_else(|| err(&format!("Проверьте размер {key}")))?;
                extra.insert(key.to_string(), v);
            }
            if cells.next().is_some()
                || h <= 0.
                || b <= 0.
                || s <= 0.
                || t <= 0.
                || (self.info().equal_axes && h != b)
                || (self.info().uniform && s != t)
                || (self.info().inner_radius && (root - t - toe).abs() > 1e-8)
            {
                return Err(err("Проверьте столбцы и габариты"));
            }
            if slope == 0. {
                if let Some([_, default, _]) = catalog
                    .subclasses
                    .iter()
                    .find(|s| Some(s.code) == series_id.as_deref())
                    .and_then(|s| s.slope_pct)
                {
                    slope = default;
                }
            }
            let profile = Profile {
                family: self,
                extra,
                catalog_id: Some(catalog.id.to_owned()),
                series_id,
                name: name.to_owned(),
                h,
                b,
                s,
                t,
                root,
                toe,
                slope,
            };
            profile
                .outline([0.; 2], 0., Representation::Original)
                .map_err(|why| err(&why))?;
            profiles.push(profile);
        }
        if profiles.is_empty() {
            return Err("Пустой сортамент".into());
        }
        Ok(profiles)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Representation {
    Original,
    Simplified,
}

pub fn normalized(s: &str) -> String {
    s.to_lowercase()
        .replace(['х', 'x', '*'], "×")
        .replace(' ', "")
        .replace(',', ".")
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Profile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series_id: Option<String>,
    pub family: Family,
    pub name: String,
    pub h: f64,
    pub b: f64,
    pub s: f64,
    pub t: f64,
    pub root: f64,
    pub toe: f64,
    pub slope: f64,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub extra: std::collections::BTreeMap<String, f64>,
}

impl Profile {
    pub fn size(&self) -> Point {
        [
            if self.family.info().equal_axes {
                self.h
            } else {
                self.b
            },
            self.h,
        ]
    }
    pub fn form(&self) -> Result<&'static crate::rcs::Form> {
        crate::rcs::Form::find(self.catalog().ok_or("Неизвестный сортамент")?.form)
    }
    pub fn parameter(&self, key: &str) -> Result<f64> {
        Ok(match key {
            "b" => self.size()[0],
            "h" | "d" => self.h,
            "t" => self.t,
            "s" => self.s,
            "R" => self.root,
            "r" => self.toe,
            "i_pct" => self.slope,
            k => *self
                .extra
                .get(k)
                .ok_or_else(|| format!("Не задан размер {k}"))?,
        })
    }
    // Geometry and stored results must agree on the parameter names and domain.
    pub(crate) fn validate_extra(&self) -> Result<()> {
        let keys = self.catalog().ok_or("Неизвестный сортамент")?.extra;
        if self.extra.len() != keys.len()
            || keys
                .iter()
                .any(|&k| !self.extra.get(k).is_some_and(|x| x.is_finite() && *x > 0.))
        {
            return Err("Проверьте дополнительные размеры профиля".into());
        }
        Ok(())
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
        let spec = self.form()?;
        if form == Representation::Simplified && !spec.program()?.has_blocks() {
            return Err("Для этого профиля есть только исходная форма".into());
        }
        self.validate_extra()?;
        if [self.s, self.root, self.toe, self.slope]
            .iter()
            .any(|v| !v.is_finite() || *v < 0.)
            || (self.family.info().inner_radius
                && form == Representation::Original
                && self.root < self.t)
        {
            return Err("Проверьте размеры и радиусы профиля".into());
        }
        if let Some([min, _, max]) = self.subclass().and_then(|s| s.slope_pct) {
            if !(min..=max).contains(&self.slope) {
                return Err(format!("Для этой серии укажите уклон от {min} до {max} %"));
            }
        }
        let args = spec
            .parameters
            .iter()
            .map(|p| self.parameter(p.id))
            .collect::<Result<Vec<_>>>()?;
        spec.draw_catalog(&args, form, place)
    }
    pub fn rectangles(&self) -> Vec<[Point; 2]> {
        self.source_drawing(Representation::Simplified)
            .map(|d| d.blocks)
            .unwrap_or_default()
    }
    pub fn outline(&self, center: Point, angle: f64, form: Representation) -> Result<Outline> {
        self.source_drawing(form)?.placed(center, angle)
    }
}
