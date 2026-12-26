//! Čísla osob, událostí, knih a snímků se po smazání znovu nepoužijí. Zapisují se do GEDCOM a soubor
//! se změnami podle nich pozná, čeho se týká, takže nesmí mířit na později založený záznam.
//!
//! SQLite by číslo posledního smazaného řádku přidělilo znovu, proto si nejvyšší použité číslo
//! pamatuje `used_number`. Tabulka nemá primární klíč schválně: Zpět a Znovu ji pak nesledují
//! a číslo zůstane obsazené.

use rusqlite::Connection;

use crate::store::StoreError;

/// Číslo nové události ve `VALUES` příkazu `INSERT`.
pub(crate) const NEW_EVENT: &str = "(SELECT max(last, (SELECT ifnull(max(id), 0) FROM event)) + 1 FROM used_number WHERE kind = 'event')";
/// Číslo nové osoby.
pub(crate) const NEW_PERSON: &str = "(SELECT max(last, (SELECT ifnull(max(id), 0) FROM person)) + 1 FROM used_number WHERE kind = 'person')";
/// Číslo nové knihy.
pub(crate) const NEW_SOURCE: &str = "(SELECT max(last, (SELECT ifnull(max(id), 0) FROM source)) + 1 FROM used_number WHERE kind = 'source')";
/// Číslo nové fotky nebo souboru.
pub(crate) const NEW_MEDIA: &str = "(SELECT max(last, (SELECT ifnull(max(id), 0) FROM media)) + 1 FROM used_number WHERE kind = 'media')";

const TABLES: [&str; 4] = ["person", "event", "source", "media"];

/// Starší verze tabulku nečtou. Zapisuje se, jen když něco chybí, aby šel otevřít i rodokmen
/// jen pro čtení.
pub(crate) fn ensure_schema(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS used_number (kind TEXT NOT NULL, last INTEGER NOT NULL)",
    )?;
    for table in TABLES {
        let known: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM used_number WHERE kind = ?1)",
            [table],
            |r| r.get(0),
        )?;
        if !known {
            conn.execute(
                "INSERT INTO used_number (kind, last) VALUES (?1, 0)",
                [table],
            )?;
        }
    }
    Ok(())
}

/// Poznamená použitá čísla; volá se před úpravou i po ní, takže zachytí každý záznam dřív,
/// než ho může jiná úprava nebo Zpět smazat.
pub(crate) fn remember(conn: &Connection) -> Result<(), StoreError> {
    for table in TABLES {
        conn.prepare_cached(&format!(
            "UPDATE used_number SET last = (SELECT max(id) FROM {table})
                 WHERE kind = '{table}' AND last < (SELECT max(id) FROM {table})"
        ))?
        .execute([])?;
    }
    Ok(())
}
