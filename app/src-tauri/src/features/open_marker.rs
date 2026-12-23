//! Upozornění, že je rodokmen otevřený na jiném počítači (značka `*.otevreno` vedle
//! souboru, viz `atavia_core::open_marker`). Značku vede vlákno na pozadí podle toho,
//! který rodokmen je právě otevřený, takže příkazy pro otevření a zavření se nemění.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use atavia_core::open_marker::{self, OpenElsewhere};
use tauri::Manager;

use crate::AppState;

/// Rodokmen, pro který tento program právě drží značku.
static MARKED: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Název tohoto počítače (bez „.local“ na Macu).
pub fn computer_name() -> String {
    let name = gethostname::gethostname().to_string_lossy().into_owned();
    let name = name
        .strip_suffix(".local")
        .unwrap_or(&name)
        .trim()
        .to_string();
    if name.is_empty() {
        "?".to_string()
    } else {
        name
    }
}

/// Je rodokmen otevřený na jiném počítači? Volá se před otevřením souboru a před odemčením
/// zamčeného rodokmenu (`editing`).
#[tauri::command]
pub fn tree_open_elsewhere(path: String, editing: bool) -> Option<OpenElsewhere> {
    let other = open_marker::elsewhere(Path::new(&path), &computer_name(), open_marker::now())?;
    // kdo do rodokmenu nemůže zapisovat, ničí změny nepřepíše
    let path = Path::new(&path);
    let will_edit = editing || !atavia_core::lock::file_has_lock(path);
    (will_edit && atavia_core::safety::is_writable(path)).then_some(other)
}

/// Srovná značku s právě otevřeným rodokmenem: nový označí, zavřený odznačí,
/// a otevřený jednou za čas obnoví.
fn sync(app: &tauri::AppHandle, refreshed: &mut Option<Instant>) {
    let current = app.state::<AppState>().tree.lock().ok().and_then(|t| {
        // rodokmen otevřený jen pro čtení se neznačí: nic v něm nepřepíše
        t.as_ref()
            .filter(|t| !t.store.is_read_only())
            .and_then(|t| t.path.clone())
    });
    let me = computer_name();
    let mut marked = MARKED.lock().expect("zámek značky");
    if *marked != current {
        if let Some(old) = marked.take() {
            open_marker::remove(&old, &me);
        }
        *refreshed = None;
    }
    if let Some(path) = current {
        if refreshed.is_none_or(|t| t.elapsed() >= open_marker::REFRESH_EVERY) {
            // když se značka nezapíše, práci to nebrání
            let _ = open_marker::write(&path, &me, open_marker::now());
            *refreshed = Some(Instant::now());
        }
        *marked = Some(path);
    }
}

/// Spustí vlákno, které značku vede.
pub fn start(app: &tauri::AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut refreshed = None;
        loop {
            sync(&app, &mut refreshed);
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

/// Při ukončení programu značku smaže.
pub fn on_run_event(_app: &tauri::AppHandle, event: &tauri::RunEvent) {
    if let tauri::RunEvent::Exit = event
        && let Some(path) = MARKED.lock().ok().and_then(|mut m| m.take())
    {
        open_marker::remove(&path, &computer_name());
    }
}
