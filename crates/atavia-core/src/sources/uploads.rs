//! Úklid snímků vložených přímo u pramene (výřezy z matrik). Tabulka `citation_upload`
//! si je pamatuje. Když takový snímek přestane používat poslední zápis (odebrání od
//! zápisu, smazání zápisu, události, osoby nebo pramene), smaže se v témže kroku, takže
//! ho Zpět vrátí. Snímek, který se k zápisu vůbec nepřipojil (okno zavřené bez uložení),
//! se smaže při dalším otevření rodokmenu. Fotky a soubory vložené jinde se samy nemažou.

use rusqlite::{Connection, OptionalExtension, params};

use crate::store::{Store, StoreError};

/// Médium `m` nemá žádná osoba, portrét ani zápis u pramene.
const UNUSED: &str = "NOT EXISTS (SELECT 1 FROM media_link WHERE media_id = m.id)
    AND NOT EXISTS (SELECT 1 FROM person WHERE portrait_media_id = m.id)
    AND NOT EXISTS (SELECT 1 FROM citation_image WHERE media_id = m.id)
    AND NOT EXISTS (SELECT 1 FROM citation WHERE media_id = m.id)";

pub(crate) fn ensure_schema(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS citation_upload (
             media_id INTEGER PRIMARY KEY REFERENCES media(id) ON DELETE CASCADE
         )",
    )?;
    Ok(())
}

/// Zapamatuje si, že snímek vznikl vložením u pramene.
pub(super) fn mark(conn: &Connection, media: i64) -> Result<(), StoreError> {
    conn.execute(
        "INSERT OR IGNORE INTO citation_upload (media_id) VALUES (?1)",
        [media],
    )?;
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

/// Nepoužitý dokument se stejným obsahem.
pub(super) fn unused_copy(
    conn: &Connection,
    file_type: &str,
    data: &[u8],
) -> Result<Option<i64>, StoreError> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT id FROM media m
                 WHERE kind = 'document' AND file_type = ?1 AND length(data) = ?2
                   AND year = '' AND comment = '' AND {UNUSED} AND data = ?3
                 ORDER BY id LIMIT 1"
            ),
            params![file_type, data.len() as i64, data],
            |r| r.get(0),
        )
        .optional()?)
}

impl Store {
    /// Smaže snímky, které zůstaly po vložení u pramene bez uložení zápisu. Volá se jen po
    /// otevření rodokmenu: během práce může být snímek v rozepsaném zápisu. Není to krok
    /// historie. Vrátí počet smazaných.
    pub fn discard_pending_uploads(&self) -> Result<usize, StoreError> {
        Ok(self.conn.execute(&delete_sql("1"), [])?)
    }
}
