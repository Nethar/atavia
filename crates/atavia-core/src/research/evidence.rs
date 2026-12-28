//! Co je doložené: u narození, úmrtí a sňatku osob, jestli je u nich zápis z pramene,
//! jen údaj bez zápisu, nebo nic. Barví podle toho strom předků.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::model::{FamilyId, PersonId};
use crate::sources::Citation;
use crate::store::{Store, StoreError};

/// Jak dobře je údaj doložený.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EvidenceState {
    /// U údaje je zápis z pramene.
    Record,
    /// Datum nebo místo je známé, zápis chybí nebo je údaj označený jako neověřený.
    Known,
    #[default]
    Unknown,
    /// Osoba žije (jen u úmrtí).
    Living,
}

/// Jeden údaj (narození i s křtem, úmrtí i s pohřbem, sňatek).
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct EvidenceFact {
    pub state: EvidenceState,
    /// Událost, ze které je datum a místo; bez ní údaj v rodokmenu není.
    pub event: Option<i64>,
    pub kind: String,
    pub date: String,
    pub place: String,
    pub unverified: bool,
    /// Co a proč ověřit.
    pub note: String,
    /// Události údaje, u kterých je zápis.
    pub cited: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PersonEvidence {
    pub id: PersonId,
    pub locked: bool,
    pub birth: EvidenceFact,
    pub death: EvidenceFact,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UnionEvidence {
    pub id: FamilyId,
    pub people: Vec<PersonId>,
    /// Některý z partnerů je uzamčený.
    pub locked: bool,
    pub marriage: EvidenceFact,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Evidence {
    pub people: Vec<PersonEvidence>,
    pub unions: Vec<UnionEvidence>,
    /// Dvojice dítě a jeho neověřený rodič, jen u dětí z `people`.
    pub unverified_parents: Vec<(PersonId, PersonId)>,
}

pub(super) struct Row {
    id: i64,
    pub(super) kind: String,
    date: String,
    place: String,
    unverified: bool,
    note: String,
    pub(super) cited: bool,
}

impl Row {
    fn filled(&self) -> bool {
        !self.date.is_empty() || !self.place.is_empty()
    }
}

const ROWS_SQL: &str =
    "SELECT e.id, e.kind, trim(e.date_text), trim(coalesce(pl.name, '')), e.unverified,
            e.verify_note, EXISTS (SELECT 1 FROM citation c WHERE c.event_id = e.id), e.OWNER
     FROM event e LEFT JOIN place pl ON pl.id = e.place_id
     WHERE e.OWNER FILTER AND e.kind IN ('birth', 'baptism', 'death', 'burial', 'marriage')
     ORDER BY e.is_primary DESC, e.sort_key IS NULL, e.sort_key, e.id";

fn read_row(r: &rusqlite::Row) -> rusqlite::Result<Row> {
    Ok(Row {
        id: r.get(0)?,
        kind: r.get(1)?,
        date: r.get(2)?,
        place: r.get(3)?,
        unverified: r.get(4)?,
        note: r.get(5)?,
        cited: r.get(6)?,
    })
}

/// Události osoby (`column` = `person_id`) nebo svazku (`family_id`), hlavní první.
fn rows(conn: &Connection, column: &str, id: i64) -> Result<Vec<Row>, StoreError> {
    let sql = ROWS_SQL.replace("OWNER", column).replace("FILTER", "= ?1");
    let mut stmt = conn.prepare_cached(&sql)?;
    Ok(stmt.query_map([id], read_row)?.collect::<Result<_, _>>()?)
}

/// Jako `rows`, ale pro všechny osoby nebo svazky najednou.
pub(super) fn all_rows(
    conn: &Connection,
    column: &str,
) -> Result<HashMap<i64, Vec<Row>>, StoreError> {
    let sql = ROWS_SQL
        .replace("OWNER", column)
        .replace("FILTER", "IS NOT NULL");
    let mut stmt = conn.prepare(&sql)?;
    let mut out: HashMap<i64, Vec<Row>> = HashMap::new();
    let mut found = stmt.query([])?;
    while let Some(r) = found.next()? {
        out.entry(r.get(7)?).or_default().push(read_row(r)?);
    }
    Ok(out)
}

/// Údaj z událostí druhů `kinds`; ukazuje se první vyplněná v pořadí druhů. Zápis u kterékoli
/// z nich údaj dokládá (křest narození, pohřeb úmrtí), jen když není označená jako neověřená.
pub(super) fn fact(rows: &[Row], kinds: &[&str]) -> EvidenceFact {
    let group: Vec<&Row> = kinds
        .iter()
        .flat_map(|k| rows.iter().filter(move |r| r.kind == *k))
        .collect();
    let Some(shown) = group
        .iter()
        .find(|r| r.filled())
        .or_else(|| group.iter().find(|r| r.cited))
        .or_else(|| group.first())
    else {
        return EvidenceFact::default();
    };
    let proven = !shown.unverified && group.iter().any(|r| r.cited && !r.unverified);
    let cited: Vec<i64> = group.iter().filter(|r| r.cited).map(|r| r.id).collect();
    EvidenceFact {
        state: if proven {
            EvidenceState::Record
        } else if shown.filled() || !cited.is_empty() {
            EvidenceState::Known
        } else {
            EvidenceState::Unknown
        },
        event: Some(shown.id),
        kind: shown.kind.clone(),
        date: shown.date.clone(),
        place: shown.place.clone(),
        unverified: shown.unverified,
        note: shown.note.clone(),
        cited,
    }
}

impl Store {
    /// Jak jsou doložené údaje osob a sňatky svazků. Neexistující čísla se vynechají.
    pub fn evidence(
        &self,
        people: &[PersonId],
        unions: &[FamilyId],
    ) -> Result<Evidence, StoreError> {
        let mut out = Evidence::default();
        let mut person = self
            .conn
            .prepare_cached("SELECT living, locked FROM person WHERE id = ?1")?;
        for &id in people {
            let Some((living, locked)) = person
                .query_row([id], |r| Ok((r.get::<_, bool>(0)?, r.get::<_, bool>(1)?)))
                .optional()?
            else {
                continue;
            };
            let rows = rows(&self.conn, "person_id", id)?;
            let mut death = fact(&rows, &["death", "burial"]);
            if living && death.state == EvidenceState::Unknown {
                death.state = EvidenceState::Living;
            }
            out.people.push(PersonEvidence {
                id,
                locked,
                birth: fact(&rows, &["birth", "baptism"]),
                death,
            });
        }
        let mut family = self.conn.prepare_cached(
            "SELECT partner1, partner2, EXISTS (
                 SELECT 1 FROM person WHERE id IN (partner1, partner2) AND locked <> 0)
             FROM family WHERE id = ?1",
        )?;
        for &id in unions {
            let Some((a, b, locked)) = family
                .query_row([id], |r| {
                    Ok((
                        r.get::<_, Option<PersonId>>(0)?,
                        r.get::<_, Option<PersonId>>(1)?,
                        r.get::<_, bool>(2)?,
                    ))
                })
                .optional()?
            else {
                continue;
            };
            out.unions.push(UnionEvidence {
                id,
                people: a.into_iter().chain(b).collect(),
                locked,
                marriage: fact(&rows(&self.conn, "family_id", id)?, &["marriage"]),
            });
        }
        out.unverified_parents = crate::relation::unverified::all(&self.conn)?
            .into_iter()
            .filter(|(child, _)| people.contains(child))
            .collect();
        out.unverified_parents.sort_unstable();
        Ok(out)
    }

    /// Zápisy u událostí; zápis sdílený víc událostmi (narození a křest) jen jednou.
    pub fn event_records(&self, events: &[i64]) -> Result<Vec<Citation>, StoreError> {
        let mut out: Vec<Citation> = Vec::new();
        for &e in events {
            for c in crate::sources::read_citations(&self.conn, "event_id", e)? {
                if c.share.is_none() || !out.iter().any(|x| x.share == c.share) {
                    out.push(c);
                }
            }
        }
        Ok(out)
    }
}
