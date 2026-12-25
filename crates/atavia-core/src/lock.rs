//! Zámek rodokmenu proti nechtěným změnám (Údaje o rodokmenu › Zamknout rodokmen).
//!
//! Zamčený rodokmen se otevře jen k prohlížení, dokud ho uživatel neodemkne; odemčení platí
//! do zavření. Není to šifrování: data v souboru zůstávají čitelná (na to je heslo
//! rodokmenu, `safety.rs`) a kopii bez zámku si může uložit každý, kdo soubor otevře.
//!
//! Zámek je jen údaj v tabulce `meta`, takže verze schématu se nemění. Starší verze programu
//! ho neznají: soubor otevřou a dovolí upravovat, zámek v něm ale zůstane.

use std::path::Path;

use rusqlite::OpenFlags;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::store::{Store, StoreError};

/// Klíč v tabulce `meta`; hodnota je `LockData` jako JSON.
pub(crate) const META_KEY: &str = "tree_lock";

/// Opakování otisku hesla (zdrží zkoušení hesel, je-li stejné použité i jinde).
const ROUNDS: u32 = 100_000;

#[derive(Default, Serialize, Deserialize)]
struct LockData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    password: Option<PasswordHash>,
}

#[derive(Serialize, Deserialize)]
struct PasswordHash {
    salt: String,
    rounds: u32,
    hash: String,
}

/// Stav zámku pro okno programu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct LockState {
    /// Rodokmen má zámek (i když je teď do zavření odemčený).
    pub on: bool,
    /// Právě jde jen prohlížet.
    pub locked: bool,
    /// Odemyká se heslem.
    pub password: bool,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hash(password: &str, salt: &str, rounds: u32) -> String {
    let mut digest = Sha256::digest(format!("{salt}{password}").as_bytes());
    for _ in 1..rounds {
        let mut next = Sha256::new();
        next.update(digest);
        next.update(salt.as_bytes());
        digest = next.finalize();
    }
    hex(&digest)
}

impl Store {
    /// Po otevření souboru: zamčený rodokmen jde jen prohlížet.
    pub(crate) fn apply_lock(&mut self) -> Result<(), StoreError> {
        let locked = !self.read_only && self.lock_data()?.is_some();
        self.set_locked_now(locked)
    }

    fn set_locked_now(&mut self, locked: bool) -> Result<(), StoreError> {
        // zastaví i zápisy, které nejdou přes `edit`
        if !self.read_only {
            self.conn.pragma_update(None, "query_only", locked)?;
        }
        self.locked = locked;
        if !locked && !self.read_only {
            self.settle_outside();
        }
        Ok(())
    }

    fn lock_data(&self) -> Result<Option<LockData>, StoreError> {
        // nečitelný údaj (z novější verze) je pořád zámek, jen bez známého hesla
        Ok(self
            .meta(META_KEY)?
            .filter(|v| !v.is_empty())
            .map(|v| serde_json::from_str(&v).unwrap_or_default()))
    }

    pub fn lock_state(&self) -> Result<LockState, StoreError> {
        let data = self.lock_data()?;
        Ok(LockState {
            on: data.is_some(),
            locked: self.locked,
            password: data.is_some_and(|d| d.password.is_some()),
        })
    }

    /// Je rodokmen zamčený (a neodemčený)? Úpravy pak končí chybou `Locked`.
    pub fn is_tree_locked(&self) -> bool {
        self.locked
    }

    /// Smí se do rodokmenu zapisovat? Jinak chyba s vysvětlením proč.
    pub fn ensure_writable(&self) -> Result<(), StoreError> {
        if self.locked {
            Err(StoreError::Locked)
        } else if self.read_only {
            Err(StoreError::ReadOnly)
        } else {
            Ok(())
        }
    }

    /// Zamkne rodokmen, volitelně s heslem. Není to krok historie: Zpět zámek neodemyká.
    pub fn lock(&mut self, password: Option<&str>) -> Result<(), StoreError> {
        self.ensure_writable()?;
        let password = match password.filter(|p| !p.is_empty()) {
            Some(p) => {
                let salt: String =
                    self.conn
                        .query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
                Some(PasswordHash {
                    hash: hash(p, &salt, ROUNDS),
                    rounds: ROUNDS,
                    salt,
                })
            }
            None => None,
        };
        let data = serde_json::to_string(&LockData { password })
            .map_err(|e| StoreError::Invalid(e.to_string()))?;
        self.set_meta(META_KEY, &data)?;
        // ať se stav zámku dostane i do příští zálohy
        self.change_count += 1;
        self.set_locked_now(true)
    }

    /// Odemkne rodokmen do zavření; zámek v souboru zůstane.
    pub fn unlock(&mut self, password: Option<&str>) -> Result<(), StoreError> {
        if !self.locked {
            return Ok(());
        }
        if let Some(p) = self.lock_data()?.and_then(|d| d.password)
            && hash(password.unwrap_or_default(), &p.salt, p.rounds) != p.hash
        {
            return Err(StoreError::WrongPassword);
        }
        self.set_locked_now(false)
    }

    /// Znovu zamkne rodokmen odemčený do zavření.
    pub fn relock(&mut self) -> Result<(), StoreError> {
        self.apply_lock()
    }

    /// Vypne zámek natrvalo. Zamčený rodokmen se nejdřív odemkne (heslem, má-li ho zámek).
    pub fn remove_lock(&mut self, password: Option<&str>) -> Result<(), StoreError> {
        self.unlock(password)?;
        self.drop_lock()
    }

    /// Zruší zámek bez hesla: jen pro novou kopii rodokmenu (zapomenuté heslo zámku).
    pub fn drop_lock(&mut self) -> Result<(), StoreError> {
        self.set_locked_now(false)?;
        self.ensure_writable()?;
        self.write_aside(|conn| {
            conn.execute("DELETE FROM meta WHERE key = ?1", [META_KEY])?;
            Ok(())
        })?;
        self.change_count += 1;
        Ok(())
    }

    /// Převezme odemčení z jiného otevření téhož rodokmenu (po „Uložit jako“ se
    /// pracuje dál s novým souborem a odemčený rodokmen zůstane odemčený).
    pub fn keep_unlocked_from(&mut self, other: &Store) -> Result<(), StoreError> {
        if self.locked && !other.locked && !other.read_only {
            self.set_locked_now(false)?;
        }
        Ok(())
    }
}

/// Má soubor zámek? Jen nahlédne; u zašifrovaného nebo nečitelného souboru `false`.
pub fn file_has_lock(path: &Path) -> bool {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    rusqlite::Connection::open_with_flags(path, flags)
        .and_then(|c| {
            c.query_row(
                "SELECT count(*) > 0 FROM meta WHERE key = ?1 AND value <> ''",
                [META_KEY],
                |r| r.get(0),
            )
        })
        .unwrap_or(false)
}
