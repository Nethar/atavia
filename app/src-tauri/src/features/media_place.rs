//! Kde jsou fotky a soubory uložené: přesun do složky na disku a zpátky do rodokmenu.

use std::path::Path;

use atavia_core::media::place::{FolderCounts, FolderState, MediaPlaces, suggested_folder};
use serde::Serialize;
use tauri::{Manager, State};

use super::shrink::{Shrunk, change_stored};
use crate::{AppState, Edited, UiError, mutate, read_tree, read_tree_bg};

#[derive(Serialize)]
pub(crate) struct Places {
    #[serde(flatten)]
    places: MediaPlaces,
    /// Před přesunem se uloží záloha (přenosná verze zálohy nedělá).
    backup: bool,
}

#[tauri::command]
pub(crate) async fn media_places(app: tauri::AppHandle) -> Result<Places, UiError> {
    let backup = crate::backups_root(&app).is_some();
    let places = read_tree_bg(app, |s| s.media_places()).await?;
    Ok(Places { places, backup })
}

/// Návrh nové složky a kolik souborů přijde kam: s portréty v rodokmenu a bez nich.
#[derive(Serialize)]
pub(crate) struct OutPlan {
    dir: String,
    keep: FolderCounts,
    all: FolderCounts,
}

#[tauri::command]
pub(crate) async fn media_out_plan(app: tauri::AppHandle) -> Result<OutPlan, UiError> {
    let path = {
        let state = app.state::<AppState>();
        let guard = state.tree.lock().expect("zámek stavu");
        guard.as_ref().and_then(|t| t.path.clone())
    };
    read_tree_bg(app, move |s| {
        let dir = path
            .as_deref()
            .and_then(|p| Some((p.parent()?, p.file_stem()?)));
        Ok(OutPlan {
            dir: dir
                .map(|(parent, name)| suggested_folder(s, parent, &name.to_string_lossy()))
                .map(|d| d.to_string_lossy().into_owned())
                .unwrap_or_default(),
            keep: s.media_out_counts(true)?,
            all: s.media_out_counts(false)?,
        })
    })
    .await
}

/// Vybraná složka a návrh podsložky, když v ní už něco je.
#[derive(Serialize)]
pub(crate) struct FolderCheck {
    state: FolderState,
    subfolder: String,
}

#[tauri::command]
pub(crate) fn media_folder_check(
    dir: String,
    state: State<AppState>,
) -> Result<FolderCheck, UiError> {
    let name = super::folder_export::tree_stem(&state);
    read_tree(&state, |s| {
        let dir = Path::new(&dir);
        Ok(FolderCheck {
            state: s.media_folder_state(dir)?,
            subfolder: suggested_folder(s, dir, &name)
                .to_string_lossy()
                .into_owned(),
        })
    })
}

#[tauri::command]
pub(crate) async fn media_move_out(
    dir: String,
    keep_portraits: bool,
    app: tauri::AppHandle,
) -> Result<Edited<Shrunk>, UiError> {
    change_stored(
        app,
        true,
        atavia_core::tr!("backup.before_media_out"),
        move |s| s.move_media_out(Path::new(&dir), keep_portraits),
    )
    .await
}

/// Zpátky do rodokmenu; soubory na disku zůstanou, záloha proto není potřeba.
#[tauri::command]
pub(crate) async fn media_move_in(app: tauri::AppHandle) -> Result<Edited<Shrunk>, UiError> {
    change_stored(app, false, String::new(), |s| s.move_media_in()).await
}

/// Názvy odkazovaných souborů, které na disku chybí.
#[tauri::command]
pub(crate) fn media_missing(state: State<AppState>) -> Result<Vec<String>, UiError> {
    read_tree(&state, |s| s.missing_media())
}

/// Opraví cesty k chybějícím souborům podle vybrané složky; vrátí, kolik jich našla.
#[tauri::command]
pub(crate) fn media_locate(dir: String, state: State<AppState>) -> Result<Edited<usize>, UiError> {
    mutate(&state, |s| s.locate_media(Path::new(&dir)))
}
