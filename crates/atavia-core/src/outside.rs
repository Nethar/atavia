//! Pozná, že do souboru rodokmenu zapisoval jiný program než Atavia.
//!
//! SQLite vede v hlavičce souboru počítadlo, které zvedne každý zápis. Atavia si s každou
//! úpravou poznamená (do tabulky `meta`), kolik má po ní ukazovat, a číslo posledního záznamu
//! deníku změn. Když po dalším otevření počítadlo nesedí, měnil soubor někdo jiný; uloží se
//! k tomu datum. Přibyl-li mezitím záznam v deníku, byla to starší verze Atavie, která si
//! počítadlo nepoznamenává.
//!
//! Je to jen vodítko při hledání příčiny chyby, na ničem nezávisí otevření ani ukládání.
//! Proti úmyslnému zásahu to neochrání. Zaheslovaný soubor má hlavičku zašifrovanou
//! a nesleduje se.

use rusqlite::{Connection, OptionalExtension, ffi};
use serde::{Deserialize, Serialize};

use crate::store::{Store, StoreError};

/// Klíč v `meta`: počítadlo a poslední záznam deníku po posledním zápisu Atavie („120 35“).
pub(crate) const STAMP_KEY: &str = "write_stamp";
/// Klíč v `meta`: zjištěné zápisy jiných programů (JSON).
pub(crate) const FOUND_KEY: &str = "outside_changes";

/// Kolik posledních zjištění se drží.
const KEEP: usize = 10;

/// Zjištěný zápis jiného programu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutsideChange {
    /// Kdy ho Atavia zjistila (UTC, ISO 8601).
    pub at: String,
    /// Verze SQLite, která do souboru zapisovala („3.45.1“).
    pub sqlite: String,
}

/// Údaje z hlavičky souboru.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Header {
    counter: u32,
    /// Verze SQLite posledního zápisu (3045001 = 3.45.1).
    writer: i32,
}

/// Hlavička otevřeného souboru; `None` u rodokmenu v paměti a zašifrovaného souboru.
///
/// Čte se přes soubor, který už drží SQLite. Otevřít ho zvlášť nejde: na Macu a Linuxu by
/// zavření druhého otevření zrušilo zámky, kterými SQLite chrání zápis.
fn header(conn: &Connection) -> Option<Header> {
    let mut buf = [0u8; 100];
    // SAFETY: ukazatel na soubor platí po dobu spojení, které je vypůjčené; `xRead` jen čte
    // do vlastního pole dané délky.
    let read = unsafe {
        let mut file: *mut ffi::sqlite3_file = std::ptr::null_mut();
        let rc = ffi::sqlite3_file_control(
            conn.handle(),
            c"main".as_ptr(),
            ffi::SQLITE_FCNTL_FILE_POINTER,
            (&raw mut file).cast(),
        );
        if rc != ffi::SQLITE_OK || file.is_null() {
            return None;
        }
        let read = (*file).pMethods.as_ref()?.xRead?;
        read(file, buf.as_mut_ptr().cast(), buf.len() as i32, 0)
    };
    if read != ffi::SQLITE_OK || !buf.starts_with(b"SQLite format 3\0") {
        return None;
    }
    let number = |at: usize| u32::from_be_bytes([buf[at], buf[at + 1], buf[at + 2], buf[at + 3]]);
    Some(Header {
        counter: number(24),
        writer: number(96) as i32,
    })
}

fn meta(conn: &Connection, key: &str) -> Result<Option<String>, StoreError> {
    Ok(conn
        .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
        .optional()?)
}

