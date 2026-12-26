//! Регистрация сортаментов. Новый стандарт с известной формой требует одной записи и TSV.
use super::{normalized, Family, Profile, Result};
use std::sync::OnceLock;
use Family::*;

pub struct Catalog {
    pub id: &'static str,
    pub family: Family,
    pub standard: &'static str,
    pub file: &'static str,
    tsv: &'static str,
    primary: bool,
    rows: &'static OnceLock<Vec<Profile>>,
}

macro_rules! catalog {
    ($id:literal, $family:ident, $standard:literal, $file:literal, $primary:literal) => {
        Catalog {
            id: $id,
            family: $family,
            standard: $standard,
            file: $file,
            tsv: include_str!(concat!("../../data/", $file)),
            primary: $primary,
            rows: {
                static CACHE: OnceLock<Vec<Profile>> = OnceLock::new();
                &CACHE
            },
        }
    };
}

// Последний флаг закрепляет прежнее значение Family::find и чтение старых проектов.
pub static CATALOGS: &[Catalog] = &[
    catalog!(
        "gost-35087-2024-beam",
        Beam,
        "ГОСТ 35087-2024",
        "ibeam.tsv",
        true
    ),
    catalog!(
        "gost-8240-97-channel",
        Channel,
        "ГОСТ 8240-97",
        "channel.tsv",
        true
    ),
    catalog!(
        "gost-8509-93-equal",
        Equal,
        "ГОСТ 8509-93",
        "angle.tsv",
        true
    ),
    catalog!(
        "gost-8510-86-unequal",
        Unequal,
        "ГОСТ 8510-86",
        "angle_u.tsv",
        true
    ),
    catalog!(
        "gost-30245-2003-square",
        Square,
        "ГОСТ 30245-2003",
        "square.tsv",
        true
    ),
    catalog!(
        "gost-30245-2003-rect",
        Rect,
        "ГОСТ 30245-2003",
        "box.tsv",
        true
    ),
    catalog!(
        "gost-10704-91-3-round",
        Round,
        "ГОСТ 10704-91 · изм. 3",
        "round.tsv",
        true
    ),
];

impl Catalog {
    pub fn by_id(id: &str) -> Option<&'static Self> {
        CATALOGS.iter().find(|c| c.id == id)
    }
    pub fn parse(&self, data: &str) -> Result<Vec<Profile>> {
        self.family.parse_catalog(data, self.id)
    }
    pub fn profiles(&self) -> &[Profile] {
        self.rows.get_or_init(|| {
            self.parse(self.tsv)
                .expect("Повреждён встроенный сортамент")
        })
    }
    pub fn find(&self, name: &str) -> Option<&Profile> {
        let key = normalized(name);
        self.profiles().iter().find(|p| normalized(&p.name) == key)
    }
}

impl Family {
    pub fn catalogs(self) -> impl Iterator<Item = &'static Catalog> {
        CATALOGS.iter().filter(move |c| c.family == self)
    }
    pub fn primary_catalog(self) -> &'static Catalog {
        self.catalogs()
            .find(|c| c.primary)
            .expect("Не задан основной сортамент")
    }
    pub fn standard(self) -> &'static str {
        self.primary_catalog().standard
    }
    pub fn tsv(self) -> &'static str {
        self.primary_catalog().tsv
    }
    pub fn profiles(self) -> &'static [Profile] {
        self.primary_catalog().profiles()
    }
    pub fn find(self, name: &str) -> Option<&'static Profile> {
        self.primary_catalog().find(name)
    }
}

impl Profile {
    pub fn catalog(&self) -> Option<&'static Catalog> {
        match self.catalog_id.as_deref() {
            Some(id) => Catalog::by_id(id).filter(|c| c.family == self.family),
            None => Some(self.family.primary_catalog()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_is_unambiguous() {
        for f in Family::ALL {
            assert_eq!(f.catalogs().filter(|c| c.primary).count(), 1);
        }
        for c in CATALOGS {
            assert_eq!(CATALOGS.iter().filter(|v| v.id == c.id).count(), 1);
            assert_eq!(
                c.family
                    .catalogs()
                    .filter(|v| v.standard == c.standard)
                    .count(),
                1
            );
            for p in c.profiles() {
                assert_eq!(p.catalog().unwrap().id, c.id);
            }
        }
    }
    #[test]
    fn series_is_data() {
        let header = Channel.tsv().lines().next().unwrap();
        let data = format!("{header}\nX42\t50\t32\t4.4\t7\t6\t2.5\t0\tУ");
        let p = Channel.parse(&data).unwrap().remove(0);
        assert_eq!(p.slope, 8.);
        assert_eq!(p.subclass().unwrap().code, "У");
        assert!(Channel.parse(&data.replace('У', "???")).is_err());
    }
}
