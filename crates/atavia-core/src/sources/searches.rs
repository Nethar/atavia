//! „Kde už jsem hledal“: knihy, ve kterých se osoba hledala bez výsledku, a knihy, které zbývá
//! projít. Není to pramen osoby: nepočítá se do pramenů, citací ani mezi doložené údaje.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::{SourceCopier, SourceId};
use crate::card::PersonRef;
use crate::model::PersonId;
use crate::store::{Store, StoreError};

/// Starší verze programu tabulku nečtou ani nemění.
pub(crate) const SEARCHES_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS source_search (
    id        INTEGER PRIMARY KEY,
    person_id INTEGER NOT NULL REFERENCES person(id) ON DELETE CASCADE,
    source_id INTEGER NOT NULL REFERENCES source(id) ON DELETE CASCADE,
    position  INTEGER NOT NULL DEFAULT 0,
    -- co se prošlo nebo zbývá projít: roky, strany
    extent    TEXT NOT NULL DEFAULT '',
    -- not_found, todo
    state     TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS source_search_person ON source_search(person_id);
CREATE INDEX IF NOT EXISTS source_search_source ON source_search(source_id);";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchState {
    /// Prohledáno, osoba v knize není.
    #[default]
    NotFound,
    /// Knihu zbývá projít.
    Todo,
}

impl SearchState {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
            Self::Todo => "todo",
        }
    }

    pub(crate) fn from_code(code: &str) -> Self {
        match code.trim() {
            "todo" => Self::Todo,
            _ => Self::NotFound,
        }
    }
}

/// Jedna kniha v seznamu „Kde už jsem hledal“ u osoby.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SourceSearch {
    pub source: SourceId,
    /// Prohledané roky nebo strany („1780–1800“).
    pub extent: String,
    pub state: SearchState,
}

/// U koho se v knize hledalo (okno Prameny).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchUse {
    pub person: PersonRef,
    pub extent: String,
    pub state: SearchState,
}

/// Kolik různých knih je u osoby prohledaných a kolik zbývá.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct SearchCount {
    pub done: usize,
    pub todo: usize,
}

impl SearchCount {
    /// `None`, když osoba žádný záznam nemá.
    pub(crate) fn of(list: &[SourceSearch]) -> Option<Self> {
        let books = |state| {
            list.iter()
                .filter(|s| s.state == state)
                .map(|s| s.source)
                .collect::<BTreeSet<_>>()
                .len()
        };
        (!list.is_empty()).then(|| Self {
            done: books(SearchState::NotFound),
            todo: books(SearchState::Todo),
        })
    }
}

pub(crate) fn read_searches(
    conn: &Connection,
    person: PersonId,
) -> Result<Vec<SourceSearch>, StoreError> {
    Ok(conn
        .prepare_cached(
            "SELECT source_id, extent, state FROM source_search
             WHERE person_id = ?1 ORDER BY position, id",
        )?
        .query_map([person], |r| {
            Ok(SourceSearch {
                source: r.get(0)?,
                extent: r.get(1)?,
                state: SearchState::from_code(&r.get::<_, String>(2)?),
            })
        })?
        .collect::<Result<_, _>>()?)
}

/// Zapíše celý seznam osoby. Smazané knihy a přihrádka zápisů bez knihy se vynechají; kniha
/// se stejným rozsahem zůstane jednou (viz `add`). Beze změny se nic nepřepisuje.
pub(crate) fn write_searches(
    conn: &Connection,
    person: PersonId,
    list: &[SourceSearch],
) -> Result<(), StoreError> {
    let mut new: Vec<SourceSearch> = Vec::new();
    for s in list {
        let exists: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM source WHERE id = ?1 AND unsorted = 0)",
            [s.source],
            |r| r.get(0),
        )?;
        if exists {
            add(&mut new, s);
        }
    }
    if new == read_searches(conn, person)? {
        return Ok(());
    }
    conn.execute("DELETE FROM source_search WHERE person_id = ?1", [person])?;
    for (position, s) in new.iter().enumerate() {
        conn.execute(
            "INSERT INTO source_search (person_id, source_id, position, extent, state)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![person, s.source, position as i64, s.extent, s.state.code()],
        )?;
    }
    Ok(())
}

/// Přidá knihu do seznamu. Je-li tam už se stejným rozsahem, zůstane jednou a platí
/// „nenalezeno“: kdo knihu prošel, tomu už nezbývá.
fn add(list: &mut Vec<SourceSearch>, s: &SourceSearch) {
    let extent = s.extent.trim();
    match list
        .iter_mut()
        .find(|x| x.source == s.source && x.extent == extent)
    {
        Some(x) if s.state == SearchState::NotFound => x.state = SearchState::NotFound,
        Some(_) => {}
        None => list.push(SourceSearch {
            extent: extent.to_string(),
            ..s.clone()
        }),
    }
}

/// Přidá záznamy k seznamu osoby (načtení GEDCOM, spojení rodokmenů).
pub(crate) fn add_searches(
    conn: &Connection,
    person: PersonId,
    more: &[SourceSearch],
) -> Result<(), StoreError> {
    let mut list = read_searches(conn, person)?;
    for s in more {
        add(&mut list, s);
    }
    write_searches(conn, person, &list)
}

/// Po sloučení knih nebo osob: tatáž kniha se stejným rozsahem zůstane u osoby jednou.
pub(crate) fn dedupe_searches(conn: &Connection) -> Result<(), StoreError> {
    let people: Vec<PersonId> = conn
        .prepare(
            "SELECT DISTINCT person_id FROM source_search
             GROUP BY person_id, source_id, extent HAVING count(*) > 1",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for person in people {
        write_searches(conn, person, &read_searches(conn, person)?)?;
    }
    Ok(())
}

/// Převezme seznam osoby `origin` druhého rodokmenu.
pub(crate) fn copy_searches(
    conn: &Connection,
    target: PersonId,
    origin: PersonId,
    sources: &mut SourceCopier<'_>,
) -> Result<(), StoreError> {
    let mut list = read_searches(sources.other(), origin)?;
    if list.is_empty() {
        return Ok(());
    }
    for s in &mut list {
        s.source = sources.copy(conn, s.source)?;
    }
    add_searches(conn, target, &list)
}

impl Store {
    /// U koho se v knize hledalo a u koho ji zbývá projít.
    pub fn source_searches(&self, source: SourceId) -> Result<Vec<SearchUse>, StoreError> {
        let rows: Vec<(PersonId, String, String)> = self
            .conn
            .prepare(
                "SELECT person_id, extent, state FROM source_search
                 WHERE source_id = ?1 ORDER BY person_id, position, id",
            )?
            .query_map([source], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<_, _>>()?;
        let mut out = Vec::new();
        for (person, extent, state) in rows {
            if let Some(person) = self.person_ref(person)? {
                out.push(SearchUse {
                    person,
                    extent,
                    state: SearchState::from_code(&state),
                });
            }
        }
        Ok(out)
    }
}

/// Počty knih u osob, které nějaký záznam mají.
pub(crate) fn counts<'a>(
    lists: impl Iterator<Item = (PersonId, &'a [SourceSearch])>,
) -> BTreeMap<PersonId, SearchCount> {
    lists
        .filter_map(|(id, list)| Some((id, SearchCount::of(list)?)))
        .collect()
}
