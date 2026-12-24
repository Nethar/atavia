//! Kniha, kterou uživatel zakládá, ale v rodokmenu už je.

use serde::{Deserialize, Serialize};

use super::archive::{archives_differ, periods_differ, same_book, sign_key};
use super::{SourceData, SourceId, SourceInfo, parse_header};
use crate::search::fold;
use crate::store::{Store, StoreError};

/// Pramen z rodokmenu, který odpovídá rozepsané nové knize.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownBook {
    pub id: SourceId,
    /// Nová kniha k ní nic nepřidává, stačí použít tu, která v rodokmenu je.
    /// Jinak se některý údaj liší a rozhodne uživatel.
    pub same: bool,
}

/// Stejně pojmenovaná kniha, u které si signatura, archiv ani období neodporují.
fn same_title(a: &SourceData, b: &SourceData) -> bool {
    let (sa, sb) = (sign_key(a), sign_key(b));
    fold(a.title.trim()) == fold(b.title.trim())
        && (sa.is_empty() || sb.is_empty() || sa == sb)
        && !archives_differ(a, b)
        && !periods_differ(a, b)
}

/// Nová kniha nemá žádný údaj, který by v existující chyběl nebo byl jiný.
fn adds_nothing(new: &SourceData, old: &SourceData) -> bool {
    let same = |a: &str, b: &str| fold(a.trim()) == fold(b.trim());
    let within = |a: &str, b: &str| a.trim().is_empty() || a.trim() == b.trim();
    let year = |a: Option<i32>, b: Option<i32>| a.is_none() || a == b;
    same(&new.title, &old.title)
        && same(&new.repository, &old.repository)
        && same(&new.call_number, &old.call_number)
        && within(&new.author, &old.author)
        && within(&new.url, &old.url)
        && within(&new.note, &old.note)
        && within(&new.scope.volume, &old.scope.volume)
        && year(new.scope.from, old.scope.from)
        && year(new.scope.to, old.scope.to)
        && new.scope.kinds.iter().all(|k| old.scope.kinds.contains(k))
        && new
            .scope
            .places
            .iter()
            .all(|p| old.scope.places.iter().any(|o| same(p, o)))
}

/// Najde v seznamu tutéž knihu: nejdřív úplně stejnou, pak podle signatury a archivu,
/// nakonec podle názvu. Jednotlivé dokumenty ani zápisy bez knihy knihami nejsou.
pub(super) fn find_book(sources: &[SourceInfo], data: &SourceData) -> Option<KnownBook> {
    let books = || {
        sources
            .iter()
            .filter(|s| !s.unsorted && s.data.document.is_empty())
    };
    let found = |s: &SourceInfo, same| KnownBook { id: s.id, same };
    if !data.title.trim().is_empty()
        && let Some(s) = books().find(|s| adds_nothing(data, &s.data))
    {
        return Some(found(s, true));
    }
    books()
        .find(|s| same_book(&s.data, data))
        .or_else(|| {
            (!data.title.trim().is_empty())
                .then(|| books().find(|s| same_title(&s.data, data)))
                .flatten()
        })
        .map(|s| found(s, false))
}

impl Store {
    /// Kniha z rodokmenu, která odpovídá rozepsané nové. Pozná ji i z celého popisu zápisu
    /// napsaného do názvu („Matrika N Zhoř 1843–1890, sign. 3095, pag. 75“).
    pub fn known_book(&self, data: &SourceData) -> Result<Option<KnownBook>, StoreError> {
        let sources = self.sources()?;
        if let Some(found) = find_book(&sources, data) {
            return Ok(Some(found));
        }
        let Some(line) = parse_header(&data.title) else {
            return Ok(None);
        };
        let mut data = data.clone();
        data.title = line.title;
        if data.call_number.trim().is_empty() {
            data.call_number = line.call_number;
        }
        if !line.repository.is_empty() {
            data.repository = line.repository;
        }
        Ok(find_book(&sources, &data).map(|b| KnownBook { same: false, ..b }))
    }

