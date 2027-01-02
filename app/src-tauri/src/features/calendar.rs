//! Výročí, kalendář, statistika, tabulky četností, seznam osob po generacích
//! a kalkulačka dat.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use atavia_core::calendar::anniversaries::AnniversaryScope;
use atavia_core::calendar::doc::layout_pages;
use atavia_core::calendar::gregorian::{DateDifference, DateInfo};
use atavia_core::calendar::names::{FrequencyOptions, NameFrequencies};
use atavia_core::calendar::{
    Anniversary, AnniversaryFilter, IcsOptions, ListOrder, PdfDocument, PedigreeFill, PersonList,
    TreeStatistics, Ymd, add_span, difference, document_pdf,
};
use tauri::State;
use tauri_plugin_opener::OpenerExt;

use super::page_preview;
use crate::{AppState, UiError, read_tree, ui_error};

fn valid(date: Ymd) -> Result<Ymd, UiError> {
    Ymd::new(date.year, date.month, date.day)
        .ok_or_else(|| ui_error(atavia_core::tr!("app.invalid_date")))
}

fn write(path: &str, data: &[u8]) -> Result<(), UiError> {
    atavia_core::safety::write_bytes_atomic(Path::new(path), data)
        .map_err(|e| ui_error(atavia_core::tr!("app.save_failed", detail = e)))
}

/// Výročí ve zvolený den, měsíc nebo rok.
#[tauri::command]
pub fn calendar_anniversaries(
    date: Ymd,
    scope: AnniversaryScope,
    filter: AnniversaryFilter,
    state: State<AppState>,
) -> Result<Vec<Anniversary>, UiError> {
    let date = valid(date)?;
    read_tree(&state, |s| s.anniversaries(date, scope, &filter))
}

/// Výročí dnes a v nejbližších dnech (připomenutí po otevření rodokmenu).
#[tauri::command]
pub fn calendar_upcoming(
    today: Ymd,
    days: u32,
    filter: AnniversaryFilter,
    state: State<AppState>,
) -> Result<Vec<Anniversary>, UiError> {
    let today = valid(today)?;
    read_tree(&state, |s| {
        s.upcoming_anniversaries(today, days.min(366), &filter)
    })
}

/// Čas vytvoření pro kalendář (UTC, `20261217T120000Z`).
fn stamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let d = Ymd::from_days(secs.div_euclid(86_400));
    let t = secs.rem_euclid(86_400);
    format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        d.year,
        d.month,
        d.day,
        t / 3600,
        t / 60 % 60,
        t % 60
    )
}

/// Uloží kalendář výročí (.ics).
#[tauri::command]
pub fn calendar_save_ics(
    options: IcsOptions,
    path: String,
    state: State<AppState>,
) -> Result<usize, UiError> {
    let ics = read_tree(&state, |s| s.anniversaries_ics(&options, &stamp()))?;
    write(&path, ics.as_bytes())?;
    Ok(ics.matches("BEGIN:VEVENT").count())
}

#[tauri::command]
pub fn calendar_statistics(today: Ymd, state: State<AppState>) -> Result<TreeStatistics, UiError> {
    let today = valid(today)?;
    read_tree(&state, |s| s.tree_statistics(today))
}

/// Zaplněnost vývodu osoby po generacích.
#[tauri::command]
pub fn calendar_pedigree_fill(
    person: i64,
    state: State<AppState>,
) -> Result<PedigreeFill, UiError> {
    read_tree(&state, |s| s.pedigree_fill(person))
}

#[tauri::command]
pub fn calendar_name_frequencies(
    options: FrequencyOptions,
    state: State<AppState>,
) -> Result<NameFrequencies, UiError> {
    read_tree(&state, |s| s.name_frequencies(&options))
}

#[tauri::command]
pub fn calendar_person_list(
    root: Option<i64>,
    order: ListOrder,
    state: State<AppState>,
) -> Result<PersonList, UiError> {
    read_tree(&state, |s| s.person_list(root, order))
}

/// Uloží dokument (seznam, statistiku, kalendář) jako PDF.
#[tauri::command]
pub async fn calendar_save_pdf(doc: PdfDocument, path: String) -> Result<(), UiError> {
    let data = document_pdf(&doc)?;
    write(&path, &data)
}

/// Stránky `from..from + count` dokumentu jako obrázky pro náhled (viz [`page_preview::response`]).
#[tauri::command]
pub async fn calendar_pdf_pages(
    doc: PdfDocument,
    from: usize,
    count: usize,
    scale: f32,
) -> Result<tauri::ipc::Response, UiError> {
    tauri::async_runtime::spawn_blocking(move || {
        let pages = layout_pages(&doc);
        let to = pages.len().min(from + count);
        let part = pages.get(from..to).unwrap_or_default();
        page_preview::response(part, to < pages.len(), scale, &|_| None)
    })
    .await
    .map_err(|e| ui_error(e.to_string()))?
}

/// Vytvoří PDF do dočasné složky a otevře ho v prohlížeči PDF, odkud se vytiskne.
#[tauri::command]
pub async fn calendar_print_pdf(doc: PdfDocument, app: tauri::AppHandle) -> Result<(), UiError> {
    let data = document_pdf(&doc)?;
    let io = |e: std::io::Error| ui_error(atavia_core::tr!("app.print_failed", detail = e));
    let dir = std::env::temp_dir().join("atavia-tisk");
    std::fs::create_dir_all(&dir).map_err(io)?;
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
    let name = match name.trim() {
        "" => "Atavia",
        n => n,
    };
    let path = dir.join(format!("{name}.pdf"));
    std::fs::write(&path, data).map_err(io)?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| ui_error(atavia_core::tr!("app.pdf_open_failed", detail = e)))
}

fn parse(text: &str) -> Result<Ymd, UiError> {
    Ymd::parse(text)
        .ok_or_else(|| ui_error(atavia_core::tr!("app.incomplete_date", text = text.trim())))
}

/// Kalkulačka dat: údaje o dni (den v týdnu …).
#[tauri::command]
pub fn date_info(date: String) -> Result<DateInfo, UiError> {
    Ok(DateInfo::of(parse(&date)?))
}

/// Kalkulačka dat: rozdíl dvou dat.
#[tauri::command]
pub fn date_difference(from: String, to: String) -> Result<DateDifference, UiError> {
    Ok(difference(parse(&from)?, parse(&to)?))
}

/// Kalkulačka dat: datum plus (minus) roky, měsíce a dny.
#[tauri::command]
pub fn date_add(date: String, years: i64, months: i64, days: i64) -> Result<DateInfo, UiError> {
    let result = add_span(parse(&date)?, years, months, days)
        .ok_or_else(|| ui_error(atavia_core::tr!("app.out_of_calendar")))?;
    Ok(DateInfo::of(result))
}
