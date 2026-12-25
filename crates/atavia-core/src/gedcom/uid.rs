//! Stálá čísla událostí, knih a zápisů z pramenů v GEDCOM (`UID`, v 5.5.1 vlastní `_UID`). Podle nich se při
//! načtení změn ze souboru pozná, že údaj opravuje bydliště, povolání nebo knihu, kterou už
//! rodokmen má, i když se v něm nic neshoduje.
//!
//! Číslo je UUID verze 8 složené z náhodného čísla rodokmenu (`meta`) a čísla řádku, takže se
//! nikam neukládá a z cizího rodokmenu se nepozná.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, params};

use crate::store::StoreError;

const META_KEY: &str = "gedcom_uid";
/// Tabulka jen v paměti spojení: čísla ze souboru načteného kvůli spojení.
const TABLE: &str = "temp.merge_uid";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UidKind {
    Event = 1,
    Source = 2,
    /// Zápis z pramene, který dokládá víc údajů (`citation.share_id`).
    SharedRecord = 3,
    /// Zápis u jediného údaje (`citation.id`).
    Record = 4,
    /// Zápis, u kterého soubor uvádí jeho hlavní událost (jen při spojení).
    MainRecord = 5,
}

/// Založí číslo rodokmenu, pokud ho ještě nemá. Starší verze programu ho nečtou.
pub(crate) fn ensure(conn: &Connection) -> Result<(), StoreError> {
    if tree_number(conn)?.is_some() {
        return Ok(());
    }
    let mut bytes = [0u8; 8];
    // bez náhodného čísla se jen nezapíšou čísla událostí
    if getrandom::fill(&mut bytes).is_ok() {
        conn.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            params![META_KEY, format!("{:016x}", u64::from_be_bytes(bytes))],
        )?;
    }
    Ok(())
}

pub(crate) fn tree_number(conn: &Connection) -> Result<Option<u64>, StoreError> {
    let text: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = ?1", [META_KEY], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(text.and_then(|t| u64::from_str_radix(t.trim(), 16).ok()))
}

/// Číslo rodokmenu, jak se píše do hlavičky GEDCOM.
pub(crate) fn tree_text(conn: &Connection) -> Result<Option<String>, StoreError> {
    Ok(tree_number(conn)?.map(|n| format!("{n:016x}")))
}

pub(crate) fn uid_text(tree: u64, kind: UidKind, id: i64) -> String {
    format!(
        "{:08x}-{:04x}-8{:03x}-{:04x}-{:012x}",
        tree >> 32,
        (tree >> 16) & 0xffff,
        (tree >> 4) & 0xfff,
        0x8000 | ((tree & 0xf) << 8) | kind as u64,
        id & 0xffff_ffff_ffff
    )
}

pub(crate) fn parse(tree: u64, kind: UidKind, uid: &str) -> Option<i64> {
    let uid = uid.trim().to_lowercase();
    let id = i64::from_str_radix(uid.rsplit('-').next()?, 16).ok()?;
    (uid == uid_text(tree, kind, id)).then_some(id)
}

/// Číslo zápisu z pramene; zápis u víc údajů má u všech stejné.
pub(crate) fn record_text(tree: u64, c: &crate::sources::Citation) -> Option<String> {
    match (c.share, c.id) {
        (Some(share), _) => Some(uid_text(tree, UidKind::SharedRecord, share)),
        (None, Some(id)) => Some(uid_text(tree, UidKind::Record, id)),
        (None, None) => None,
    }
}

/// Připraví rodokmen načítaný kvůli spojení na čísla ze souboru.
pub(crate) fn prepare(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(&format!(
        "CREATE TABLE IF NOT EXISTS {TABLE} (kind INTEGER NOT NULL, id INTEGER NOT NULL, uid TEXT NOT NULL)"
    ))?;
    Ok(())
}

pub(crate) fn remember(
    conn: &Connection,
    kind: UidKind,
    id: i64,
    uid: &str,
) -> Result<(), StoreError> {
    if !uid.trim().is_empty() {
        conn.execute(
            &format!("INSERT INTO {TABLE} (kind, id, uid) VALUES (?1, ?2, ?3)"),
            params![kind as i64, id, uid.trim()],
        )?;
    }
    Ok(())
}

/// Je rodokmen načtený ze souboru GEDCOM kvůli spojení?
fn prepared(other: &Connection) -> Result<bool, StoreError> {
    Ok(other.query_row(
        "SELECT EXISTS (SELECT 1 FROM temp.sqlite_master WHERE name = 'merge_uid')",
        [],
        |r| r.get(0),
    )?)
}

/// Zápisy (čísla citací) načteného souboru, které uvádějí svou hlavní událost.
pub(crate) fn main_records(other: &Connection) -> Result<HashSet<i64>, StoreError> {
    if !prepared(other)? {
        return Ok(HashSet::new());
    }
    Ok(other
        .prepare(&format!("SELECT id FROM {TABLE} WHERE kind = ?1"))?
        .query_map([UidKind::MainRecord as i64], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

/// Číslo v načteném souboru → číslo téhož v rodokmenu `this`.
pub(crate) fn known(
    this: &Connection,
    other: &Connection,
    kind: UidKind,
) -> Result<HashMap<i64, i64>, StoreError> {
    let prepared = prepared(other)?;
    let Some(tree) = tree_number(this)?.filter(|_| prepared) else {
        return Ok(HashMap::new());
    };
    let rows: Vec<(i64, String)> = other
        .prepare(&format!("SELECT id, uid FROM {TABLE} WHERE kind = ?1"))?
        .query_map([kind as i64], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(id, uid)| Some((id, parse(tree, kind, &uid)?)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_survives_text_and_belongs_to_one_tree() {
        let tree = 0x0123_4567_89ab_cdef;
        let uid = uid_text(tree, UidKind::Event, 1234);
        assert_eq!(uid, "01234567-89ab-8cde-8f01-0000000004d2");
        assert_eq!(parse(tree, UidKind::Event, &uid.to_uppercase()), Some(1234));
        assert_eq!(parse(tree, UidKind::Source, &uid), None);
        assert_eq!(parse(tree + 1, UidKind::Event, &uid), None);
        assert_eq!(parse(tree, UidKind::Event, "nesmysl"), None);
        assert_eq!(parse(tree, UidKind::Event, "příliš-žluťoučký"), None);
    }
}