fn set(conn: &Connection, key: &str, value: &str) -> Result<(), StoreError> {
    conn.prepare_cached(
        "INSERT INTO meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )?
    .execute([key, value])?;
    Ok(())
}

/// Číslo posledního záznamu deníku změn.
fn last_log(conn: &Connection) -> i64 {
    conn.query_row("SELECT coalesce(max(id), 0) FROM change_log", [], |r| {
        r.get(0)
    })
    .unwrap_or_default()
}

fn stamp_value(conn: &Connection, counter: u32) -> String {
    format!("{counter} {}", last_log(conn))
}

/// Zapisoval od poslední poznámky jiný program? Volá se dřív, než Atavia sama něco zapíše.
pub(crate) fn detect(conn: &Connection) -> Option<OutsideChange> {
    let stamp = meta(conn, STAMP_KEY).ok()??;
    let (counter, logged) = stamp.split_once(' ')?;
    let header = header(conn)?;
    if header.counter == counter.parse::<u32>().ok()? || last_log(conn) > logged.parse().ok()? {
        return None;
    }
    let v = header.writer;
    Some(OutsideChange {
        at: crate::edit::now_iso(),
        sqlite: format!("{}.{}.{}", v / 1_000_000, v / 1000 % 1000, v % 1000),
    })
}

/// Poznamená, kolik bude počítadlo ukazovat po uzavření právě rozdělané transakce.
/// Volá se uvnitř ní, po všech zápisech. Chyba nevadí, zápis nezastaví.
pub(crate) fn stamp(conn: &Connection) {
    if let Some(h) = header(conn) {
        set(
            conn,
            STAMP_KEY,
            &stamp_value(conn, h.counter.wrapping_add(1)),
        )
        .ok();
    }
}

/// Po otevření: uloží zjištěný zápis jiného programu a poznámku, pokud nesedí.
/// Sedí-li, do souboru se nezapíše nic; ani když v něm ještě není (doplní ji první zápis),
/// aby pouhé otevření kopie nebo zálohy soubor neměnilo.
pub(crate) fn settle(conn: &Connection, found: Option<&OutsideChange>) -> Result<(), StoreError> {
    let Some(h) = header(conn) else {
        return Ok(());
    };
    if found.is_none() && meta(conn, STAMP_KEY)?.is_none_or(|s| s == stamp_value(conn, h.counter)) {
        return Ok(());
    }
    let tx = conn.unchecked_transaction()?;
    if let Some(found) = found {
        let mut list = changes(&tx)?;
        list.push(found.clone());
        let from = list.len().saturating_sub(KEEP);
        let json =
            serde_json::to_string(&list[from..]).map_err(|e| StoreError::Invalid(e.to_string()))?;
        set(&tx, FOUND_KEY, &json)?;
    }
    stamp(&tx);
    tx.commit()?;
    Ok(())
}

/// Kopie rodokmenu do jiného souboru má vlastní počítadlo, poznámka v ní proto neplatí.
pub(crate) fn forget(conn: &Connection) -> Result<(), StoreError> {
    conn.execute("DELETE FROM meta WHERE key = ?1", [STAMP_KEY])?;
    Ok(())
}

/// Zápisy jiných programů uložené v souboru, od nejstaršího.
pub(crate) fn changes(conn: &Connection) -> Result<Vec<OutsideChange>, StoreError> {
    Ok(meta(conn, FOUND_KEY)?
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default())
}

/// Sledování zápisů jiných programů u otevřeného rodokmenu.
#[derive(Default)]
pub(crate) struct Watch {
    /// `PRAGMA data_version`: změní se, když do souboru zapíše jiné spojení.
    version: std::cell::Cell<i64>,
    /// Zjištěno při otevření, ale do souboru se (zatím) nezapisuje: jen pro čtení, zamčený.
    pub(crate) pending: Option<OutsideChange>,
}

fn data_version(conn: &Connection) -> i64 {
    conn.pragma_query_value(None, "data_version", |r| r.get(0))
        .unwrap_or_default()
}

impl Watch {
    pub(crate) fn new(conn: &Connection, pending: Option<OutsideChange>) -> Self {
        Self {
            version: data_version(conn).into(),
            pending,
        }
    }
}

impl Store {
    /// Před zápisem: nezapsal od minula do otevřeného souboru jiný program?
    pub(crate) fn notice_outside(&self) {
        let version = data_version(&self.conn);
        if self.watch.version.replace(version) != version
            && let Some(found) = detect(&self.conn)
        {
            settle(&self.conn, Some(&found)).ok();
        }
    }

    /// Zápis mimo historii úprav, i s poznámkou pro příští otevření.
    pub(crate) fn write_aside<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let conn = &self.conn;
        self.notice_outside();
        conn.execute_batch("SAVEPOINT aside")?;
        let before = conn.total_changes();
        match f(conn) {
            Ok(value) => {
                if conn.total_changes() != before {
                    stamp(conn);
                }
                conn.execute_batch("RELEASE aside")?;
                Ok(value)
            }
            Err(e) => {
                conn.execute_batch("ROLLBACK TO aside; RELEASE aside").ok();
                Err(e)
            }
        }
    }

    /// Po odemčení: co se zjistilo při otevření zamčeného rodokmenu, se teď může zapsat.
    pub(crate) fn settle_outside(&mut self) {
        if let Some(found) = self.watch.pending.take()
            && settle(&self.conn, Some(&found)).is_err()
        {
            self.watch.pending = Some(found);
        }
    }

    /// Kdy se zjistilo, že do souboru zapisoval jiný program, od nejstaršího.
    pub fn outside_changes(&self) -> Result<Vec<OutsideChange>, StoreError> {
        let mut list = changes(&self.conn)?;
        list.extend(self.watch.pending.clone());
        Ok(list)
    }
}
