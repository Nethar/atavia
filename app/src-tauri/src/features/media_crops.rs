//! „Nechat jen výřez“: u zápisů z pramenů zůstane výřez a celá strana se odebere.

use atavia_core::media::crop_only::{CropDraft, CropOrder, CropPlan};
use atavia_core::sources::ImageFrame;
use serde::Serialize;

use super::shrink::{Shrunk, change_stored};
use crate::{AppState, Edited, UiError, mutate, read_tree_bg};

#[derive(Serialize)]
pub(crate) struct Plan {
    #[serde(flatten)]
    plan: CropPlan,
    /// Před odebráním stran se uloží záloha (přenosná verze zálohy nedělá).
    backup: bool,
}

#[tauri::command]
pub(crate) async fn media_crop_plan(app: tauri::AppHandle) -> Result<Plan, UiError> {
    let backup = crate::backups_root(&app).is_some();
    let plan = read_tree_bg(app, |s| s.crop_plan()).await?;
    Ok(Plan { plan, backup })
}

/// Odloží zálohu, nechá u vybraných zápisů jen výřezy a vrátí disku uvolněné místo.
#[tauri::command]
pub(crate) async fn media_keep_crops(
    orders: Vec<CropOrder>,
    app: tauri::AppHandle,
) -> Result<Edited<Shrunk>, UiError> {
    let label = atavia_core::tr!("backup.before_crops");
    change_stored(app, !orders.is_empty(), label, move |s| {
        s.keep_crops(&orders)
    })
    .await
}

/// Jde u rozepsaného zápisu nechat jen výřez? (Má výřez, nebo stranu s rámečkem.)
#[tauri::command]
pub(crate) async fn record_crop_possible(
    images: Vec<i64>,
    frames: Vec<ImageFrame>,
    app: tauri::AppHandle,
) -> Result<bool, UiError> {
    read_tree_bg(app, move |s| s.crop_possible(&images, &frames)).await
}

/// Snímky rozepsaného zápisu bez celých stran; zápis uloží až jeho okno.
#[tauri::command(async)]
pub(crate) fn record_keep_crop(
    images: Vec<i64>,
    frames: Vec<ImageFrame>,
    state: tauri::State<AppState>,
) -> Result<Edited<CropDraft>, UiError> {
    mutate(&state, |s| s.crop_draft(&images, &frames))
}
