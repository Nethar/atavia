//! Podrobné hledání při psaní: slova ve všech údajích a léta událostí najednou.
//!
//! Osoba vyhovuje, když má každé slovo v některém údaji a v zadaných letech aspoň jednu
//! událost. Vrátí se i počty nálezů v jednotlivých polích, podle kterých jde nález zúžit.

use std::collections::HashMap;

use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::card::PersonRef;
use crate::date::GenDate;
use crate::model::PersonId;
use crate::store::{Store, StoreError};
use crate::web::data::cs_key;

use super::find::TextField;
use super::quick::{Found, Matcher, Partners, text, who};
use super::words::Words;

/// Kolik údajů se u osoby nejvýš ukáže.
const MAX_MATCHES: usize = 5;
/// Kolik událostí v zadaných letech se u osoby nejvýš ukáže.
const MAX_YEARS: usize = 3;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DetailQuery {
    /// Hledaná slova; prázdné = jen podle let.
    pub text: String,
    /// Od a do kdy (rok, měsíc nebo den); prázdné = bez omezení.
    pub from: String,
    pub to: String,
    /// Druh události, která má být v zadaných letech; prázdné = kterákoli.
    pub event: Option<String>,
    /// Jen osoby, u kterých se něco našlo v tomto poli.
    pub field: Option<TextField>,
    /// U míst hledat i v jiných (historických, cizojazyčných) názvech a v nadřazených
    /// místech, takže „Morava“ najde i narozené v Brně.
    pub place_hierarchy: bool,
    /// Kolik osob vrátit i s údaji.
    pub limit: usize,
}

