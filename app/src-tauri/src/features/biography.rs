//! Životopis osoby a kniha rodu (jádro: `atavia_core::biography`).

use std::path::Path;

use atavia_core::biography::{Biography, BiographyOptions, BookOptions};
use tauri::State;
use tauri_plugin_opener::OpenerExt;

use crate::{AppState, UiError, read_tree, svg_images, ui_error};

/// Životopis osoby k zobrazení v okně.
#[tauri::command]
pub fn biography(
    person: i64,
    options: BiographyOptions,
    state: State<AppState>,
) -> Result<Option<Biography>, UiError> {
    read_tree(&state, |s| s.biography(person, &options))
}

/// Kolik osob bude v knize rodu.
#[tauri::command]
pub fn family_book_count(
    person: i64,
    generations: u32,
    ancestors: Option<bool>,
    state: State<AppState>,
) -> Result<usize, UiError> {
    read_tree(&state, |s| {
        s.book_count(person, generations, ancestors.unwrap_or(false))
    })
}

/// Životopis nebo kniha rodu jako PDF: uloží do `path`, nebo bez cesty otevře
/// v prohlížeči PDF k vytištění. Vrací počet stránek.
#[tauri::command]
pub async fn family_book_pdf(
    person: i64,
    options: BookOptions,
    path: Option<String>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<usize, UiError> {
    let doc = read_tree(&state, |s| s.family_book(person, &options))?
        .ok_or_else(|| ui_error(atavia_core::tr!("app.no_person_matches")))?;
    let pages = atavia_core::calendar::doc::layout_pages(&doc);
    let images = svg_images(&pages.concat(), &state);
    let get = |id: i64| images.get(&id).cloned();
    let pdf = atavia_core::render::svgs_to_pdf(&pages, &doc.title, &get)
        .map_err(|e| ui_error(e.to_string()))?;
    match path {
        Some(path) => atavia_core::safety::write_bytes_atomic(Path::new(&path), &pdf)
            .map_err(|e| ui_error(atavia_core::tr!("app.save_failed", detail = e)))?,
        None => {
            let print =
                |e: std::io::Error| ui_error(atavia_core::tr!("app.print_failed", detail = e));
            let dir = std::env::temp_dir().join("atavia-tisk");
            std::fs::create_dir_all(&dir).map_err(print)?;
            let name: String = doc
                .title
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() || c == ' ' || c == '-' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let file = dir.join(format!("{}.pdf", name.trim()));
            std::fs::write(&file, pdf).map_err(print)?;
            app.opener()
                .open_path(file.to_string_lossy(), None::<&str>)
                .map_err(|e| ui_error(atavia_core::tr!("app.pdf_open_failed", detail = e)))?;
        }
    }
    Ok(pages.len())
}
