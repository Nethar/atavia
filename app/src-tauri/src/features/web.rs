//! Export rodokmenu jako webové stránky a tabulky.

use std::path::Path;

use atavia_core::web::{self, ColumnInfo, Delimiter, Table, TableOptions};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::{AppState, UiError, read_tree, read_tree_bg, ui_error};

fn write_file(path: &str, data: &[u8]) -> Result<(), UiError> {
    atavia_core::safety::write_bytes_atomic(Path::new(path), data)
        .map_err(|e| ui_error(atavia_core::tr!("app.save_failed", detail = e)))
}

/// Skupiny rodokmenu pro výběr exportovaných osob.
#[tauri::command]
pub fn export_groups(state: State<AppState>) -> Result<Vec<String>, UiError> {
    read_tree(&state, web::group_names)
}

/// Sloupce, které lze dát do tabulky.
#[tauri::command]
pub fn table_export_columns(state: State<AppState>) -> Result<Vec<ColumnInfo>, UiError> {
    read_tree(&state, web::columns)
}

#[derive(Serialize)]
pub struct TablePreview {
    table: Table,
    /// Počet všech vybraných osob (náhled ukazuje jen začátek).
    total: usize,
}

/// Náhled tabulky: prvních několik řádků a počet osob. Karty se čtou jen pro řádky náhledu.
#[tauri::command]
pub async fn table_export_preview(
    options: TableOptions,
    app: tauri::AppHandle,
) -> Result<TablePreview, UiError> {
    read_tree_bg(app, move |s| {
        let (table, total) = web::table_preview(s, &options, Some(PREVIEW_ROWS))?;
        Ok(TablePreview { table, total })
    })
    .await
}

/// Kolik osob ukazuje náhled tabulky.
const PREVIEW_ROWS: usize = 30;

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum TableFormat {
    Csv,
    Xlsx,
}

/// Uloží tabulku jako CSV nebo XLSX. Vrací počet osob.
#[tauri::command]
pub async fn table_export_save(
    options: TableOptions,
    format: TableFormat,
    delimiter: Option<Delimiter>,
    sheet_name: Option<String>,
    path: String,
    app: tauri::AppHandle,
) -> Result<usize, UiError> {
    let header = options.header;
    let table = read_tree_bg(app, move |s| web::build_table(s, &options, None)).await?;
    let data = match format {
        TableFormat::Csv => table.to_csv(delimiter.unwrap_or_default(), header),
        TableFormat::Xlsx => table
            .to_xlsx(header, sheet_name.as_deref().unwrap_or("Osoby"))
            .map_err(|e| ui_error(atavia_core::tr!("app.table_failed", detail = e)))?,
    };
    write_file(&path, &data)?;
    Ok(table.rows.len())
}

// ── webové stránky ──

use atavia_core::web::site::{Field, Privacy, Profile, Protection, Theme};
use atavia_core::web::{SiteOptions, SiteSummary};
use tauri_plugin_opener::OpenerExt;

#[derive(Serialize)]
pub struct Choice<T> {
    id: T,
    label: &'static str,
}

#[derive(Serialize)]
pub struct ProfileChoice {
    id: Profile,
    label: &'static str,
    privacy: Privacy,
}

/// Nabídky okna exportu webu: profily soukromí, druhy údajů a vzhledy.
#[derive(Serialize)]
pub struct WebExportChoices {
    profiles: Vec<ProfileChoice>,
    fields: Vec<Choice<Field>>,
    themes: Vec<Choice<Theme>>,
}

#[tauri::command]
pub fn web_export_choices() -> WebExportChoices {
    WebExportChoices {
        profiles: Profile::ALL
            .iter()
            .map(|&p| ProfileChoice {
                id: p,
                label: p.label(),
                privacy: p.privacy(),
            })
            .collect(),
        fields: Field::ALL
            .iter()
            .map(|&f| Choice {
                id: f,
                label: f.label(),
            })
            .collect(),
        themes: Theme::ALL
            .iter()
            .map(|&t| Choice {
                id: t,
                label: t.label(),
            })
            .collect(),
    }
}

/// Kolik osob, souborů a stránek web bude mít.
#[tauri::command]
pub async fn web_export_summary(
    options: SiteOptions,
    state: State<'_, AppState>,
) -> Result<SiteSummary, UiError> {
    read_tree(&state, |s| web::summary(s, &options))
}

/// Úvodní stránka webu pro náhledy motivů.
#[tauri::command]
pub async fn web_export_home(
    options: SiteOptions,
    app: tauri::AppHandle,
) -> Result<String, UiError> {
    read_tree_bg(app, move |s| web::home_preview(s, &options)).await
}

#[derive(Serialize)]
pub struct WebExportResult {
    people: usize,
    media: usize,
    /// Hlavní stránka (u exportu do složky), aby ji šlo otevřít.
    index: Option<String>,
}

/// Uloží web do složky, jako archiv ZIP (`zip` = true, `path` je soubor), nebo jako jediný
/// soubor HTML pro mobil (`single` = true, `path` je soubor). S `protection` web zaheslovaný.
#[tauri::command]
pub async fn web_export_save(
    options: SiteOptions,
    path: String,
    zip: bool,
    single: Option<bool>,
    protection: Option<Protection>,
    state: State<'_, AppState>,
) -> Result<WebExportResult, UiError> {
    let site = read_tree(&state, |s| web::generate(s, &options))?;
    let target = Path::new(&path);
    let io = |e: std::io::Error| ui_error(atavia_core::tr!("app.web_failed", detail = e));
    let site = match &protection {
        Some(p) if !single.unwrap_or(false) => site.protected(p).map_err(io)?,
        _ => site,
    };
    let index = if single.unwrap_or(false) {
        let html = match &protection {
            Some(p) => site.to_protected_single_html(&options, p).map_err(io)?,
            None => site.to_single_html(&options),
        };
        write_file(&path, &html)?;
        Some(path.clone())
    } else if zip {
        // název složky je po nahrání vidět v adrese, zaheslovaný web proto nenese jméno rodokmenu
        let folder = target
            .file_stem()
            .filter(|_| protection.is_none())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "web".into());
        write_file(&path, &site.to_zip(&folder).map_err(io)?)?;
        None
    } else {
        site.write_dir(target).map_err(io)?;
        Some(target.join("index.html").to_string_lossy().into_owned())
    };
    Ok(WebExportResult {
        people: site.people,
        media: site.media,
        index,
    })
}

/// Náhled: web se vytvoří v dočasné složce a otevře v prohlížeči.
#[tauri::command]
pub async fn web_export_preview(
    options: SiteOptions,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), UiError> {
    let site = read_tree(&state, |s| web::generate(s, &options))?;
    let dir = std::env::temp_dir().join("atavia-nahled-webu");
    let _ = std::fs::remove_dir_all(&dir);
    site.write_dir(&dir)
        .map_err(|e| ui_error(atavia_core::tr!("app.preview_failed", detail = e)))?;
    open_page(&app, &dir.join("index.html").to_string_lossy())
}

/// Otevře hlavní stránku uloženého webu v prohlížeči.
#[tauri::command]
pub fn web_export_open(path: String, app: tauri::AppHandle) -> Result<(), UiError> {
    open_page(&app, &path)
}

fn open_page(app: &tauri::AppHandle, path: &str) -> Result<(), UiError> {
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| ui_error(atavia_core::tr!("app.page_open_failed", detail = e)))
}
