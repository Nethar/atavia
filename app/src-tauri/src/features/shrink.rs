//! Zmenšení obrázků uložených bez ztrát a velkých JPG: přehled úspor a převod v celém rodokmenu,
//! dotaz při vkládání velkého souboru z disku.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use atavia_core::media::shrink::{self, FileSaving, ShrinkPlan};
use atavia_core::{Store, StoreError};
use serde::Serialize;
use tauri::Manager;

use crate::{AppState, BACKUP_RUNNING, Edited, UiError, mutate, no_tree, read_tree_bg, ui_error};

#[derive(Serialize)]
pub(crate) struct Plan {
    #[serde(flatten)]
    plan: ShrinkPlan,
    /// Před zmenšením se uloží záloha (přenosná verze zálohy nedělá).
    backup: bool,
}

/// Co se převodem změnilo.
#[derive(Serialize)]
pub(crate) struct Shrunk {
    count: usize,
    /// Velikost souboru rodokmenu před převodem a po něm.
    before: u64,
    after: u64,
    /// Snímky jsou převedené, ale soubor se zmenšit nepodařilo (třeba plný disk).
    compact_error: Option<String>,
}

pub(crate) async fn background<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, UiError> + Send + 'static,
) -> Result<T, UiError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| ui_error(e.to_string()))?
}

#[tauri::command]
pub(crate) async fn media_shrink_plan(app: tauri::AppHandle) -> Result<Plan, UiError> {
    let backup = crate::backups_root(&app).is_some();
    let plan = read_tree_bg(app, |s| s.shrink_plan()).await?;
    Ok(Plan { plan, backup })
}

/// Velikost obrázků po převodu; `None` = převod by nepomohl. Okno se ptá po částech,
/// aby ukázalo průběh.
#[tauri::command]
pub(crate) async fn media_shrink_measure(
    ids: Vec<i64>,
    app: tauri::AppHandle,
) -> Result<Vec<Option<u64>>, UiError> {
    let images = read_tree_bg(app, move |s| s.stored_media(&ids)).await?;
    background(move || {
        Ok(shrink::smaller_all(&images)
            .into_iter()
            .map(|jpeg| jpeg.map(|j| j.len() as u64))
            .collect())
    })
    .await
}

/// Odloží zálohu, převede obrázky na JPG a vrátí disku uvolněné místo. Bez obrázků jen
/// uvolní místo.
#[tauri::command]
pub(crate) async fn media_shrink(
    ids: Vec<i64>,
    app: tauri::AppHandle,
) -> Result<Edited<Shrunk>, UiError> {
    change_stored(
        app,
        !ids.is_empty(),
        atavia_core::tr!("backup.before_shrink"),
        move |s| s.shrink_media(&ids),
    )
    .await
}

/// Odloží zálohu s popisem `label` (jen s `backup`), provede úpravu uložených
/// souborů a vrátí disku uvolněné místo.
pub(crate) async fn change_stored(
    app: tauri::AppHandle,
    backup: bool,
    label: String,
    change: impl FnOnce(&mut Store) -> Result<usize, StoreError> + Send + 'static,
) -> Result<Edited<Shrunk>, UiError> {
    background(move || {
        let state = app.state::<AppState>();
        let (path, password) = {
            let guard = state.tree.lock().expect("zámek stavu");
            let tree = guard.as_ref().ok_or_else(no_tree)?;
            tree.store.ensure_writable()?;
            (tree.path.clone(), tree.store.password().map(str::to_string))
        };
        if let (false, Some(path), Some(root)) =
            (!backup, path.as_deref(), crate::backups_root(&app))
        {
            set_aside(&root, path, password.as_deref(), &label)?;
        }
        let size = |path: &Option<PathBuf>| {
            path.as_ref()
                .and_then(|p| std::fs::metadata(p).ok())
                .map_or(0, |m| m.len())
        };
        crate::wait_for_backup();
        mutate(&state, |s| {
            let before = size(&path);
            let count = change(s)?;
            let compact_error = s.compact().err().map(|e| e.to_string());
            Ok(Shrunk {
                count,
                before,
                after: size(&path),
                compact_error,
            })
        })
    })
    .await
}

/// Záloha stavu před úpravou; běžná záloha se mezitím nespustí.
fn set_aside(root: &Path, path: &Path, password: Option<&str>, label: &str) -> Result<(), UiError> {
    alone(|| atavia_core::safety::Backups::new(root, path).set_aside(path, password, label))?;
    Ok(())
}

/// Pustí zálohu tak, aby se s ní nepotkala běžná.
pub(crate) fn alone<T>(backup: impl FnOnce() -> T) -> T {
    crate::wait_for_backup();
    BACKUP_RUNNING.store(true, Ordering::Release);
    let result = backup();
    BACKUP_RUNNING.store(false, Ordering::Release);
    result
}

/// Úspora převodem souborů vybraných na disku; `None` = není proč se ptát (malá úspora,
/// jiný druh souboru, nebo už v rodokmenu je). `photos` jsou ty z nich, které jsou rodinné
/// fotky; jen u nich se nabídne i zmenšení JPG.
#[tauri::command]
pub(crate) async fn file_savings(
    paths: Vec<String>,
    photos: Vec<String>,
    app: tauri::AppHandle,
) -> Result<Vec<Option<FileSaving>>, UiError> {
    let list = paths.clone();
    let known = read_tree_bg(app, move |s| s.check_files(&list, false, None)).await?;
    background(move || {
        // soubor, který už v rodokmenu je, se podruhé neukládá
        let files: Vec<(String, bool)> = paths
            .into_iter()
            .zip(known)
            .map(|(path, check)| {
                if check.same.is_some() || check.repeats.is_some() {
                    (String::new(), false)
                } else {
                    let photo = photos.contains(&path);
                    (path, photo)
                }
            })
            .collect();
        Ok(shrink::file_savings(&files))
    })
    .await
}
