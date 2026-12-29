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
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};
use tauri::Manager;

const USAGE_FILE: &str = "usage.json";
/// Nejčastěji se při úpravách zapisuje na disk jednou za tuto dobu.
const SAVE_EVERY: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Usage {
    /// První spuštění (ms od 1. 1. 1970); 0 = ještě neznámé.
    pub first_run: i64,
    /// Minuty, po které byl program spuštěný (i na pozadí), viz `Clock`.
    pub minutes: u64,
    /// Zbytek pod celou minutu, aby se krátká spuštění sčítala.
    pub seconds: u64,
    /// Počet vytvořených osob od zavedení počítadla.
    pub persons: u64,
    /// Počet úprav rodokmenu od zavedení počítadla.
    pub edits: u64,
}

struct UsageState {
    usage: Option<Usage>,
    saved: Option<Instant>,
}

impl Usage {
    /// Přičte dobu používání; celé minuty převede do `minutes`.
    fn add_seconds(&mut self, seconds: u64) {
        let total = self.seconds + seconds;
        self.minutes += total / 60;
        self.seconds = total % 60;
    }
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

/// Při ukončení programu uloží čísla, která na zápis ještě čekala.
pub fn on_run_event(_app: &tauri::AppHandle, event: &tauri::RunEvent) {
    if let tauri::RunEvent::Exit = event
        && let Some(path) = usage_path()
        && let Ok(st) = USAGE.lock()
        && let Some(usage) = &st.usage
    {
        save(&path, usage);
    }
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

/// Jak často se přičítá doba používání.
const STEP: Duration = Duration::from_secs(10);
/// Po této době bez kliknutí a psaní se čas přestane počítat (počítač nechaný zapnutý).
const IDLE_LIMIT: u64 = 60 * 60;
/// O kolik smí skutečný čas předběhnout čas běhu, než jde o uspání počítače.
const SLEEP_SLACK: Duration = Duration::from_secs(30);
/// Delší krok už není zpožděný časovač (macOS ho programu na pozadí smí zdržet),
/// ale uspání: na Windows ho čas běhu zahrnuje.
const MAX_STEP: Duration = Duration::from_secs(5 * 60);

/// Měří dobu používání i na pozadí, ale bez uspání počítače a dlouhé nečinnosti.
struct Clock {
    /// Sekundy od poslední práce v programu.
    idle: u64,
}

impl Clock {
    /// Kolik sekund z uplynulého kroku započítat. `running` je čas běhu,
    /// `wall` skutečný čas, `active` = v kroku uživatel klikl nebo psal.
    fn step(&mut self, running: Duration, wall: Duration, active: bool) -> u64 {
        if active {
            self.idle = 0;
        }
        if running > MAX_STEP || wall > running + SLEEP_SLACK {
            // uspání se nezapočítá a po probuzení se čeká na další práci v programu
            if !active {
                self.idle = IDLE_LIMIT;
            }
            return 0;
        }
        let seconds = running.as_secs().min(IDLE_LIMIT - self.idle);
        self.idle += seconds;
        seconds
    }
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
/// Totéž od poslední půlhodinové kontroly nové verze, viz `take_worked`.
static WORKED: AtomicBool = AtomicBool::new(false);

/// Uživatel v programu klikl nebo psal (rozhraní to hlásí jen občas).
#[tauri::command]
pub fn support_active() {
    ACTIVE.store(true, Ordering::Relaxed);
    WORKED.store(true, Ordering::Relaxed);
}

/// Jestli uživatel od minulého dotazu v programu klikl nebo psal (půlhodinová kontrola nové verze).
pub(crate) fn take_worked() -> bool {
    WORKED.swap(false, Ordering::Relaxed)
}

/// Spustí měření doby používání. Běží tady, protože časovače okna na pozadí
/// systém zpomaluje nebo zastaví.
pub fn start() {
    if std::env::var_os("ATAVIA_E2E").is_some() {
        return;
    }
    std::thread::spawn(|| {
        let mut clock = Clock { idle: 0 };
        let (mut running, mut wall) = (Instant::now(), SystemTime::now());
        loop {
            std::thread::sleep(STEP);
            let (r, w) = (Instant::now(), SystemTime::now());
            let seconds = clock.step(
                r - running,
                w.duration_since(wall).unwrap_or_default(),
                ACTIVE.swap(false, Ordering::Relaxed),
            );
            (running, wall) = (r, w);
            if seconds > 0 {
                with_usage(false, |u| u.add_seconds(seconds));
            }
        }
    });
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
        assert_eq!(u.seconds, 0);
        let dir = std::env::temp_dir().join(format!("atavia-usage-{}", std::process::id()));
        let file = dir.join("usage.json");
        save(&file, &u);
        let back: Usage = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(back.minutes, 7);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clock_skips_sleep_and_long_idle() {
        let s = Duration::from_secs;
        let mut c = Clock { idle: 0 };
        // na pozadí se počítá i se zpožděným časovačem, ale jen hodinu
        assert_eq!(c.step(s(10), s(10), false), 10);
        assert_eq!(c.step(s(90), s(90), false), 90);
        let rest: u64 = (0..1000).map(|_| c.step(s(10), s(10), false)).sum();
        assert_eq!(rest, IDLE_LIMIT - 100);
        // práce v programu počítání obnoví
        assert_eq!(c.step(s(10), s(10), true), 10);
        // uspání: macOS a Linux (čas běhu stojí), pak se čeká na práci
        assert_eq!(c.step(s(10), s(30_000), false), 0);
        assert_eq!(c.step(s(10), s(10), false), 0);
        assert_eq!(c.step(s(10), s(10), true), 10);
        // uspání: Windows (čas běhu běží dál)
        assert_eq!(c.step(s(30_000), s(30_000), false), 0);
        assert_eq!(c.step(s(10), s(10), false), 0);
    }

    #[test]
    fn worked_only_after_activity() {
        assert!(!take_worked());
        support_active();
        assert!(take_worked());
        // další půlhodina bez kliknutí a psaní
        assert!(!take_worked());
    }

    #[test]
    fn short_runs_add_up() {
        let mut u = Usage::default();
        for _ in 0..7 {
            u.add_seconds(10);
        }
        assert_eq!((u.minutes, u.seconds), (1, 10));
        u.add_seconds(50);
        assert_eq!((u.minutes, u.seconds), (2, 0));
    }
}