/// Údaj, ve kterém se osoba našla.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HitMatch {
    /// Kód pole (`birth_place` …), u data druh události (`marriage` …).
    pub field: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchHit {
    pub person: PersonRef,
    pub matches: Vec<HitMatch>,
    /// Události v zadaných letech (druh a datum).
    pub years: Vec<HitMatch>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SearchResult {
    /// Prvních `limit` osob podle příjmení a jména.
    pub hits: Vec<SearchHit>,
    /// Všechny nalezené osoby ve stejném pořadí.
    pub ids: Vec<PersonId>,
    /// Kolik osob se našlo bez zúžení na pole.
    pub everywhere: usize,
    /// V kolika osobách se něco našlo v jednotlivých polích (od nejčastějšího).
    pub counts: Vec<(TextField, usize)>,
}

/// Rozmezí dnů `rrrrmmdd` zadané v okně, `None` bez omezení.
fn range(query: &DetailQuery) -> Result<Option<(i64, i64)>, StoreError> {
    const OPEN: i64 = i64::MAX / 2;
    let span = |text: &str| match text.trim() {
        "" => Ok(None),
        text => GenDate::parse_legacy(text)
            .as_ref()
            .and_then(crate::check::date_span)
            .map(Some)
            .ok_or_else(|| StoreError::Invalid(tr!("search.bad_date", date = text))),
    };
    let (from, to) = (span(&query.from)?, span(&query.to)?);
    if from.is_none() && to.is_none() {
        return Ok(None);
    }
    let range = (from.map_or(-OPEN, |s| s.0), to.map_or(OPEN, |s| s.1));
    if range.0 > range.1 {
        return Err(StoreError::Invalid(tr!("search.range_reversed")));
    }
    Ok(Some(range))
}

/// Údaje, které se u osoby ukážou: nejdřív ze zvoleného pole, pak ty, které přidají další
/// hledané slovo, a nakonec ostatní. Slovo, které je vidět ve jméně, se neopakuje.
fn shown(found: Found, person: &PersonRef, field: Option<TextField>) -> Vec<HitMatch> {
    let mut seen = 0;
    let mut list: Vec<(u8, HitMatch)> = Vec::new();
    for (m, (of, mask)) in found.matches.into_iter().zip(found.masks) {
        let in_name = matches!(
            of,
            TextField::Given | TextField::Surname | TextField::BirthSurname
        ) && person.name.contains(&m.text);
        let rank = match field {
            Some(f) if f == of => 0,
            _ if mask & !seen != 0 => 1,
            _ => 2,
        };
        seen |= mask;
        if !in_name {
            list.push((
                rank,
                HitMatch {
                    field: m.field,
                    value: m.text,
                },
            ));
        }
    }
    list.sort_by_key(|(rank, _)| *rank);
    list.truncate(MAX_MATCHES);
    list.into_iter().map(|(_, m)| m).collect()
}

impl Store {
    /// Podrobné hledání. Neúplná a přibližná data vyhovují, když se jejich možné rozmezí
    /// s hledaným překrývá. `None`, když `stop` hledání přerušil.
    pub fn detail_search(
        &self,
        query: &DetailQuery,
        stop: &dyn Fn() -> bool,
    ) -> Result<Option<SearchResult>, StoreError> {
        let range = range(query)?;
        let words = Words::parse(&query.text);
        let all = words.all();
        let by_words = !words.0.is_empty();
        // „Sytová 2“ je číslo domu, ne osoba s ID 2
        let one_word = words.0.len() == 1;
        if !by_words && range.is_none() {
            return Ok(Some(SearchResult::default()));
        }
        let mut m = Matcher::new(words, 0, true, stop);
        let done = !by_words
            || self.quick_scan(
                &mut m,
                "SELECT person_id, given, surname, kind = 'birth' FROM person_name",
                |m, r| {
                    let id = r.get(0)?;
                    m.text(id, TextField::Given, text(r, 1)?);
                    let field = if r.get(3)? {
                        TextField::BirthSurname
                    } else {
                        TextField::Surname
                    };
                    m.text(id, field, text(r, 2)?);
                    Ok(())
                },
            )? && (!one_word || self.quick_scan(
                &mut m,
                "SELECT id, coalesce(nullif(trim(legacy_id), ''), CAST(id AS TEXT)) FROM person",
                |m, r| {
                    m.text(r.get(0)?, TextField::Ident, text(r, 1)?);
                    Ok(())
                },
            )?) && self.scan_data(&mut m, query.place_hierarchy, true)?;
        if !done {
            return Ok(None);
        }
        let mut found = std::mem::take(&mut m.found);
        found.retain(|_, f| f.in_data == all);

        let mut years: HashMap<PersonId, Vec<HitMatch>> = HashMap::new();
        if let Some(range) = range {
            let only = by_words.then_some(&found);
            match self.in_years(&mut m, range, query.event.as_deref(), only)? {
                Some(y) => years = y,
                None => return Ok(None),
            }
            if by_words {
                found.retain(|id, _| years.contains_key(id));
            } else {
                found = years.keys().map(|id| (*id, Found::default())).collect();
            }
        }

        let everywhere = found.len();
        let mut per_field = [0usize; 64];
        for f in found.values() {
            let mut bits = f.fields;
            while bits != 0 {
                per_field[bits.trailing_zeros() as usize] += 1;
                bits &= bits - 1;
            }
        }
        let mut counts: Vec<(TextField, usize)> = TextField::ALL
            .into_iter()
            .map(|f| (f, per_field[f as usize]))
            .filter(|(_, n)| *n > 0)
            .collect();
        counts.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        if let Some(field) = query.field {
            found.retain(|_, f| f.fields & 1 << field as u64 != 0);
        }

        let ids = self.by_name(&found)?;
        if stop() {
            return Ok(None);
        }
        let mut hits = Vec::new();
        for id in ids.iter().take(query.limit) {
            let (Some(person), Some(f)) = (self.person_ref(*id)?, found.remove(id)) else {
                continue;
            };
            hits.push(SearchHit {
                matches: shown(f, &person, query.field),
                years: years.remove(id).unwrap_or_default(),
                person,
            });
        }
        Ok(Some(SearchResult {
            hits,
            ids,
            everywhere,
            counts,
        }))
    }

    /// Události v zadaném rozmezí u každé osoby (událost svazku u obou partnerů).
    fn in_years(
        &self,
        m: &mut Matcher,
        (min, max): (i64, i64),
        event: Option<&str>,
        only: Option<&HashMap<PersonId, Found>>,
    ) -> Result<Option<HashMap<PersonId, Vec<HitMatch>>>, StoreError> {
        let mut partners = Partners::new();
        let mut years: HashMap<PersonId, Vec<HitMatch>> = HashMap::new();
        let done = self.quick_scan(m, "SELECT id, partner1, partner2 FROM family", |_, r| {
            partners.insert(r.get(0)?, [r.get(1)?, r.get(2)?]);
            Ok(())
        })? && self.quick_scan_with(
            m,
            "SELECT person_id, family_id, kind, date_text, date_json FROM event
             WHERE date_json IS NOT NULL AND (?1 IS NULL OR kind = ?1)
             ORDER BY sort_key IS NULL, sort_key, id",
            params![event],
            |_, r| {
                let mut people = who(&partners, r.get(0)?, r.get(1)?);
                people.retain(|p| only.is_none_or(|o| o.contains_key(p)));
                if people.is_empty() {
                    return Ok(());
                }
                let span = serde_json::from_str::<GenDate>(text(r, 4)?)
                    .ok()
                    .as_ref()
                    .and_then(crate::check::date_span);
                if !span.is_some_and(|(a, b)| a <= max && b >= min) {
                    return Ok(());
                }
                for p in people {
                    let list = years.entry(p).or_default();
                    if list.len() < MAX_YEARS {
                        list.push(HitMatch {
                            field: text(r, 2)?.to_string(),
                            value: text(r, 3)?.to_string(),
                        });
                    }
                }
                Ok(())
            },
        )?;
        Ok(done.then_some(years))
    }

    /// Nalezené osoby podle příjmení a jména.
    fn by_name(&self, found: &HashMap<PersonId, Found>) -> Result<Vec<PersonId>, StoreError> {
        let mut names: HashMap<PersonId, (String, String)> = HashMap::with_capacity(found.len());
        let mut stmt = self.conn.prepare(
            "SELECT person_id, surname, given FROM person_name ORDER BY kind <> 'primary', position",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let id = r.get(0)?;
            if found.contains_key(&id) && !names.contains_key(&id) {
                names.insert(id, (r.get(1)?, r.get(2)?));
            }
        }
        let mut ids: Vec<PersonId> = found.keys().copied().collect();
        let empty = Default::default();
        ids.sort_by_cached_key(|id| {
            let (surname, given) = names.get(id).unwrap_or(&empty);
            (cs_key(surname), cs_key(given), *id)
        });
        Ok(ids)
    }
}
