//! Záloha do složky: rodokmen, GEDCOM, tabulky a srovnané fotky a výřezy z matrik.

use std::path::{Path, PathBuf};

use atavia_core::folder_export::{self, FolderExportReport};
use tauri::{Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::{AppState, UiError, ui_error};

/// Název souboru otevřeného rodokmenu bez přípony (pojmenuje kopii a GEDCOM).
fn tree_stem(state: &State<AppState>) -> String {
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

/// Uloží zálohu do složky. Běží mimo hlavní vlákno, okno mezitím ukazuje, že pracuje.
#[tauri::command]
pub async fn folder_export_save(
    dir: String,
    app: tauri::AppHandle,
) -> Result<FolderExportReport, UiError> {
    let stem = tree_stem(&app.state::<AppState>());
    let target: PathBuf = folder_export::target_dir(Path::new(&dir), &stem);
    tauri::async_runtime::spawn_blocking(move || {
        crate::read_tree(&app.state::<AppState>(), |s| {
            s.export_folder(&target, &stem)
        })
    })
    .await
    .map_err(|e| ui_error(e.to_string()))?
}

/// Otevře složku zálohy ve Finderu nebo Průzkumníku.
#[tauri::command]
pub fn folder_export_open(dir: String, app: tauri::AppHandle) -> Result<(), UiError> {
    app.opener()
        .open_path(dir, None::<&str>)
        .map_err(|e| ui_error(atavia_core::tr!("app.page_open_failed", detail = e)))
}
