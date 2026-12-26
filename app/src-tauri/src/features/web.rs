//! Export rodokmenu jako webové stránky a tabulky.

use std::cell::Cell;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use atavia_core::web::{self, ColumnInfo, Delimiter, Table, TableOptions};
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{Manager, State};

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

use atavia_core::web::site::{
    Field, Privacy, Profile, Progress, Protection, Step, Target, Theme, survey,
};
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

/// Postup ukládání webu pro ukazatel v okně.
#[derive(Clone, Serialize)]
pub struct WebExportProgress {
    step: Step,
    /// Hotový díl celé práce (0 až 1).
    part: f64,
}

/// Číslo ukládání, které má skončit (tlačítko Zrušit).
static CANCELLED: AtomicU32 = AtomicU32::new(0);

/// Zruší ukládání s číslem `job`. Do složky se nezapíše nic, dokud není celý web připravený.
#[tauri::command]
pub fn web_export_cancel(job: u32) {
    CANCELLED.store(job, Ordering::Relaxed);
}

/// Pustí `work` mimo hlavní vlákno s ukazatelem postupu; `None` = zrušeno.
async fn with_progress<T: Send + 'static>(
    job: u32,
    steps: Vec<Step>,
    channel: Channel<WebExportProgress>,
    work: impl FnOnce(&Progress) -> Result<T, UiError> + Send + 'static,
) -> Result<Option<T>, UiError> {
    tauri::async_runtime::spawn_blocking(move || {
        let sent = Cell::new(None);
        let stopped = Cell::new(false);
        let report = |step: Step, part: f64| {
            // oknu stačí celá procenta
            let now = (step, (part * 100.0) as u32);
            if sent.replace(Some(now)) != Some(now) {
                let _ = channel.send(WebExportProgress { step, part });
            }
            if CANCELLED.load(Ordering::Relaxed) == job {
                stopped.set(true);
            }
            !stopped.get()
        };
        match work(&Progress::new(&steps, &report)) {
            Ok(done) => Ok(Some(done)),
            Err(_) if stopped.get() => Ok(None),
            Err(e) => Err(e),
        }
    })
    .await
    .map_err(|e| ui_error(e.to_string()))?
}

/// Co je ve vybrané složce: cizí soubory, které by uložení webu přepsalo, a volná podsložka.
#[tauri::command]
pub async fn web_export_target(path: String) -> Result<Target, UiError> {
    survey(Path::new(&path)).map_err(|e| ui_error(atavia_core::tr!("app.web_failed", detail = e)))
}

/// Uloží web do složky, jako archiv ZIP (`zip` = true, `path` je soubor), nebo jako jediný
/// soubor HTML pro mobil (`single` = true, `path` je soubor). S `protection` web zaheslovaný.
/// `None` = uživatel ukládání zrušil.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn web_export_save(
    options: SiteOptions,
    path: String,
    zip: bool,
    single: Option<bool>,
    protection: Option<Protection>,
    job: u32,
    progress: Channel<WebExportProgress>,
    app: tauri::AppHandle,
) -> Result<Option<WebExportResult>, UiError> {
    let single = single.unwrap_or(false);
    let mut steps = vec![Step::Media, Step::Pages];
    if single {
        steps.push(Step::Pack);
    }
    if protection.is_some() {
        steps.push(Step::Encrypt);
    }
    if zip {
        steps.push(Step::Pack);
    }
    steps.push(Step::Write);
    with_progress(job, steps, progress, move |progress| {
        let site = read_tree(&app.state::<AppState>(), |s| {
            web::generate_with(s, &options, progress)
        })?;
        let target = Path::new(&path);
        let io = |e: std::io::Error| ui_error(atavia_core::tr!("app.web_failed", detail = e));
        let site = match &protection {
            Some(p) if !single => site.protected_with(p, progress).map_err(io)?,
            _ => site,
        };
        let index = if single {
            let html = match &protection {
                Some(p) => site.to_protected_single_html_with(&options, p, progress),
                None => site.to_single_html_with(&options, progress),
            }
            .map_err(io)?;
            progress.at(Step::Write, 0, 1).map_err(io)?;
            write_file(&path, &html)?;
            Some(path.clone())
        } else if zip {
            // název složky je po nahrání vidět v adrese, zaheslovaný web proto nenese jméno rodokmenu
            let folder = target
                .file_stem()
                .filter(|_| protection.is_none())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "web".into());
            let data = site.to_zip_with(&folder, progress).map_err(io)?;
            progress.at(Step::Write, 0, 1).map_err(io)?;
            write_file(&path, &data)?;
            None
        } else {
            site.write_dir_with(target, progress).map_err(io)?;
            Some(target.join("index.html").to_string_lossy().into_owned())
        };
        Ok(WebExportResult {
            people: site.people,
            media: site.media,
            index,
        })
    })
    .await
}

/// Náhled: web se vytvoří v dočasné složce a otevře v prohlížeči.
#[tauri::command]
pub async fn web_export_preview(
    options: SiteOptions,
    job: u32,
    progress: Channel<WebExportProgress>,
    app: tauri::AppHandle,
) -> Result<(), UiError> {
    let handle = app.clone();
    let steps = vec![Step::Media, Step::Pages, Step::Write];
    let index = with_progress(job, steps, progress, move |progress| {
        let site = read_tree(&handle.state::<AppState>(), |s| {
            web::generate_with(s, &options, progress)
        })?;
        let dir = std::env::temp_dir().join("atavia-nahled-webu");
        let _ = std::fs::remove_dir_all(&dir);
        site.write_dir_with(&dir, progress)
            .map_err(|e| ui_error(atavia_core::tr!("app.preview_failed", detail = e)))?;
        Ok(dir.join("index.html"))
    })
    .await?;
    match index {
        Some(page) => open_page(&app, &page.to_string_lossy()),
        None => Ok(()),
    }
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
