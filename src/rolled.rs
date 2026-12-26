//! Номинальные размеры профилей в мм. Координаты отсчитываются от центра габарита.
use crate::sketch::dist;
use crate::{add, mul, sub, Curve, Outline, Point, Result};

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Family {
    Beam,
    Channel,
    Equal,
    Unequal,
    Square,
    Rect,
    Round,
}
use Family::*;

/// Серия сортамента. Код имеет смысл только в пределах семейства.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize)]
pub struct Subclass {
    pub family: Family,
    pub code: &'static str,
    pub label: &'static str,
}

impl Subclass {
    const fn new(family: Family, code: &'static str, label: &'static str) -> Self {
        Self {
            family,
            code,
            label,
        }
    }

    pub fn profiles(self) -> impl Iterator<Item = &'static Profile> {
        self.family
            .profiles()
            .iter()
            .filter(move |p| p.subclass() == Some(self))
    }
}

// ГОСТ 35087-2024, раздел 4 и таблица 1. ГОСТ 8240-97, п. 2.1.
const BEAM_CLASSES: &[Subclass] = &[
    Subclass::new(Beam, "Б", "Нормальные"),
    Subclass::new(Beam, "Ш", "Широкополочные"),
    Subclass::new(Beam, "К", "Колонные"),
    Subclass::new(Beam, "С", "Свайные"),
    Subclass::new(Beam, "ДБ", "Дополнительные балочные"),
    Subclass::new(Beam, "ДК", "Дополнительные колонные"),
    Subclass::new(Beam, "У", "С уклоном граней полок"),
];
const CHANNEL_CLASSES: &[Subclass] = &[
    Subclass::new(Channel, "У", "С уклоном граней полок"),
    Subclass::new(Channel, "П", "С параллельными гранями"),
    Subclass::new(Channel, "Э", "Экономичные"),
    Subclass::new(Channel, "Л", "Лёгкие"),
    Subclass::new(Channel, "С", "Специальные"),
];

mod catalog;
pub use catalog::{Catalog, CATALOGS};

impl Profile {
    pub fn subclass(&self) -> Option<Subclass> {
        if self.family.subclasses().is_empty() {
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
        self.family
            .subclasses()
            .iter()
            .copied()
            .find(|class| class.code == code)
    }
}

impl Family {
    pub const ALL: [Self; 7] = [Beam, Channel, Equal, Unequal, Square, Rect, Round];

