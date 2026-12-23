//! Co čeká na ověření: události se značkou „k ověření“ (třeba datum narození z přípisu
//! v zápisu dítěte, které ještě není potvrzené v matrice).

use serde::Serialize;

use crate::card::PersonRef;
use crate::model::PersonId;
use crate::store::{Store, StoreError};
use crate::web::data::cmp_cs;

/// Událost k ověření a koho se týká (u sňatku a rozvodu oba partneři).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UnverifiedEvent {
    pub event: i64,
    pub kind: String,
    pub date: String,
    pub place: String,
    pub description: String,
    /// Co a proč ověřit.
    pub note: String,
    pub people: Vec<PersonRef>,
}

impl Store {
    /// Všechny události k ověření, podle příjmení a jména osob.
    pub fn unverified_events(&self) -> Result<Vec<UnverifiedEvent>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT e.id, e.kind, e.date_text, coalesce(pl.name, ''), e.description,
                    coalesce(e.person_id, f.partner1), f.partner2, e.verify_note
             FROM event e LEFT JOIN place pl ON pl.id = e.place_id
             LEFT JOIN family f ON f.id = e.family_id
             WHERE e.unverified <> 0 ORDER BY e.sort_key IS NULL, e.sort_key, e.id",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    UnverifiedEvent {
                        event: r.get(0)?,
                        kind: r.get(1)?,
                        date: r.get(2)?,
                        place: r.get(3)?,
                        description: r.get(4)?,
                        note: r.get(7)?,
                        people: Vec::new(),
                    },
                    [
                        r.get::<_, Option<PersonId>>(5)?,
                        r.get::<_, Option<PersonId>>(6)?,
                    ],
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut out = Vec::with_capacity(rows.len());
        for (mut event, people) in rows {
            event.people = self.refs(people.into_iter().flatten())?;
            if !event.people.is_empty() {
                out.push(event);
            }
        }
        let surname = |e: &UnverifiedEvent| {
            let p = &e.people[0];
            if p.surname.is_empty() {
                p.birth_surname.clone()
            } else {
                p.surname.clone()
            }
        };
        out.sort_by(|a, b| {
            cmp_cs(&surname(a), &surname(b))
                .then_with(|| cmp_cs(&a.people[0].given, &b.people[0].given))
                .then_with(|| a.people[0].id.cmp(&b.people[0].id))
        });
        Ok(out)
    }
}