    /// Prameny, které jsou nejspíš totéž co `id`, k nabídce při sloučení: stejná signatura
    /// nebo stejný název. Dokumenty se porovnávají jen mezi sebou.
    pub fn source_twins(&self, id: SourceId) -> Result<Vec<SourceId>, StoreError> {
        let sources = self.sources()?;
        let Some(me) = sources.iter().find(|s| s.id == id && !s.unsorted) else {
            return Ok(Vec::new());
        };
        Ok(sources
            .iter()
            .filter(|s| s.id != id && !s.unsorted && s.data.document == me.data.document)
            .filter(|s| same_book(&s.data, &me.data) || same_title(&s.data, &me.data))
            .map(|s| s.id)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::super::guess_scope;
    use super::*;

    fn book(title: &str, repository: &str, call_number: &str) -> SourceData {
        SourceData {
            title: title.into(),
            repository: repository.into(),
            call_number: call_number.into(),
            scope: guess_scope(title),
            ..SourceData::default()
        }
    }

    #[test]
    fn recognizes_book_being_added() {
        let mut store = Store::in_memory().unwrap();
        let old = book("Matrika N Zhoř 1843–1890", "SOA v Zámrsku", "3095");
        let id = store
            .create_source(&SourceData {
                note: "291 snímků".into(),
                ..old.clone()
            })
            .unwrap();
        let find = |d: &SourceData| store.known_book(d).unwrap().map(|b| (b.id, b.same));

        // totéž bez poznámky nic nepřidává, vlastní poznámka ano
        assert_eq!(find(&old), Some((id, true)));
        let noted = SourceData {
            note: "chybí list 12".into(),
            ..old.clone()
        };
        assert_eq!(find(&noted), Some((id, false)));
        // stejná signatura a jiný název nebo zápis archivu
        let other = book(
            "Narození Zhoř",
            "Státní oblastní archiv v Zámrsku",
            "sign. 3095",
        );
        assert_eq!(find(&other), Some((id, false)));
        // jen název
        assert_eq!(
            find(&book("matrika n zhoř 1843–1890", "", "")),
            Some((id, false))
        );
        // celý popis zápisu v názvu
        let line = "Matrika N Zhoř 1843–1890, SOA v Zámrsku, sign. 3095, str. 110";
        assert_eq!(find(&book(line, "", "")), Some((id, false)));
    }

    #[test]
    fn twins_for_merging() {
        let mut store = Store::in_memory().unwrap();
        let mut add = |d: &SourceData| store.create_source(d).unwrap();
        let a = add(&book("Matrika N Zhoř 1843–1890", "SOA v Zámrsku", "3095"));
        let b = add(&book("Matrika N Zhoř 1843–1890", "SOA v Zámrsku", "3095"));
        let c = add(&book("Zhoř 1843–1890", "SOA v Zámrsku", "sign. 3095"));
        let d = add(&book("Matrika N Zhoř 1843–1890", "SOA v Zámrsku", "3096"));
        let mut twins = store.source_twins(a).unwrap();
        twins.sort_unstable();
        assert_eq!(twins, [b, c]);
        assert!(store.source_twins(d).unwrap().is_empty());
    }

    #[test]
    fn different_book_is_not_offered() {
        let mut store = Store::in_memory().unwrap();
        store
            .create_source(&book("Matrika N Zhoř 1843–1890", "SOA v Zámrsku", "3095"))
            .unwrap();
        store
            .create_source(&SourceData {
                title: "Rodný list".into(),
                document: "Rodný list".into(),
                ..SourceData::default()
            })
            .unwrap();
        for d in [
            // stejný název, jiná signatura nebo archiv
            book("Matrika N Zhoř 1843–1890", "SOA v Zámrsku", "3096"),
            book("Matrika N Zhoř 1843–1890", "Zemský archiv v Opavě", ""),
            book("Matrika N Zhoř 1891–1900", "SOA v Zámrsku", "3095"),
            book("Rodný list", "", ""),
            SourceData::default(),
        ] {
            assert_eq!(store.known_book(&d).unwrap(), None, "{d:?}");
        }
        let line = "Matrika N Zhoř 1843–1890, sign. 3096, str. 1";
        let found = store.source_from_line(line).unwrap().unwrap();
        assert_eq!(found.existing, None);
    }
}
