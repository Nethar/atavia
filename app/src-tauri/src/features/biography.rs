//! Životopis osoby a kniha rodu (jádro: `atavia_core::biography`).

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;

use atavia_core::biography::{
    Biography, BiographyOptions, BookDirection, BookEstimate, BookOptions, BookProgress, BookStep,
};
use atavia_core::calendar::doc::{self, ScanCrop};
use atavia_core::media::print;
use tauri::ipc::Channel;
use tauri::{Manager, State};
use tauri_plugin_opener::OpenerExt;

use super::progress::{WorkProgress, with_progress};
use crate::{AppState, UiError, media_bytes, read_tree, read_tree_bg, ui_error};

/// Životopis osoby k zobrazení v okně.
#[tauri::command]
pub fn biography(
    person: i64,
    options: BiographyOptions,
    state: State<AppState>,
) -> Result<Option<Biography>, UiError> {
    read_tree(&state, |s| s.biography(person, &options))
}

/// Kolik osob bude v knize rodu, asi kolik stran a jak velký soubor.
#[tauri::command]
pub async fn family_book_estimate(
    person: Option<i64>,
    options: BookOptions,
    app: tauri::AppHandle,
) -> Result<BookEstimate, UiError> {
    read_tree_bg(app, move |s| s.book_estimate(person, &options)).await
}

/// Stránky `from..from + count` knihy jako obrázky PNG pro náhled v okně; `scale` je počet bodů
/// obrázku na bod stránky. Odpověď: bajt 1, když kniha pokračuje, pak u každé stránky délka
/// (u32, little endian) a PNG.
#[tauri::command]
pub async fn family_book_pages(
    person: Option<i64>,
    mut options: BookOptions,
    from: usize,
    count: usize,
    scale: f32,
    app: tauri::AppHandle,
) -> Result<tauri::ipc::Response, UiError> {
    if options.direction == BookDirection::Everyone && options.title.trim().is_empty() {
        options.title = everyone_title(&app.state::<AppState>())?;
    }
    let to = from + count;
    let book = read_tree_bg(app.clone(), move |s| s.book_beginning(person, &options, to)).await?;
    tauri::async_runtime::spawn_blocking(move || {
        let pages = book.pages.get(from..).unwrap_or_default();
        let none = BookProgress::none();
        let images = print_images(pages, &book.crops, false, &app.state(), &none)
            .map_err(|e| ui_error(e.to_string()))?;
        let get = |id: i64| images.get(&id).cloned();
        let mut out = vec![u8::from(book.more)];
        for page in pages {
            let png = atavia_core::render::svg_to_png(page, scale, 96.0 * scale, &get)
                .map_err(|e| ui_error(e.to_string()))?;
            out.extend((png.len() as u32).to_le_bytes());
            out.extend(png);
        }
        Ok(tauri::ipc::Response::new(out))
    })
    .await
    .map_err(|e| ui_error(e.to_string()))?
}

/// Obrázky na stránkách zmenšené pro tisk. Čtou a zmenšují se po jednom v několika vláknech,
/// takže v paměti nejsou všechny snímky v plné velikosti a rodokmen je zamčený jen při čtení.
/// Záporná čísla jsou označené části snímků z `crops`; `compact` = snímky uložit úsporně.
fn print_images(
    pages: &[String],
    crops: &[ScanCrop],
    compact: bool,
    app: &AppState,
    progress: &BookProgress,
) -> std::io::Result<HashMap<i64, Vec<u8>>> {
    let images: Vec<(i64, (f32, f32))> = doc::page_images(pages).into_iter().collect();
    let opened = {
        let guard = app.tree.lock().expect("zámek stavu");
        guard.as_ref().map(|t| t.path.clone())
    };
    let read = |id: i64, place: (f32, f32)| -> Option<Vec<u8>> {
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
        let (_, data) = data?;
        match frame {
            Some(f) => print::crop_for_print(&data, f, place, compact),
            None => Some(print::for_print(data, place, compact)),
        }
    };
    let (next, stop) = (AtomicUsize::new(0), AtomicBool::new(false));
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
    let mut out = HashMap::new();
    std::thread::scope(|scope| {
        let (sender, done) = mpsc::channel();
        for _ in 0..threads.min(images.len()) {
            let sender = sender.clone();
            let (next, stop, images, read) = (&next, &stop, &images, &read);
            scope.spawn(move || {
                while !stop.load(Ordering::Relaxed)
                    && let Some(&(id, place)) = images.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let _ = sender.send((id, read(id, place)));
                }
            });
        }
        drop(sender);
        for (n, (id, data)) in done.iter().enumerate() {
            if let Some(data) = data {
                out.insert(id, data);
            }
            let going = progress.at(BookStep::Images, n + 1, images.len());
            if going.is_err() {
                stop.store(true, Ordering::Relaxed);
                return going;
            }
        }
        Ok(())
    })?;
    Ok(out)
}

