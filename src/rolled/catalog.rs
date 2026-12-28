//! Реестр из data/rolled/<тип>/<норматив>/catalog.json.
use super::{normalized, Family, Profile, Result, Subclass};
use std::sync::OnceLock;
use Family::*;

pub struct Catalog {
    pub id: &'static str,
    pub family: Family,
    pub extra: &'static [&'static str],
    pub form: &'static str,
    pub standard_id: &'static str,
    pub standard: &'static str,
    pub title: &'static str,
    pub revision: Option<u32>,
    pub table: &'static str,
    pub source: &'static str,
    pub source_table: &'static str,
    pub file: &'static str,
    pub subclasses: &'static [Subclass],
    tsv: &'static str,
    pub primary: bool,
    rows: &'static OnceLock<Vec<Profile>>,
}

macro_rules! catalog {
    ($id:literal,$family:ident,$form:literal,$extra:expr,$sid:literal,$standard:literal,$title:literal,$revision:expr,$table:literal,$source:literal,$ref:literal,$file:literal,$primary:literal,$series:expr) => {
        Catalog {
            id: $id,
            family: $family,
            form: $form,
            extra: $extra,
            standard_id: $sid,
            standard: $standard,
            title: $title,
            revision: $revision,
            table: $table,
            source: $source,
            source_table: $ref,
            file: $file,
            primary: $primary,
            subclasses: $series,
            tsv: include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/", $file)),
            rows: {
                static CACHE: OnceLock<Vec<Profile>> = OnceLock::new();
                &CACHE
            },
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/catalogs.rs"));

impl Catalog {
    pub fn by_id(id: &str) -> Option<&'static Self> {
        CATALOGS.iter().find(|c| c.id == id)
    }
    pub fn parse(&self, data: &str) -> Result<Vec<Profile>> {
        self.family.parse_catalog(data, self)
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
    /// Выбор по ID редакции или полному обозначению в пределах семейства.
    pub fn by_standard(self, standard: &str) -> Option<&'static Catalog> {
        self.catalogs()
            .find(|c| c.standard_id == standard || c.standard == standard)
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
