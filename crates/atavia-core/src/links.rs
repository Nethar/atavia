//! Kontrola, že údaje v souboru na sebe správně odkazují.
//!
//! Program sám takové chyby nedovolí (cizí klíče), jiný program zapisující přímo do souboru
//! ano: ve výchozím nastavení SQLite cizí klíče nehlídá.

use rusqlite::Connection;
use serde::Serialize;

use crate::store::{Store, StoreError};

/// Druh chyby a kolikrát v souboru je.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BrokenLink {
    /// Tabulka s vadným záznamem.
    pub table: String,
    /// Tabulka, na kterou odkaz míří; prázdná u události bez osoby i rodiny.
    pub target: String,
    pub count: usize,
    /// Čísla prvních vadných záznamů.
    pub rows: Vec<i64>,
}

/// Kolik čísel záznamů se u každého druhu chyby uvede.
const ROWS_SHOWN: usize = 10;

pub(crate) fn broken(conn: &Connection) -> Result<Vec<BrokenLink>, StoreError> {
    let mut out: Vec<BrokenLink> = Vec::new();
    let mut add = |table: String, target: String, row: Option<i64>| {
        let at = out
            .iter()
            .position(|b| b.table == table && b.target == target)
            .unwrap_or_else(|| {
                out.push(BrokenLink {
                    table,
                    target,
                    count: 0,
                    rows: Vec::new(),
                });
                out.len() - 1
            });
        out[at].count += 1;
        if let Some(row) = row.filter(|_| out[at].rows.len() < ROWS_SHOWN) {
            out[at].rows.push(row);
        }
    };
    let mut stmt = conn.prepare("PRAGMA main.foreign_key_check")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        add(r.get(0)?, r.get(2)?, r.get(1)?);
    }
    // událost, která nepatří žádné osobě ani rodině, by se nikde neukázala
    let mut stmt =
        conn.prepare("SELECT id FROM event WHERE person_id IS NULL AND family_id IS NULL")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        add("event".into(), String::new(), Some(r.get(0)?));
    }
    Ok(out)
}

/// Jen v ladicím sestavení (testy, vývoj): krok, po kterém je vadných odkazů víc než před ním,
/// skončí chybou a vrátí se. Chyba programu se tak najde dřív, než se dostane k uživatelům.
#[cfg(debug_assertions)]
pub(crate) fn assert_kept(
    conn: &Connection,
    before: &[BrokenLink],
    step: &str,
) -> Result<(), StoreError> {
    let count = |list: &[BrokenLink]| list.iter().map(|b| b.count).sum::<usize>();
    let after = broken(conn)?;
    if count(&after) > count(before) {
        return Err(StoreError::Invalid(format!(
            "Krok „{step}“ rozbil odkazy v rodokmenu: {after:?}"
        )));
    }
    Ok(())
}

impl Store {
    /// Vadné odkazy v rodokmenu; v pořádku je prázdný seznam.
    pub fn broken_links(&self) -> Result<Vec<BrokenLink>, StoreError> {
        broken(&self.conn)
    }
}
