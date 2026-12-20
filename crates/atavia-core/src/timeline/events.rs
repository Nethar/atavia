//! Vlastní historické události časové osy uložené v rodokmenu (meta `timeline_events`).
//!
//! Události „jen pro tento rodokmen“ se ukládají do souboru rodokmenu jako text JSON, který
//! jádro nečte (tvar určuje okno časové osy). Ostatní vlastní události si pamatuje počítač.
//! Starší verze programu tento údaj neznají a nevadí jim.

use crate::store::{Store, StoreError};

const KEY: &str = "timeline_events";

impl Store {
    /// Události časové osy uložené v rodokmenu (JSON), prázdný text, když žádné nejsou.
    pub fn timeline_events(&self) -> Result<String, StoreError> {
        Ok(self.meta(KEY)?.unwrap_or_default())
    }

    /// Uloží události časové osy do rodokmenu jako jeden krok, který jde vrátit.
    pub fn set_timeline_events(&mut self, json: &str) -> Result<(), StoreError> {
        let json = json.trim();
        if self.timeline_events()? == json {
            return Ok(());
        }
        self.edit(&tr!("history.timeline_events"), |conn| {
            if json.is_empty() || json == "[]" {
                conn.execute("DELETE FROM meta WHERE key = ?1", [KEY])?;
            } else {
                conn.execute(
                    "INSERT INTO meta (key, value) VALUES (?1, ?2) \
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    [KEY, json],
                )?;
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_are_saved_and_undoable() {
        let mut store = Store::in_memory().unwrap();
        assert_eq!(store.timeline_events().unwrap(), "");
        let json = r##"[{"id":"c1","from":"1866","to":"","name":"Požár obce","color":"#0f766e"}]"##;
        store.set_timeline_events(json).unwrap();
        assert_eq!(store.timeline_events().unwrap(), json);
        store.undo().unwrap();
        assert_eq!(store.timeline_events().unwrap(), "");
        store.redo().unwrap();
        assert_eq!(store.timeline_events().unwrap(), json);
        // prázdný seznam údaj smaže
        store.set_timeline_events("[]").unwrap();
        assert_eq!(store.timeline_events().unwrap(), "");
    }
}