    /// Для сортаментов без деления на серии список пуст.
    pub fn subclasses(self) -> &'static [Subclass] {
        match self {
            Beam => BEAM_CLASSES,
            Channel => CHANNEL_CLASSES,
            _ => &[],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Beam => "Двутавр",
            Channel => "Швеллер",
            Equal => "Уголок равнополочный",
            Unequal => "Уголок неравнополочный",
            Square => "Труба квадратная",
            Rect => "Труба прямоугольная",
            Round => "Труба круглая",
        }
    }
    pub fn parse(self, tsv: &str) -> Result<Vec<Profile>> {
        self.primary_catalog().parse(tsv)
    }
    fn parse_catalog(self, tsv: &str, catalog_id: &str) -> Result<Vec<Profile>> {
        let mut lines = tsv.trim_start_matches('\u{feff}').lines();
        let has_series = !self.subclasses().is_empty();
        let header = if has_series {
            "name\th\tb\ts\tt\tR\tr\ti_pct\tseries_id"
        } else {
            "name\th\tb\ts\tt\tR\tr\ti_pct"
        };
        if lines.next() != Some(header) {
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
                if !self.subclasses().iter().any(|c| c.code == code) {
                    return Err(err("Не указан или неизвестен series_id"));
                }
                Some(code.to_owned())
            } else {
                None
            };
            if cells.next().is_some()
                || h <= 0.
                || b <= 0.
                || s <= 0.
                || t <= 0.
                || (matches!(self, Round | Square | Equal) && h != b)
                || (!matches!(self, Beam | Channel) && s != t)
                || (matches!(self, Rect | Square) && (root - t - toe).abs() > 1e-8)
            {
                return Err(err("Проверьте столбцы и габариты"));
            }
            // Для серии У в исходных данных нет единственного номинального уклона.
            if self == Channel && series_id.as_deref() == Some("У") && slope == 0. {
                slope = 8.;
            }
            let profile = Profile {
                family: self,
                catalog_id: Some(catalog_id.to_owned()),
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
}

// Скругление на касательных к двум смежным рёбрам, включая входящие углы.
// Порядок обхода определяет сторону дуги, радиус всегда положителен.
pub(crate) fn rounded(vertices: &[(f64, f64, f64)]) -> Result<Vec<Curve>> {
    let n = vertices.len();
    let at = |i: usize| [vertices[i % n].0, vertices[i % n].1];
    let mut corners = Vec::with_capacity(n);
    let mut cuts = Vec::with_capacity(n);
    for (i, &(_, _, radius)) in vertices.iter().enumerate() {
        let p = at(i);
        if radius == 0. {
            corners.push([p; 3]);
            cuts.push(0.);
            continue;
        }
        let unit = |q| mul(sub(q, p), 1. / dist(q, p));
        let u = unit(at(i + n - 1));
        let v = unit(at(i + 1));
        let dot = u[0] * v[0] + u[1] * v[1];
        let d = radius * ((1. + dot) / (1. - dot)).sqrt();
        let mid = add(
            p,
            mul(add(u, v), d / (1. + dot) - radius / (2. + 2. * dot).sqrt()),
        );
        corners.push([add(p, mul(u, d)), mid, add(p, mul(v, d))]);
        cuts.push(d);
    }
    let mut curves = Vec::with_capacity(2 * n);
    for i in 0..n {
        let j = (i + 1) % n;
        let gap = dist(at(i), at(j)) - cuts[i] - cuts[j];
        if !gap.is_finite() || gap < -1e-8 {
            return Err("Радиус не помещается на грани профиля".into());
        }
        if gap.abs() < 1e-8 {
            let contact = corners[i][2];
            if cuts[j] > 0. {
                corners[j][0] = contact;
            } else {
                corners[i][2] = corners[j][0];
            }
        }
    }
    for i in 0..n {
        let a = corners[i];
        let b = corners[(i + 1) % n][0];
        if cuts[i] > 0. {
            curves.push(Curve::Arc(a));
        }
        if a[2] != b {
            curves.push(Curve::Line([a[2], b]));
        }
    }
    Ok(curves)
}

impl Profile {
    pub fn size(&self) -> Point {
        [
            if matches!(self.family, Round | Square | Equal) {
                self.h
            } else {
                self.b
            },
            self.h,
        ]
    }

    /// Локальные границы прямоугольников упрощённого сечения, сверху вниз.
    /// У круглой трубы такой формы нет, список пуст.
    pub fn rectangles(&self) -> Vec<[Point; 2]> {
        let p = self;
        if self.family == Round {
            return Vec::new();
        }
        let [b, h] = p.size();
        let (x, y, t) = (b / 2., h / 2., p.t);
        let mut blocks = Vec::with_capacity(8);
        let mut band = |bottom: f64, top: f64, xs: &[f64]| {
            for w in xs.windows(2) {
                blocks.push([[w[0], bottom], [w[1], top]]);
            }
        };
        match p.family {
            Beam => {
                let m = p.s / 2.;
                band(y - t, y, &[-x, -m, m, x]);
                band(t - y, y - t, &[-m, m]);
                band(-y, t - y, &[-x, -m, m, x]);
            }
            Channel => {
                let m = p.s - x;
                band(y - t, y, &[-x, m, x]);
                band(t - y, y - t, &[-x, m]);
                band(-y, t - y, &[-x, m, x]);
            }
            Equal | Unequal => {
                band(t - y, y, &[-x, t - x]);
                band(-y, t - y, &[-x, t - x, x]);
            }
            Square | Rect => {
                band(y - t, y, &[-x, t - x, x - t, x]);
                band(t - y, y - t, &[-x, t - x]);
                band(t - y, y - t, &[x - t, x]);
                band(-y, t - y, &[-x, t - x, x - t, x]);
            }
            Round => {}
        }
        blocks
    }
    /// Координаты центра габарита заданы в мм, поворот в градусах от y к z.
    pub fn outline(
        &self,
        center: Point,
        angle: f64,
        representation: Representation,
    ) -> Result<Outline> {
        let simple = representation == Representation::Simplified;
        if simple && self.family == Round {
            return Err("У круглой трубы есть только исходная форма".into());
        }
        if !angle.is_finite()
            || !center.iter().all(|v| v.is_finite())
            || ![self.s, self.root, self.toe]
                .iter()
                .all(|v| v.is_finite() && *v >= 0.)
        {
            return Err("Проверьте координаты и размеры профиля".into());
        }
        let [b, h] = self.size();
        let (s, t) = (self.s, self.t);
        let (r, q, slope) = if simple {
            (0., 0., 0.)
        } else {
            (self.root, self.toe, self.slope)
        };
        let (x, y) = (b / 2., h / 2.);
        let invalid = || "Проверьте размеры и толщины профиля".to_owned();
        if ![b, h, t].iter().all(|v| v.is_finite() && *v > 0.) || r < 0. || q < 0. {
            return Err(invalid());
        }
        if self.slope < 0. || !self.slope.is_finite() {
            return Err("Проверьте уклон полок".into());
        }
        if self.family == Channel
            && self.subclass().is_some_and(|s| s.code == "У")
            && !(4.0..=10.0).contains(&self.slope)
        {
            return Err("Для швеллеров У укажите уклон от 4 до 10 %".into());
        }
        let mut section = Outline {
            outer: Vec::new(),
            holes: Vec::new(),
        };
        let (sin, cos) = angle.to_radians().sin_cos();
        let mut push = |mut path: Vec<Curve>, hole: bool| {
            for c in &mut path {
                c.map(|[u, v]| add(center, [u * cos - v * sin, u * sin + v * cos]));
            }
            if hole {
                section.holes.push(path);
            } else {
                section.outer = path;
            }
        };
        match self.family {
            Round => {
                if t >= y {
                    return Err(invalid());
                }
                for (radius, hole) in [(y, false), (y - t, true)] {
                    push(vec![Curve::Circle([[0., 0.], [radius, 0.]])], hole);
                }
            }
            Rect | Square => {
                if t >= x.min(y) || (!simple && (r < t || r >= x.min(y))) {
                    return Err(invalid());
                }
                for (d, hole) in [(0., false), (t, true)] {
                    let (u, v, a) = (x - d, y - d, if simple { 0. } else { r - d });
                    push(
                        rounded(&[(-u, -v, a), (u, -v, a), (u, v, a), (-u, v, a)])?,
                        hole,
                    );
                }
            }
            Equal | Unequal => {
                if t >= b.min(h) {
                    return Err(invalid());
                }
                push(
                    rounded(&[
                        (-x, -y, 0.),
                        (x, -y, 0.),
                        (x, -y + t, q),
                        (-x + t, -y + t, r),
                        (-x + t, y, q),
                        (-x, y, 0.),
                    ])?,
                    false,
                );
            }
            Beam | Channel => {
                if !(0. < s && s < b && t < y) {
                    return Err(invalid());
                }
                let web = if self.family == Beam { s / 2. } else { s - x };
                // t задана посередине свеса. Полка утолщается в сторону стенки.
                let delta = (x - web) * slope / 200.;
                let (tip, base) = (y - t + delta, y - t - delta);
                if tip >= y || base <= 0. {
                    return Err(invalid());
                }
                let mut pts = vec![
                    (-x, -y, 0.),
                    (x, -y, 0.),
                    (x, -tip, q),
                    (web, -base, r),
                    (web, base, r),
                    (x, tip, q),
                    (x, y, 0.),
                    (-x, y, 0.),
                ];
                if self.family == Beam {
                    pts.extend([
                        (-x, tip, q),
                        (-web, base, r),
                        (-web, -base, r),
                        (-x, -tip, q),
                    ]);
                }
                push(rounded(&pts)?, false);
            }
        }
        Ok(section)
    }
}
