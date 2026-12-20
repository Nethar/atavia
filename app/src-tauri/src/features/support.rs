//! Podpořte Atavii: údaje pro dobrovolný příspěvek (QR platba).

use atavia_core::support::{self, Currency, Payment};

/// Platba na účet autora v korunách nebo eurech s volitelnou částkou.
#[tauri::command]
pub fn support_payment(currency: Currency, amount: Option<u32>) -> Option<Payment> {
    support::payment(currency, amount)
}

// ── Využití programu pro okno Podpořte Atavii ──
//
// Pár čísel za celý program (ne za rodokmen) v souboru `usage.json` v datové složce
// programu: odtud přežijí aktualizace i zavření rodokmenu. Zůstávají jen v počítači.

use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::Manager;

const USAGE_FILE: &str = "usage.json";
/// Nejčastěji se při úpravách zapisuje na disk jednou za tuto dobu.
const SAVE_EVERY: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Usage {
    /// První spuštění (ms od 1. 1. 1970); 0 = ještě neznámé.
    pub first_run: i64,
    /// Minuty aktivní práce v programu.
    pub minutes: u64,
    /// Počet vytvořených osob od zavedení počítadla.
    pub persons: u64,
    /// Počet úprav rodokmenu od zavedení počítadla.
    pub edits: u64,
}

struct UsageState {
    usage: Option<Usage>,
    saved: Option<Instant>,
}

static USAGE: Mutex<UsageState> = Mutex::new(UsageState {
    usage: None,
    saved: None,
});

fn usage_path() -> Option<std::path::PathBuf> {
    let app = crate::APP.get()?;
    app.path().app_data_dir().ok().map(|d| d.join(USAGE_FILE))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn save(path: &std::path::Path, usage: &Usage) {
    // zápis přes dočasný soubor, aby přerušení nepoškodilo čísla
    let Ok(text) = serde_json::to_string(usage) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

/// Změní čísla a podle potřeby je uloží (`force` = hned).
fn with_usage<T>(force: bool, f: impl FnOnce(&mut Usage) -> T) -> Option<T> {
    let path = usage_path()?;
    let mut st = USAGE.lock().ok()?;
    if st.usage.is_none() {
        let loaded = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<Usage>(&t).ok())
            .unwrap_or_default();
        st.usage = Some(loaded);
    }
    let out = f(st.usage.as_mut()?);
    if force || st.saved.is_none_or(|t| t.elapsed() >= SAVE_EVERY) {
        save(&path, st.usage.as_ref()?);
        st.saved = Some(Instant::now());
    }
    Some(out)
}

/// Po úpravě rodokmenu (z `mutate`): přičte úpravu a nově vytvořené osoby.
pub(crate) fn usage_edit(people_before: Option<i64>, people_after: Option<i64>) {
    if std::env::var_os("ATAVIA_E2E").is_some() {
        return;
    }
    let added = match (people_before, people_after) {
        (Some(a), Some(b)) if b > a => (b - a) as u64,
        _ => 0,
    };
    with_usage(false, |u| {
        u.edits += 1;
        u.persons += added;
    });
}

/// Uplynula minuta aktivní práce (volá rozhraní, když je okno vpředu a uživatel pracuje).
#[tauri::command]
pub fn support_usage_tick() {
    with_usage(false, |u| u.minutes += 1);
}

/// Čísla pro okno Podpořte Atavii. `first_run_hint` je datum prvního spuštění
/// z dřívějšího uložení v rozhraní; použije se, dokud soubor žádné nemá.
#[tauri::command]
pub fn support_usage(first_run_hint: Option<i64>) -> Option<Usage> {
    with_usage(true, |u| {
        if u.first_run <= 0 {
            u.first_run = first_run_hint.filter(|v| *v > 0).unwrap_or_else(now_ms);
        }
        u.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_roundtrip_and_missing_fields() {
        let u: Usage = serde_json::from_str(r#"{"firstRun":5,"minutes":7}"#).unwrap();
        assert_eq!((u.first_run, u.minutes, u.persons, u.edits), (5, 7, 0, 0));
        let dir = std::env::temp_dir().join(format!("atavia-usage-{}", std::process::id()));
        let file = dir.join("usage.json");
        save(&file, &u);
        let back: Usage = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(back.minutes, 7);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
