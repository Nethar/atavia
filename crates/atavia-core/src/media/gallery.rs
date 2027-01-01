//! Údaje pro galerii všech fotek a souborů: kdo na snímku je a do kterého roku patří.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::card::MediaId;
use crate::model::PersonId;
use crate::store::{Store, StoreError};

/// Událost, u které je médium snímkem.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct MediaEvent {
    pub kind: String,
    pub year: Option<i64>,
    pub place: String,
}

/// Osoby jednoho média. Média bez osob a bez roku v seznamu nejsou.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct MediaPersons {
    pub id: MediaId,
    /// Nejdřív osoby, které médium mají, pak portrétované a nakonec osoby ze zápisů, u kterých
    /// je snímkem (u svatby oba partneři). Každá jen jednou.
    pub persons: Vec<PersonId>,
    /// Rok události, u které je snímkem (při více událostech nejstarší).
    pub event_year: Option<i64>,
    /// Události, u kterých je snímkem, k hledání podle druhu, roku a místa. Každá jen jednou.
    pub events: Vec<MediaEvent>,
}

/// Média s osobami a událostí (klíč data, druh, místo); řádek může mít víc osob (partneři).
const QUERIES: [&str; 3] = [
    "SELECT l.media_id, l.person_id, NULL, NULL, NULL, NULL FROM media_link l
     JOIN person p ON p.id = l.person_id ORDER BY l.media_id, l.rowid",
    "SELECT portrait_media_id, id, NULL, NULL, NULL, NULL FROM person
     WHERE portrait_media_id IS NOT NULL ORDER BY portrait_media_id, id",
    "SELECT i.media_id, coalesce(c.person_id, e.person_id, f.partner1), f.partner2, e.sort_key,
            e.kind, coalesce(p.name, '')
     FROM (SELECT media_id, citation_id FROM citation_image
           UNION SELECT media_id, id FROM citation WHERE media_id IS NOT NULL) i
     JOIN citation c ON c.id = i.citation_id
     LEFT JOIN event e ON e.id = c.event_id
     LEFT JOIN family f ON f.id = e.family_id
     LEFT JOIN place p ON p.id = e.place_id
     ORDER BY i.media_id, c.id",
];

impl Store {
    /// Kdo je na kterém médiu, najednou pro celý rodokmen.
    pub fn media_persons(&self) -> Result<Vec<MediaPersons>, StoreError> {
        let mut all: BTreeMap<MediaId, MediaPersons> = BTreeMap::new();
        for sql in QUERIES {
            let mut stmt = self.conn.prepare(sql)?;
            let mut rows = stmt.query([])?;
            while let Some(r) = rows.next()? {
                let id: MediaId = r.get(0)?;
                let m = all.entry(id).or_insert_with(|| MediaPersons {
                    id,
                    ..Default::default()
                });
                let pair: [Option<PersonId>; 2] = [r.get(1)?, r.get(2)?];
                for person in pair.into_iter().flatten() {
                    if !m.persons.contains(&person) {
                        m.persons.push(person);
                    }
                }
                let year = r.get::<_, Option<i64>>(3)?.map(|key| key / 10_000);
                if let Some(kind) = r.get(4)? {
                    let event = MediaEvent {
                        kind,
                        year,
                        place: r.get(5)?,
                    };
                    if !m.events.contains(&event) {
                        m.events.push(event);
                    }
                }
                m.event_year = match (m.event_year, year) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
            }
        }
        Ok(all.into_values().collect())
    }
}
