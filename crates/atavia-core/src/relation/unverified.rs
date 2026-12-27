//! Neověřený rodič: u dítěte je zapsaný otec nebo matka, ale zatím to nepotvrzuje pramen.
//!
//! Značka patří dvojici dítě a rodič, ne rodině: sourozenců ani druhého rodiče se netýká
//! a zůstane, i když se dítě přepíše do jiné rodiny se stejným rodičem. Starší verze programu
//! tabulku nečtou.

use std::collections::HashSet;

use rusqlite::{Connection, params};

use crate::edit::{err, with_name};
use crate::model::PersonId;
use crate::store::{Store, StoreError};

/// Podmínka: osoba `child_id` je dítětem osoby `parent_id`.
const LINKED: &str = "EXISTS (
    SELECT 1 FROM family_child fc JOIN family f ON f.id = fc.family_id
    WHERE fc.person_id = parent_unverified.child_id
      AND parent_unverified.parent_id IN (f.partner1, f.partner2))";

pub(crate) fn ensure_schema(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS parent_unverified (
             child_id  INTEGER NOT NULL REFERENCES person(id) ON DELETE CASCADE,
             parent_id INTEGER NOT NULL REFERENCES person(id) ON DELETE CASCADE,
             PRIMARY KEY (child_id, parent_id)
         );
         CREATE INDEX IF NOT EXISTS parent_unverified_parent ON parent_unverified(parent_id);",
    )?;
    Ok(())
}

/// Neověření rodiče osoby.
pub(crate) fn of_child(
    conn: &Connection,
    child: PersonId,
) -> Result<HashSet<PersonId>, StoreError> {
    let mut stmt =
        conn.prepare_cached("SELECT parent_id FROM parent_unverified WHERE child_id = ?1")?;
    let found = stmt
        .query_map([child], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(found)
}

/// Všechny značky v rodokmenu jako dvojice dítě a rodič.
pub(crate) fn all(conn: &Connection) -> Result<HashSet<(PersonId, PersonId)>, StoreError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT child_id, parent_id FROM parent_unverified WHERE {LINKED}"
    ))?;
    let found = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(found)
}

pub(crate) fn mark(conn: &Connection, child: PersonId, parent: PersonId) -> Result<(), StoreError> {
    conn.execute(
        "INSERT OR IGNORE INTO parent_unverified (child_id, parent_id) VALUES (?1, ?2)",
        [child, parent],
    )?;
    Ok(())
}

pub(crate) fn unmark(
    conn: &Connection,
    child: PersonId,
    parent: PersonId,
) -> Result<(), StoreError> {
    conn.execute(
        "DELETE FROM parent_unverified WHERE child_id = ?1 AND parent_id = ?2",
        [child, parent],
    )?;
    Ok(())
}

/// Odpojený rodič značku ztratí, aby se neobjevila, až ho někdo připojí znovu.
pub(crate) fn drop_unlinked(conn: &Connection) -> Result<(), StoreError> {
    conn.execute(
        &format!("DELETE FROM parent_unverified WHERE NOT {LINKED}"),
        [],
    )?;
    Ok(())
}

/// Před sloučením osob: má-li ponechaná osoba tutéž vazbu bez značky, je ověřená
/// a značka slučované osoby se nepřenese.
pub(crate) fn before_merge(
    conn: &Connection,
    keep: PersonId,
    remove: PersonId,
) -> Result<(), StoreError> {
    for (own, other) in [("child_id", "parent_id"), ("parent_id", "child_id")] {
        let (child, parent) = if own == "child_id" {
            ("?1", "u.parent_id")
        } else {
            ("u.child_id", "?1")
        };
        conn.execute(
            &format!(
                "DELETE FROM parent_unverified AS u WHERE u.{own} = ?2
                   AND EXISTS (SELECT 1 FROM family_child fc JOIN family f ON f.id = fc.family_id
                               WHERE fc.person_id = {child} AND {parent} IN (f.partner1, f.partner2))
                   AND NOT EXISTS (SELECT 1 FROM parent_unverified k
                                   WHERE k.{own} = ?1 AND k.{other} = u.{other})"
            ),
            params![keep, remove],
        )?;
    }
    Ok(())
}

impl Store {
    /// Označí otce nebo matku dítěte jako neověřené, nebo značku zruší.
    pub fn set_parent_unverified(
        &mut self,
        child: PersonId,
        parent: PersonId,
        unverified: bool,
    ) -> Result<(), StoreError> {
        self.ensure_unlocked(&[child])?;
        let label = with_name(&tr!("history.parent_unverified"), &self.stored_name(child));
        self.edit(&label, |c| {
            if !super::links(c, child)?
                .iter()
                .any(|l| l.partners().any(|p| p == parent))
            {
                return Err(err(tr!("edit.not_partners_child")));
            }
            if unverified {
                mark(c, child, parent)
            } else {
                unmark(c, child, parent)
            }
        })
    }
}
