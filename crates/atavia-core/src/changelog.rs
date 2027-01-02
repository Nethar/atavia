//! Deník změn uložený v souboru rodokmenu.
//!
//! Kroky Zpět/Znovu platí jen do zavření rodokmenu. Aby bylo vidět i to, co se
//! v rodokmenu měnilo dřív, zapíše každá úprava do tabulky `change_log` krátký
//! záznam: čas, popis kroku (stejný jako v Historii změn) a osobu, které se týká.
//! Záznamy se nedají vrátit, jen přečíst. Drží se jich posledních [`LOG_LIMIT`].
//! U každé úpravy je i to, které údaje se změnily a jak (`detail.rs`).
//! Úprava vrácená zpět v deníku zůstane s časem vrácení, aby nezmizela beze stopy.
//!
//! Tabulka je doplněk schématu (`ensure_additions`): starší verze programu ji
//! nečtou ani nemění, soubor tedy dál otevřou.

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::model::PersonId;
use crate::store::{Store, StoreError};

pub mod detail;
pub use detail::{ChangeDetail, ChangeItem};

/// Kolik záznamů deník drží.
pub const LOG_LIMIT: i64 = 500;

/// Sady změn větší než tato (hromadné úpravy) se nezkoumají, kterých osob se týkaly.
const ANALYSE_LIMIT: usize = 256 * 1024;

/// Záznam deníku změn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    pub id: i64,
    /// Čas úpravy (UTC, ISO 8601).
    pub at: String,
    pub label: String,
    /// Osoba, které se úprava týkala, pokud v rodokmenu pořád je.
    pub person: Option<PersonId>,
    /// Kdy byla úprava vrácena zpět (UTC, ISO 8601); `None` = platí.
    #[serde(default)]
    pub undone: Option<String>,
    /// Co se změnilo; `None` u úprav ze starší verze programu, která to neukládala.
    #[serde(default)]
    pub detail: Option<ChangeDetail>,
}

pub(crate) fn ensure_schema(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS change_log (
             id        INTEGER PRIMARY KEY,
             at        TEXT NOT NULL,
             label     TEXT NOT NULL,
             person_id INTEGER
         );",
    )?;
    // starší verze sloupec nečtou, vrácenou úpravu ukážou jako ostatní
    if !crate::store::has_column(conn, "change_log", "undone_at")? {
        conn.execute_batch("ALTER TABLE change_log ADD COLUMN undone_at TEXT")?;
    }
    // staré a nové hodnoty (JSON, viz ChangeDetail); starší verze je nečtou
    if !crate::store::has_column(conn, "change_log", "detail")? {
        conn.execute_batch("ALTER TABLE change_log ADD COLUMN detail TEXT")?;
    }
    Ok(())
}

/// Uložený záznam pro Znovu po Zpět (vrátí se pod stejným číslem).
#[derive(Clone)]
pub(crate) struct Logged {
    pub(crate) id: i64,
    at: String,
    label: String,
    pub(crate) person: Option<PersonId>,
    pub(crate) detail: Option<ChangeDetail>,
}

fn to_json(detail: Option<&ChangeDetail>) -> Option<String> {
    detail.and_then(|d| serde_json::to_string(d).ok())
}

impl Store {
    /// Zapíše úpravu do deníku. Chyba zápisu úpravu nezastaví (deník je jen pro přehled).
    pub(crate) fn log_change(&self, at: &str, label: &str, changes: &[u8]) -> Option<Logged> {
        let person = self.subject_person(label, changes);
        let detail = detail::of_changes(self, changes, person).ok();
        let conn = &self.conn;
        let id = (|| -> Result<i64, StoreError> {
            conn.execute(
                "INSERT INTO change_log (at, label, person_id, detail) VALUES (?1, ?2, ?3, ?4)",
                params![at, label, person, to_json(detail.as_ref())],
            )?;
            let id = conn.last_insert_rowid();
            conn.execute(
                "DELETE FROM change_log WHERE id <= ?1",
                params![id - LOG_LIMIT],
            )?;
            Ok(id)
        })()
        .ok()?;
        Some(Logged {
            id,
            at: at.to_string(),
            label: label.to_string(),
            person,
            detail,
        })
    }

