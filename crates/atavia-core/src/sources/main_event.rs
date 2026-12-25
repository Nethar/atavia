//! Hlavní událost zápisu, který dokládá víc údajů: o čem zápis je. Podle ní se jmenují snímky
//! v záloze a v GEDCOM ji označuje `SOUR.EVEN`.
//!
//! Sama se určí událost, u které zápis vznikl (nejnižší číslo citace); do tabulky se zapíše
//! jen jiná volba. Starší verze programu tabulku nečtou.

use rusqlite::{Connection, OptionalExtension, params};

use crate::store::StoreError;

pub(crate) fn ensure_schema(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS record_main (
             share_id INTEGER PRIMARY KEY,
             event_id INTEGER NOT NULL REFERENCES event(id) ON DELETE CASCADE
         );
         CREATE INDEX IF NOT EXISTS record_main_event ON record_main(event_id);",
    )?;
    Ok(())
}

/// Hlavní citace sdíleného zápisu: u zvolené události, jinak ta, u které zápis vznikl.
/// Osoba obecně je hlavní, jen když zápis u žádné události není.
pub(crate) fn main_of(conn: &Connection, share: i64) -> Result<Option<i64>, StoreError> {
    Ok(conn
        .prepare_cached(
            "SELECT c.id FROM citation c
             LEFT JOIN record_main m ON m.share_id = c.share_id AND m.event_id = c.event_id
             WHERE c.share_id = ?1
             ORDER BY m.event_id IS NULL, c.event_id IS NULL, c.id LIMIT 1",
        )?
        .query_row([share], |r| r.get(0))
        .optional()?)
}

/// Zvolí hlavní událost zápisu. Je-li hlavní už teď nebo zápis u události není, nic se nezmění.
pub(crate) fn set_main(conn: &Connection, share: i64, event: i64) -> Result<(), StoreError> {
    let cited: Option<i64> = conn
        .prepare_cached(
            "SELECT id FROM citation WHERE share_id = ?1 AND event_id = ?2 ORDER BY id LIMIT 1",
        )?
        .query_row([share, event], |r| r.get(0))
        .optional()?;
    if cited.is_none() || cited == main_of(conn, share)? {
        return Ok(());
    }
    conn.execute(
        "INSERT OR REPLACE INTO record_main (share_id, event_id) VALUES (?1, ?2)",
        params![share, event],
    )?;
    Ok(())
}

/// Totéž podle citace; u osoby obecně a u samostatného zápisu není co volit.
pub(crate) fn set_main_citation(conn: &Connection, citation: i64) -> Result<(), StoreError> {
    // citace nemusí být, zápis se v téže úpravě mohl od údaje odpojit
    let found: Option<(Option<i64>, Option<i64>)> = conn
        .query_row(
            "SELECT share_id, event_id FROM citation WHERE id = ?1",
            [citation],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    match found {
        Some((Some(share), Some(event))) => set_main(conn, share, event),
        _ => Ok(()),
    }
}

/// Nově přidělené číslo zápisu mohl dřív mít jiný, už smazaný zápis.
pub(super) fn forget(conn: &Connection, share: i64) -> Result<(), StoreError> {
    conn.execute("DELETE FROM record_main WHERE share_id = ?1", [share])?;
    Ok(())
}
