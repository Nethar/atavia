//! Životopis osoby a kniha rodu (jádro: `atavia_core::biography`).

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use atavia_core::biography::{Biography, BiographyOptions, BookDirection, BookOptions};
use atavia_core::calendar::doc::ScanCrop;
use atavia_core::media::print;
use tauri::State;
use tauri_plugin_opener::OpenerExt;

use crate::{AppState, UiError, media_bytes, read_tree, ui_error};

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
    direction: BookDirection,
    state: State<AppState>,
) -> Result<usize, UiError> {
    read_tree(&state, |s| s.book_count(person, generations, direction))
}

/// Obrázky na stránkách zmenšené pro tisk. Čtou a zmenšují se po jednom v několika vláknech,
/// takže v paměti nejsou všechny snímky v plné velikosti a rodokmen je zamčený jen při čtení.
/// Záporná čísla jsou označené části snímků z `crops`.
fn print_images(
    pages: &[String],
    crops: &[ScanCrop],
    state: &State<AppState>,
) -> HashMap<i64, Vec<u8>> {
    let ids: BTreeSet<i64> = pages
        .iter()
        .flat_map(|svg| svg.split("\"media:").skip(1))
        .filter_map(|part| part.split('"').next()?.parse().ok())
        .collect();
    let ids: Vec<i64> = ids.into_iter().collect();
    let app: &AppState = state;
    let path = || {
        let guard = app.tree.lock().expect("zámek stavu");
        guard.as_ref().map(|t| t.path.clone())
    };
    let opened = path();
    let (next, out) = (AtomicUsize::new(0), Mutex::new(HashMap::new()));
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
    std::thread::scope(|scope| {
        for _ in 0..threads.min(ids.len()) {
            scope.spawn(|| {
                while let Some(&id) = ids.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let (media, frame) = match crops.iter().find(|c| c.key == id) {
                        Some(c) => (c.media, c.frame),
                        None => (id, None),
                    };
                    let data = {
                        let guard = app.tree.lock().expect("zámek stavu");
                        // mezitím otevřený jiný rodokmen má pod stejnými čísly jiné obrázky
                        guard
                            .as_ref()
                            .filter(|t| Some(&t.path) == opened.as_ref())
                            .and_then(|t| media_bytes(&t.store, media))
                    };
                    if let Some((_, data)) = data {
                        let data = match frame {
                            Some(f) => match print::crop_for_print(&data, f) {
                                Some(data) => data,
                                None => continue,
                            },
                            None => print::for_print(data),
                        };
                        out.lock().expect("zámek obrázků").insert(id, data);
                    }
                }
            });
        }
    });
    out.into_inner().expect("zámek obrázků")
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
    let images = print_images(&pages, &doc.crops, &state);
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
