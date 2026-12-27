//! Naposledy zobrazená osoba, na které se rodokmen příště otevře (meta `active_person`).
//!
//! Do souboru se zapisuje až po chvíli klidu a na pozadí: zápis čeká na disk, u pomalého
//! nebo zaneprázdněného disku i sekundy, a karta osoby na něj čekat nesmí. Před zavřením
//! a otevřením rodokmenu a při ukončení programu se zapíše hned.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use tauri::Manager;

use crate::{AppState, OpenTree};

/// Jak dlouho se nesmí přejít na jinou osobu, než se poslední zapíše.
const QUIET: Duration = Duration::from_secs(3);

/// Čeká už vlákno na zápis? Mění se jen se zamčeným stavem.
static WAITING: AtomicBool = AtomicBool::new(false);
/// Pořadí zobrazení, podle kterého se pozná klid.
static SHOWN: AtomicU64 = AtomicU64::new(0);

/// Hlavní okno ukázalo osobu `id`.
pub(crate) fn remember(app: &tauri::AppHandle, tree: &mut OpenTree, id: i64) {
    if tree.shown == Some(id) || tree.path.is_none() || tree.store.is_read_only() {
        return;
    }
    tree.shown = Some(id);
    SHOWN.fetch_add(1, Ordering::AcqRel);
    if WAITING.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            let seen = SHOWN.load(Ordering::Acquire);
            std::thread::sleep(QUIET);
            if SHOWN.load(Ordering::Acquire) != seen {
                continue;
            }
            let state = app.state::<AppState>();
            let mut guard = state.tree.lock().expect("zámek stavu");
            // soubor zrovna čte záloha: zkusí se to znovu
            if guard.as_mut().is_some_and(|tree| !write(tree)) {
                continue;
            }
            WAITING.store(false, Ordering::Release);
            return;
        }
    });
}

/// Zapíše naposledy zobrazenou osobu, pokud ještě zapsaná není. Vrátí `false`, když soubor
/// zrovna někdo čte. Jiná chyba (plný disk) nevadí, rodokmen se jen otevře na jiné osobě.
pub(crate) fn write(tree: &mut OpenTree) -> bool {
    let Some(id) = tree.shown else {
        return true;
    };
    let done = tree.store.remember_last_person(id).unwrap_or(true);
    if done {
        tree.shown = None;
    }
    done
}

/// Totéž pro otevřený rodokmen.
pub(crate) fn write_open(state: &AppState) {
    if let Some(tree) = state.tree.lock().expect("zámek stavu").as_mut() {
        write(tree);
    }
}

pub(crate) fn on_run_event(app: &tauri::AppHandle, event: &tauri::RunEvent) {
    // stav může držet dlouhá práce na pozadí, konec programu na ni nečeká
    if let tauri::RunEvent::Exit = event
        && let Ok(mut guard) = app.state::<AppState>().tree.try_lock()
        && let Some(tree) = guard.as_mut()
    {
        write(tree);
    }
}
