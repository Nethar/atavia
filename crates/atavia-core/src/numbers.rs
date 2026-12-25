//! Čísla osob, událostí a knih se po smazání znovu nepoužijí. Zapisují se do GEDCOM a soubor
//! se změnami podle nich pozná, čeho se týká, takže nesmí mířit na později založený záznam.
//!
//! SQLite by číslo posledního smazaného řádku přidělilo znovu. Nejvyšší smazané číslo si proto
//! pamatuje `used_number`, kterou plní spoušť. Tabulka nemá primární klíč schválně: Zpět
//! a Znovu ji pak nesledují a číslo zůstane obsazené.

use rusqlite::Connection;

use crate::store::StoreError;

/// Číslo nové události ve `VALUES` příkazu `INSERT`.
pub(crate) const NEW_EVENT: &str = "(SELECT max(last, (SELECT ifnull(max(id), 0) FROM event)) + 1 FROM used_number WHERE kind = 'event')";
/// Číslo nové osoby.
pub(crate) const NEW_PERSON: &str = "(SELECT max(last, (SELECT ifnull(max(id), 0) FROM person)) + 1 FROM used_number WHERE kind = 'person')";
/// Číslo nové knihy.
pub(crate) const NEW_SOURCE: &str = "(SELECT max(last, (SELECT ifnull(max(id), 0) FROM source)) + 1 FROM used_number WHERE kind = 'source')";

/// Starší verze tabulku nečtou, spoušť ale plní i při mazání v nich.
pub(crate) fn ensure_schema(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS used_number (kind TEXT NOT NULL, last INTEGER NOT NULL)",
    )?;
    for table in ["person", "event", "source"] {
        conn.execute_batch(&format!(
            "INSERT INTO used_number (kind, last) SELECT '{table}', 0
                 WHERE NOT EXISTS (SELECT 1 FROM used_number WHERE kind = '{table}');
             CREATE TRIGGER IF NOT EXISTS used_number_{table} AFTER DELETE ON {table} BEGIN
                 UPDATE used_number SET last = OLD.id WHERE kind = '{table}' AND last < OLD.id;
             END;"
        ))?;
    }
    Ok(())
}
