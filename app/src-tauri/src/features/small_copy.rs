//! Uložit zmenšenou kopii: rodokmen s menšími fotkami do dalšího souboru. Otevřený rodokmen
//! je zamčený jen při čtení, zmenšování běží mimo něj.

use atavia_core::StoreError;
use atavia_core::media::small_copy::{self, CopyGroup, CopySize, CopyStep};
use serde::Serialize;
use tauri::Manager;
use tauri::ipc::Channel;

use super::progress::{WorkProgress, with_progress};
use super::tree_copy::with_extension;
use crate::{AppState, UiError, read_tree, read_tree_bg, save_target, ui_error};

#[derive(Serialize)]
pub struct SmallCopyPlan {
    groups: Vec<CopySize>,
    /// Údaje rodokmenu bez fotek a souborů.
    data: u64,
    /// Soubory, na které rodokmen jen odkazuje na disku.
    linked: usize,
}

#[derive(Serialize)]
pub struct SavedCopy {
    path: String,
    size: u64,
}

/// Skupiny souborů a odhad jejich velikosti v kopii.
#[tauri::command]
pub async fn small_copy_plan(app: tauri::AppHandle) -> Result<SmallCopyPlan, UiError> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let plan = read_tree(&state, |s| s.small_copy_plan())?;
        let groups = small_copy::sizes(&plan, |ids| read_tree(&state, |s| s.stored_media(ids)))?;
        Ok(SmallCopyPlan {
            groups,
            data: plan.data,
            linked: plan.linked,
        })
    })
    .await
    .map_err(|e| ui_error(e.to_string()))?
}

/// Uloží zmenšenou kopii bez skupin `leave_out`; `None` = zrušeno.
#[tauri::command]
pub async fn save_small_copy(
    path: String,
    leave_out: Vec<CopyGroup>,
    date: String,
    job: u32,
    progress: Channel<WorkProgress<CopyStep>>,
    app: tauri::AppHandle,
) -> Result<Option<SavedCopy>, UiError> {
    with_progress(job, CopyStep::ALL.to_vec(), progress, move |progress| {
        let state = app.state::<AppState>();
        let target = save_target(with_extension(path), &state)?;
        let password = read_tree(&state, |s| Ok(s.password().map(str::to_string)))?;
        small_copy::save(
            &target,
            password.as_deref(),
            &leave_out,
            &date,
            progress,
            |tmp| {
                read_tree(&state, |s| s.export_whole(tmp))
                    .map_err(|e| StoreError::Invalid(e.message))
            },
        )?;
        Ok(SavedCopy {
            size: std::fs::metadata(&target).map_or(0, |m| m.len()),
            path: target.to_string_lossy().into_owned(),
        })
    })
    .await
}

/// Den, kdy otevřený soubor vznikl jako zmenšená kopie; `None` = není to zmenšená kopie.
#[tauri::command]
pub async fn small_copy_date(app: tauri::AppHandle) -> Result<Option<String>, UiError> {
    read_tree_bg(app, |s| s.small_copy_date()).await
}