    /// Poznamená, že úprava byla vrácena zpět.
    pub(crate) fn log_undone(&self, logged: &Logged) {
        self.write_aside(|conn| {
            Ok(conn.execute(
                "UPDATE change_log SET undone_at = ?2 WHERE id = ?1",
                params![logged.id, crate::edit::now_iso()],
            )?)
        })
        .ok();
    }

    /// Znovu provedená úprava zase platí.
    pub(crate) fn log_redone(&self, logged: &Logged) {
        self.write_aside(|conn| {
            Ok(conn.execute(
                "INSERT OR REPLACE INTO change_log (id, at, label, person_id, detail)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    logged.id,
                    logged.at,
                    logged.label,
                    logged.person,
                    to_json(logged.detail.as_ref())
                ],
            )?)
        })
        .ok();
    }

    /// Posledních [`LOG_LIMIT`] záznamů deníku od nejnovějšího, bez záznamů `skip`
    /// (úpravy od otevření, které Historie změn ukazuje jako kroky Zpět a Znovu).
    pub(crate) fn earlier_changes(&self, skip: &[i64]) -> Vec<LogEntry> {
        let result = (|| -> Result<Vec<LogEntry>, StoreError> {
            let mut stmt = self.conn.prepare(
                "SELECT l.id, l.at, l.label, p.id, l.undone_at, l.detail FROM change_log l
                 LEFT JOIN person p ON p.id = l.person_id
                 ORDER BY l.id DESC LIMIT ?1",
            )?;
            let rows = stmt
                .query_map([LOG_LIMIT + skip.len() as i64], |r| {
                    Ok(LogEntry {
                        id: r.get(0)?,
                        at: r.get(1)?,
                        label: r.get(2)?,
                        person: r.get(3)?,
                        undone: r.get(4)?,
                        // poškozený nebo novější zápis nesmí skrýt celý deník
                        detail: r
                            .get::<_, Option<String>>(5)?
                            .and_then(|json| serde_json::from_str(&json).ok()),
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows
                .into_iter()
                .filter(|e| !skip.contains(&e.id))
                .take(LOG_LIMIT as usize)
                .collect())
        })();
        result.unwrap_or_default()
    }

    /// Osoby, kterých se týkaly poslední platné úpravy, každá jednou, od nejnovější.
    pub fn recently_edited(&self, limit: usize) -> Vec<PersonId> {
        (|| -> rusqlite::Result<Vec<PersonId>> {
            self.conn
                .prepare(
                    "SELECT p.id FROM change_log l JOIN person p ON p.id = l.person_id
                     WHERE l.undone_at IS NULL
                     GROUP BY p.id ORDER BY MAX(l.id) DESC LIMIT ?1",
                )?
                .query_map([limit as i64], |r| r.get(0))?
                .collect()
        })()
        .unwrap_or_default()
    }

    /// Osoba, které se úprava týkala: jediná dotčená osoba, nebo ta dotčená,
    /// jejíž jméno je v popisu kroku nejdřív. Jinak žádná.
    fn subject_person(&self, label: &str, changes: &[u8]) -> Option<PersonId> {
        if changes.len() > ANALYSE_LIMIT {
            return None;
        }
        let touched = crate::changes::touched_by(&self.conn, changes).ok()??;
        let people: Vec<PersonId> = touched.people.into_iter().collect();
        if people.len() == 1 {
            return people.first().copied();
        }
        let label = label.to_lowercase();
        // víc dotčených osob (např. nový partner a osoba, ke které se přidal):
        // ta, jejíž jméno je v popisu první
        people
            .into_iter()
            .take(50)
            .filter_map(|id| {
                // popis mohl vzniknout s jinou volbou Jména žen, proto obě příjmení
                let p = self.person_ref(id).ok().flatten()?;
                [&p.surname, &p.birth_surname]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .map(|s| format!("{} {s}", p.given).trim().to_lowercase())
                    .chain([p.name.to_lowercase()])
                    .filter(|name| !name.is_empty())
                    .filter_map(|name| label.find(&name))
                    .min()
                    .map(|pos| (pos, id))
            })
            .min()
            .map(|(_, id)| id)
    }
}