/// Životopis nebo kniha rodu jako PDF: uloží do `path`, nebo bez cesty otevře
/// v prohlížeči PDF k vytištění. Vrací počet stránek, `None` = uživatel práci zrušil.
#[tauri::command]
pub async fn family_book_pdf(
    person: Option<i64>,
    mut options: BookOptions,
    path: Option<String>,
    job: u32,
    progress: Channel<WorkProgress<BookStep>>,
    app: tauri::AppHandle,
) -> Result<Option<usize>, UiError> {
    let steps = vec![
        BookStep::People,
        BookStep::Images,
        BookStep::Pages,
        BookStep::Write,
    ];
    with_progress(job, steps, progress, move |progress| {
        let state = app.state::<AppState>();
        if options.direction == BookDirection::Everyone && options.title.trim().is_empty() {
            options.title = everyone_title(&state)?;
        }
        let book = read_tree(&state, |s| s.family_book_with(person, &options, progress))?
            .ok_or_else(|| ui_error(atavia_core::tr!("app.no_person_matches")))?;
        // rozhoduje týž odhad, který ukázalo okno
        let compact =
            options.scans && read_tree(&state, |s| s.book_estimate(person, &options))?.compact;
        let error = |e: std::io::Error| ui_error(e.to_string());
        let pages = doc::layout_pages(&book);
        let images = print_images(&pages, &book.crops, compact, &state, progress).map_err(error)?;
        let pdf = atavia_core::render::svgs_to_pdf_with(
            &pages,
            &book.title,
            &|id| images.get(&id).cloned(),
            &|n| progress.at(BookStep::Pages, n, pages.len()),
        )
        .map_err(|e| ui_error(e.to_string()))?;
        progress.at(BookStep::Write, 0, 1).map_err(error)?;
        match &path {
            Some(path) => atavia_core::safety::write_bytes_atomic(Path::new(path), &pdf)
                .map_err(|e| ui_error(atavia_core::tr!("app.save_failed", detail = e)))?,
            None => open_pdf(&app, &book.title, &pdf)?,
        }
        Ok(pages.len())
    })
    .await
}

/// Název abecední knihy, když ho rodokmen nemá v údajích: podle souboru jako v záhlaví okna.
fn everyone_title(state: &State<AppState>) -> Result<String, UiError> {
    if read_tree(state, |s| s.meta("name"))?.is_some_and(|n| !n.trim().is_empty()) {
        return Ok(String::new());
    }
    let guard = state.tree.lock().expect("zámek stavu");
    let file = guard.as_ref().and_then(|t| t.path.as_ref()?.file_stem());
    Ok(file
        .map(|f| atavia_core::tr!("bio.everyone_title", name = f.to_string_lossy()))
        .unwrap_or_default())
}

/// Otevře PDF k vytištění z dočasné složky.
fn open_pdf(app: &tauri::AppHandle, title: &str, pdf: &[u8]) -> Result<(), UiError> {
    let print = |e: std::io::Error| ui_error(atavia_core::tr!("app.print_failed", detail = e));
    let dir = std::env::temp_dir().join("atavia-tisk");
    std::fs::create_dir_all(&dir).map_err(print)?;
    let name: String = title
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
        .map_err(|e| ui_error(atavia_core::tr!("app.pdf_open_failed", detail = e)))
}
