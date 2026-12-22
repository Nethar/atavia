//! Další druhy stromů a úpravy zobrazení.

use std::path::Path;

use atavia_core::forms::FormSelection;
use tauri::State;
use tauri_plugin_opener::OpenerExt;

use crate::{AppState, UiError, read_tree, ui_error};

/// Strom „Rodina“: jeden svazek osoby s rodiči obou partnerů a dětmi, s `wide` i širší rodina,
/// s `own_children_only` bez adoptivních, nevlastních a svěřených dětí.
#[tauri::command]
pub fn family_tree(
    person: i64,
    family: Option<i64>,
    wide: bool,
    own_children_only: bool,
    state: State<AppState>,
) -> Result<Option<atavia_core::FamilyTree>, UiError> {
    read_tree(&state, |s| {
        s.family_tree(person, family, wide, own_children_only)
    })
}

/// Údaje osob pro šablonu řádků v boxech stromu.
#[tauri::command]
pub fn box_details(
    ids: Vec<i64>,
    state: State<AppState>,
) -> Result<Vec<atavia_core::BoxDetails>, UiError> {
    read_tree(&state, |s| s.box_details(&ids))
}

/// Údaje svazků pro popisky svateb ve stromu.
#[tauri::command]
pub fn union_details(
    ids: Vec<i64>,
    state: State<AppState>,
) -> Result<Vec<atavia_core::UnionDetails>, UiError> {
    read_tree(&state, |s| s.union_details(&ids))
}

/// Kolik formulářů osob by se vytvořilo (pro okno s volbami).
#[tauri::command]
pub fn person_forms_count(
    selection: FormSelection,
    state: State<AppState>,
) -> Result<usize, UiError> {
    read_tree(&state, |s| s.person_forms_count(selection))
}

/// Formuláře osob jako PDF: uloží je do `path`, nebo bez cesty otevře
/// v prohlížeči PDF k vytištění. Vrací počet stránek.
#[tauri::command]
pub async fn person_forms_pdf(
    selection: FormSelection,
    path: Option<String>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<usize, UiError> {
    let pages = read_tree(&state, |s| s.person_forms(selection))?;
    if pages.is_empty() {
        return Err(ui_error(atavia_core::tr!("app.no_person_matches")));
    }
    let title = atavia_core::tr!("app.person_forms");
    let pdf = atavia_core::render::svgs_to_pdf(&pages, &title, &|_| None)
        .map_err(|e| ui_error(e.to_string()))?;
    match path {
        Some(path) => atavia_core::safety::write_bytes_atomic(Path::new(&path), &pdf)
            .map_err(|e| ui_error(atavia_core::tr!("app.save_failed", detail = e)))?,
        None => {
            let dir = std::env::temp_dir().join("atavia-tisk");
            std::fs::create_dir_all(&dir)
                .map_err(|e| ui_error(atavia_core::tr!("app.print_failed", detail = e)))?;
            let file = dir.join(format!("{title}.pdf"));
            std::fs::write(&file, pdf)
                .map_err(|e| ui_error(atavia_core::tr!("app.print_failed", detail = e)))?;
            app.opener()
                .open_path(file.to_string_lossy(), None::<&str>)
                .map_err(|e| ui_error(atavia_core::tr!("app.pdf_open_failed", detail = e)))?;
        }
    }
    Ok(pages.len())
}
