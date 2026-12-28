//! Otevírání spojení s databází. Celé jádro otevírá spojení odtud, ne přímo přes `rusqlite`.
//!
//! SQLite se při prvním otevření jednou připraví. SQLCipher ale svou funkci `sqlcipher_export`
//! zapíše až na úplném konci přípravy, kdy už jiné vlákno může spojení otevřít. Takové spojení
//! by ji neznalo a uložení zaheslovaného rodokmenu by skončilo chybou „no such function“. První
//! otevření proto proběhne samo a ostatní vlákna na něj počkají.

use std::path::Path;
use std::sync::Once;

use rusqlite::{Connection, OpenFlags, Result};

fn ready() {
    static READY: Once = Once::new();
    // kdyby se otevření nepovedlo, ohlásí to až skutečné spojení
    READY.call_once(|| drop(Connection::open_in_memory()));
}

pub fn open(path: impl AsRef<Path>) -> Result<Connection> {
    ready();
    Connection::open(path)
}

pub fn open_with_flags(path: impl AsRef<Path>, flags: OpenFlags) -> Result<Connection> {
    ready();
    Connection::open_with_flags(path, flags)
}

pub fn open_in_memory() -> Result<Connection> {
    ready();
    Connection::open_in_memory()
}
