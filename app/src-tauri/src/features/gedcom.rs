//! Import a export GEDCOM.

use std::path::{Path, PathBuf};

use atavia_core::gedcom::{self, GedcomExportOptions, GedcomImportOptions};
use serde::Serialize;
use tauri::State;

use crate::{AppState, TreeOverview, UiError, read_tree_bg, replace_tree, save_target, ui_error};

/// Načte GEDCOM (`.ged`, `.gdz`) jako nový rodokmen a uloží ho do `save_to`.
/// Běží mimo hlavní vlákno, aby okno u velkých souborů nezamrzlo a ukázalo, že načítá.
#[tauri::command]
pub async fn gedcom_import(
    path: String,
    options: GedcomImportOptions,
    save_to: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<TreeOverview, UiError> {
    let target = save_target(save_to, &state)?;
    let (store, report) =
        tauri::async_runtime::spawn_blocking(move || gedcom::import_file(&path, &options))
            .await
            .map_err(|e| ui_error(e.to_string()))??;
    replace_tree(store, Some(report), target, &app, &state)
}

#[derive(Serialize)]
pub struct GedcomExportResult {
    people: usize,
    families: usize,
    files: usize,
}

/// Uloží rodokmen jako GEDCOM. U `.gdz` vše v jednom balíčku, jinak fotky
/// a soubory do složky vedle souboru.
#[tauri::command]
pub async fn gedcom_export(
    path: String,
    mut options: GedcomExportOptions,
    app: tauri::AppHandle,
) -> Result<GedcomExportResult, UiError> {
    let path = PathBuf::from(path);
    let gedzip = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gdz") || e.eq_ignore_ascii_case("zip"));
    if !gedzip {
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "rodokmen".into());
        options.media_dir = format!("{stem}_soubory");
    } else {
        options.media_dir = "soubory".into();
    }
    // export i zápis souborů běží mimo hlavní vlákno, aby okno u velkého rodokmenu nezamrzlo
    let export = read_tree_bg(app, move |s| s.export_gedcom(&options)).await?;
    let io = |e: std::io::Error| ui_error(atavia_core::tr!("app.save_failed", detail = e));
    if gedzip {
        let data = export.to_gedzip()?;
        std::fs::write(&path, data).map_err(io)?;
    } else {
        std::fs::write(&path, export.bytes()).map_err(io)?;
        let dir = path.parent().unwrap_or(Path::new("."));
        for (rel, data) in &export.files {
            // jen soubory uvnitř složky vedle GEDCOM (žádné `..` ani absolutní cesty)
            let rel = Path::new(rel);
            if !rel
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
            {
                continue;
            }
            let target = dir.join(rel);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(io)?;
            }
            std::fs::write(target, data).map_err(io)?;
        }
    }
    Ok(GedcomExportResult {
        people: export.people,
        families: export.families,
        files: export.files.len(),
    })
}
