//! Úklid snímků vložených přímo u pramene (výřezy z matrik) nebo načtených z GEDCOM jen
//! k zápisu. Tabulka `citation_upload`
//! si je pamatuje. Když takový snímek přestane používat poslední zápis (odebrání od
//! zápisu, smazání zápisu, události, osoby nebo pramene), smaže se v témže kroku, takže
//! ho Zpět vrátí. Snímek, který se k zápisu vůbec nepřipojil (okno zavřené bez uložení),
//! se smaže při dalším otevření rodokmenu. Fotky a soubory vložené jinde se samy nemažou.

use rusqlite::{Connection, OptionalExtension};

use crate::store::{Store, StoreError, has_column};

/// Médium `m` nemá žádná osoba, portrét ani zápis u pramene.
pub(crate) const UNUSED: &str = "NOT EXISTS (SELECT 1 FROM media_link WHERE media_id = m.id)
    AND NOT EXISTS (SELECT 1 FROM person WHERE portrait_media_id = m.id)
    AND NOT EXISTS (SELECT 1 FROM citation_image WHERE media_id = m.id)
    AND NOT EXISTS (SELECT 1 FROM citation WHERE media_id = m.id)";

pub(crate) fn ensure_schema(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS citation_upload (
             media_id INTEGER PRIMARY KEY REFERENCES media(id) ON DELETE CASCADE
         )",
    )?;
    // soubor vybraný nebo přetažený z disku; ze schránky a ze starších verzí 0
    if !has_column(conn, "citation_upload", "from_file")? {
        conn.execute_batch(
            "ALTER TABLE citation_upload ADD COLUMN from_file INTEGER NOT NULL DEFAULT 0",
        )?;
    }
    Ok(())
}

/// Zapamatuje si, že snímek vznikl vložením u pramene.
pub(crate) fn mark(conn: &Connection, media: i64, from_file: bool) -> Result<(), StoreError> {
    conn.execute(
        "INSERT OR IGNORE INTO citation_upload (media_id, from_file) VALUES (?1, ?2)",
        (media, from_file),
    )?;
    Ok(())
}

/// Zapamatuje si snímky načtené z GEDCOM, které má jen zápis u pramene, ne osoba.
pub(crate) fn mark_imported(conn: &Connection) -> Result<(), StoreError> {
    conn.execute(
        "INSERT OR IGNORE INTO citation_upload (media_id)
         SELECT m.id FROM media m
         WHERE (EXISTS (SELECT 1 FROM citation_image WHERE media_id = m.id)
                OR EXISTS (SELECT 1 FROM citation WHERE media_id = m.id))
           AND NOT EXISTS (SELECT 1 FROM media_link WHERE media_id = m.id)
           AND NOT EXISTS (SELECT 1 FROM person WHERE portrait_media_id = m.id)",
        [],
    )?;
    Ok(())
}

/// Totéž pro jeden snímek: má-li ho jen zápis, odejde s posledním zápisem.
pub(crate) fn mark_record_only(conn: &Connection, media: i64) -> Result<(), StoreError> {
    conn.execute(
        "INSERT OR IGNORE INTO citation_upload (media_id)
         SELECT m.id FROM media m WHERE m.id = ?1
           AND NOT EXISTS (SELECT 1 FROM media_link WHERE media_id = m.id)
           AND NOT EXISTS (SELECT 1 FROM person WHERE portrait_media_id = m.id)",
        [media],
    )?;
    Ok(())
}

/// Snímek `new` vznikl spojením ze snímku `id` druhého rodokmenu: převezme, že patří jen k zápisu.
pub(crate) fn copy_mark(
    conn: &Connection,
    new: i64,
    other: &Connection,
    id: i64,
) -> Result<(), StoreError> {
    let from_file: Option<bool> = other
        .query_row(
            "SELECT from_file FROM citation_upload WHERE media_id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    match from_file {
        Some(from_file) => mark(conn, new, from_file),
        None => Ok(()),
    }
}

/// Soubor vložený i jinde než u pramene je běžná fotka a sám se už nesmaže.
pub(crate) fn unmark(conn: &Connection, media: i64) -> Result<(), StoreError> {
    conn.execute("DELETE FROM citation_upload WHERE media_id = ?1", [media])?;
    Ok(())
}

/// Snímky vložené u pramene, které teď nějaký zápis používá.
pub(crate) fn cited(conn: &Connection) -> Result<Vec<i64>, StoreError> {
    let ids = conn
        .prepare_cached(
            "SELECT media_id FROM citation_upload u
             WHERE EXISTS (SELECT 1 FROM citation_image WHERE media_id = u.media_id)
                OR EXISTS (SELECT 1 FROM citation WHERE media_id = u.media_id)",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(ids)
}

/// Konec úpravy: smaže snímky z `before`, které už nic nepoužívá. Snímek přiřazený osobě
/// nebo použitý jako portrét je dál běžná fotka a sám se už nesmaže.
pub(crate) fn drop_abandoned(conn: &Connection, before: &[i64]) -> Result<(), StoreError> {
    conn.prepare_cached(
        "DELETE FROM citation_upload
         WHERE EXISTS (SELECT 1 FROM media_link l WHERE l.media_id = citation_upload.media_id)
            OR EXISTS (SELECT 1 FROM person p WHERE p.portrait_media_id = citation_upload.media_id)",
    )?
    .execute([])?;
    let mut delete = conn.prepare_cached(&delete_sql("m.id = ?1"))?;
    for id in before {
        delete.execute([id])?;
    }
    Ok(())
}

/// Smazání nepoužitých snímků vložených u pramene. Snímek, ke kterému uživatel připsal
/// rok nebo komentář, zůstane.
fn delete_sql(which: &str) -> String {
    format!(
        "DELETE FROM media WHERE id IN (
             SELECT m.id FROM media m JOIN citation_upload u ON u.media_id = m.id
             WHERE {which} AND m.year = '' AND m.comment = '' AND {UNUSED})"
    )
}

/// Snímek zbylý po vložení, které se k žádnému zápisu nepřipojilo.
pub(crate) fn is_leftover(conn: &Connection, media: i64) -> Result<bool, StoreError> {
    Ok(conn.query_row(
        &format!(
            "SELECT EXISTS (SELECT 1 FROM media m JOIN citation_upload u ON u.media_id = m.id
             WHERE m.id = ?1 AND m.year = '' AND m.comment = '' AND {UNUSED})"
        ),
        [media],
        |r| r.get(0),
    )?)
}

impl Store {
    /// Smaže snímky, které zůstaly po vložení u pramene bez uložení zápisu. Volá se jen po
    /// otevření rodokmenu: během práce může být snímek v rozepsaném zápisu. Není to krok
    /// historie. Vrátí počet smazaných.
    pub fn discard_pending_uploads(&self) -> Result<usize, StoreError> {
        self.write_aside(|conn| Ok(conn.execute(&delete_sql("1"), [])?))
    }
}
