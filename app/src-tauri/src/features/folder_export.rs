//! Záloha do složky: rodokmen, GEDCOM, tabulky a srovnané fotky a výřezy z matrik.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::Duration;

use atavia_core::Store;
use atavia_core::folder_export::{self, FolderExportReport};
use atavia_core::safety::copy_tree_file;
use tauri::{Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::{AppState, UiError, ui_error};

/// Název souboru otevřeného rodokmenu bez přípony (pojmenuje kopii a GEDCOM).
pub(super) fn tree_stem(state: &State<AppState>) -> String {
    let guard = state.tree.lock().expect("zámek stavu");
    guard
        .as_ref()
        .and_then(|t| t.path.as_ref())
        .and_then(|p| p.file_stem())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Složka, kam záloha půjde (zvolená, nebo její podsložka, když v ní už jsou cizí soubory).
#[tauri::command]
pub fn folder_export_target(dir: String, state: State<AppState>) -> String {
    folder_export::target_dir(Path::new(&dir), &tree_stem(&state))
        .to_string_lossy()
        .into_owned()
}

/// Uloží zálohu do složky. Běží na pozadí z kopie rodokmenu, takže se dá mezitím pracovat.
/// `known_only`: jen do složky, ve které už záloha je; jinak nic neudělá a vrátí `None`.
#[tauri::command]
pub async fn folder_export_save(
    dir: String,
    known_only: bool,
    app: tauri::AppHandle,
) -> Result<Option<FolderExportReport>, UiError> {
    tauri::async_runtime::spawn_blocking(move || save(Path::new(&dir), known_only, &app))
        .await
        .map_err(|e| ui_error(e.to_string()))?
}

fn save(
    dir: &Path,
    known_only: bool,
    app: &tauri::AppHandle,
) -> Result<Option<FolderExportReport>, UiError> {
    /// Kopie rodokmenu je jen jedna, druhá záloha počká.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());

    if known_only && !folder_export::has_backup(dir) {
        return Ok(None);
    }
    let state = app.state::<AppState>();
    let stem = tree_stem(&state);
    let target: PathBuf = folder_export::target_dir(dir, &stem);
    let copy = TreeCopy::create(app);
    let report = match copy.as_ref().and_then(TreeCopy::open) {
        Some(store) => store.export_folder(&target, &stem).map_err(UiError::from)?,
        // kopii nejde pořídit (neuložený rodokmen, plný disk): přímo z otevřeného rodokmenu
        None => crate::read_tree(&state, |s| s.export_folder(&target, &stem))?,
    };
    Ok(Some(report))
}

/// Dočasná kopie otevřeného rodokmenu. Dlouhá záloha by jinak držela zámek rodokmenu a okno
/// by při každém kliknutí čekalo, až doběhne.
struct TreeCopy {
    file: PathBuf,
    password: Option<String>,
}

impl TreeCopy {
    fn create(app: &tauri::AppHandle) -> Option<Self> {
        let folder = app.path().app_cache_dir().ok()?.join("zaloha-do-slozky");
        // zbytek po zálohování přerušeném koncem programu
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).ok()?;
        // po dobu kopírování se soubor rodokmenu nesmí nahradit (viz `wait_for_backup`)
        let _reading = Reading::start()?;
        let (path, password) = {
            let state = app.state::<AppState>();
            let guard = state.tree.lock().expect("zámek stavu");
            let tree = guard.as_ref()?;
            (
                tree.path.clone()?,
                tree.store.password().map(str::to_string),
            )
        };
        let copy = Self {
            file: folder.join("rodokmen.atavia"),
            password,
        };
        match copy_tree_file(&path, copy.password.as_deref(), &copy.file) {
            Ok(()) => Some(copy),
            Err(e) => {
                eprintln!("Kopie rodokmenu pro zálohu do složky: {e}");
                None
            }
        }
    }

    fn open(&self) -> Option<Store> {
        Store::open_with_password(&self.file, self.password.as_deref()).ok()
    }
}

impl Drop for TreeCopy {
    fn drop(&mut self) {
        if let Some(folder) = self.file.parent() {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

/// Soubor rodokmenu se právě čte vlastním spojením (stejná značka jako u průběžné zálohy).
struct Reading;

impl Reading {
    fn start() -> Option<Self> {
        for _ in 0..600 {
            if !crate::BACKUP_RUNNING.swap(true, Ordering::AcqRel) {
                return Some(Self);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        None
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        crate::BACKUP_RUNNING.store(false, Ordering::Release);
    }
}

/// Otevře složku zálohy ve Finderu nebo Průzkumníku.
#[tauri::command]
pub fn folder_export_open(dir: String, app: tauri::AppHandle) -> Result<(), UiError> {
    app.opener()
        .open_path(dir, None::<&str>)
        .map_err(|e| ui_error(atavia_core::tr!("app.page_open_failed", detail = e)))
}
