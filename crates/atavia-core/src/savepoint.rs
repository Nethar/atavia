//! Zápis do rodokmenu jako jeden celek, který se buď uloží celý, nebo vůbec.
//!
//! Uložit se nemusí podařit ani hotový zápis: soubor drží záloha nebo jiný program, disk je
//! plný. SQLite pak nechá celek otevřený, další úpravy by se staly jeho součástí a do souboru
//! by se nedostaly, i když by se tvářily jako uložené. Neuložený celek se proto vždy zruší.

use rusqlite::Connection;

use crate::store::StoreError;

/// Rozdělaný celek; končí `commit`, nebo `rollback`.
#[must_use]
pub(crate) struct Savepoint<'a> {
    conn: &'a Connection,
    name: &'static str,
    /// Není uvnitř jiného celku, takže jeho uzavření zapisuje do souboru.
    outermost: bool,
}

impl<'a> Savepoint<'a> {
    pub(crate) fn begin(conn: &'a Connection, name: &'static str) -> Result<Self, StoreError> {
        let outermost = conn.is_autocommit();
        conn.execute_batch(&format!("SAVEPOINT {name}"))?;
        Ok(Self {
            conn,
            name,
            outermost,
        })
    }

    /// Uloží celek. Když to nejde, zruší ho a vrátí chybu.
    pub(crate) fn commit(self) -> Result<(), StoreError> {
        match self.conn.execute_batch(&format!("RELEASE {}", self.name)) {
            Ok(()) => Ok(()),
            Err(e) => {
                self.rollback();
                Err(e.into())
            }
        }
    }

    /// Zruší celek i s jeho změnami.
    pub(crate) fn rollback(self) {
        // Některé chyby (plný disk) zruší celek samy, pak už není co rušit.
        if self.conn.is_autocommit() {
            return;
        }
        let name = self.name;
        let sql = if self.outermost {
            // samotné RELEASE by znovu zapisovalo a u zamčeného souboru zase selhalo
            "ROLLBACK".to_string()
        } else {
            format!("ROLLBACK TO {name}; RELEASE {name}")
        };
        self.conn.execute_batch(&sql).ok();
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use rusqlite::Connection;

    use crate::model::{Name, NameKind};
    use crate::store::Store;
    use crate::{PersonData, StoreError};

    fn file(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("atavia-savepoint-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d.join("rodokmen.atavia")
    }

    fn person(given: &str) -> PersonData {
        PersonData {
            names: vec![Name {
                given: given.into(),
                kind: NameKind::Primary,
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    /// Po dobu `f` čte soubor jiné spojení (záloha, jiný program), takže do něj nejde zapsat.
    fn while_read<T>(path: &std::path::Path, f: impl FnOnce() -> T) -> T {
        let reader = Connection::open(path).unwrap();
        reader
            .execute_batch("BEGIN; SELECT count(*) FROM meta")
            .unwrap();
        let result = f();
        reader.execute_batch("COMMIT").unwrap();
        result
    }

    /// Kolik osob je opravdu v souboru.
    fn saved(path: &std::path::Path) -> i64 {
        Connection::open(path)
            .unwrap()
            .query_row("SELECT count(*) FROM person", [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn edits_after_a_blocked_edit_are_saved() {
        let path = file("edit");
        let mut s = Store::open(&path).unwrap();
        s.conn.busy_timeout(Duration::ZERO).unwrap();
        let blocked = while_read(&path, || s.create_person(&person("Jan")));
        assert!(matches!(blocked, Err(StoreError::Sqlite(_))));
        assert!(s.conn.is_autocommit());
        assert_eq!(s.person_count().unwrap(), 0);
        s.create_person(&person("Eva")).unwrap();
        assert_eq!(saved(&path), 1);
        // zablokované Zpět zůstane v historii a jde zopakovat
        assert!(while_read(&path, || s.undo()).is_err());
        assert_eq!(saved(&path), 1);
        assert!(s.undo().unwrap().is_some());
        assert_eq!(saved(&path), 0);
        // cizí klíče po nepovedeném Zpět dál platí
        let keys: bool = s
            .conn
            .pragma_query_value(None, "foreign_keys", |r| r.get(0))
            .unwrap();
        assert!(keys);
    }

    #[test]
    fn edits_after_a_blocked_side_write_are_saved() {
        let path = file("aside");
        let mut s = Store::open(&path).unwrap();
        s.conn.busy_timeout(Duration::ZERO).unwrap();
        assert!(while_read(&path, || s.set_meta("name", "Vzor")).is_err());
        assert!(s.conn.is_autocommit());
        s.create_person(&person("Jan")).unwrap();
        assert_eq!(saved(&path), 1);
    }

    #[test]
    fn last_person_is_remembered_without_waiting() {
        let path = file("last");
        let s = Store::open(&path).unwrap();
        let started = std::time::Instant::now();
        assert!(!while_read(&path, || s.remember_last_person(7)).unwrap());
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(s.remember_last_person(7).unwrap());
        assert_eq!(s.meta("active_person").unwrap().as_deref(), Some("7"));
        // táž osoba znovu soubor nemění
        let before = std::fs::read(&path).unwrap();
        assert!(s.remember_last_person(7).unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }
}
