//! Fotky, dokumenty, soubory, portréty a spojování rodokmenů.

use std::path::{Path, PathBuf};

use atavia_core::Store;
use atavia_core::media::gallery::MediaPersons;
use atavia_core::media::same::FileCheck;
use atavia_core::media::shrink::LoadedImage;
use atavia_core::media::{MediaEdit, MediaItem, NewMedia, PathFix, paths};
use atavia_core::{PersonRef, safety};
use serde::Serialize;
use tauri::{Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::{AppState, Edited, UiError, mutate, read_tree, ui_error};

/// Detail média: údaje a osoby, které ho mají.
#[derive(Serialize)]
pub(crate) struct MediaDetail {
    item: MediaItem,
    persons: Vec<PersonRef>,
    portraits: Vec<PersonRef>,
}

#[tauri::command]
pub(crate) fn media_of_person(
    person: i64,
    state: State<AppState>,
) -> Result<Vec<MediaItem>, UiError> {
    read_tree(&state, |s| s.person_media(person))
}

#[tauri::command]
pub(crate) fn media_all(state: State<AppState>) -> Result<Vec<MediaItem>, UiError> {
    read_tree(&state, |s| s.all_media())
}

/// Kdo je na kterém médiu (galerie všech fotek a souborů).
#[tauri::command]
pub(crate) fn media_persons(state: State<AppState>) -> Result<Vec<MediaPersons>, UiError> {
    read_tree(&state, |s| s.media_persons())
}

#[tauri::command]
pub(crate) fn media_detail(id: i64, state: State<AppState>) -> Result<MediaDetail, UiError> {
    read_tree(&state, |s| {
        let item = s
            .media_item(id)?
            .ok_or_else(|| atavia_core::StoreError::Invalid(atavia_core::tr!("app.media_gone")))?;
        let (persons, portraits) = s.media_people(id)?;
        Ok(MediaDetail {
            item,
            persons,
            portraits,
        })
    })
}

#[tauri::command]
pub(crate) fn media_add(
    person: Option<i64>,
    files: Vec<NewMedia>,
    state: State<AppState>,
) -> Result<Edited<Vec<i64>>, UiError> {
    mutate(&state, |s| s.add_media(person, &files))
}

/// Které z vybraných souborů už v rodokmenu jsou (okno vložení to řekne předem).
#[tauri::command]
pub(crate) fn media_check(
    paths: Vec<String>,
    link: bool,
    person: Option<i64>,
    state: State<AppState>,
) -> Result<Vec<FileCheck>, UiError> {
    read_tree(&state, |s| s.check_files(&paths, link, person))
}

#[tauri::command]
pub(crate) fn media_update(
    id: i64,
    data: MediaEdit,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.update_media(id, &data))
}

#[tauri::command]
pub(crate) fn media_assign(
    media: Vec<i64>,
    persons: Vec<i64>,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.assign_media(&media, &persons))
}

#[tauri::command]
pub(crate) fn media_unassign(
    media: i64,
    person: i64,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.unassign_media(media, person))
}

/// Změní portrét osoby přímo z karty (Změnit, Z fotek v rodokmenu, Odebrat).
#[tauri::command]
pub(crate) fn media_set_portrait(
    person: i64,
    change: atavia_core::media::PortraitChange,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.set_portrait(person, &change))
}

#[tauri::command]
pub(crate) fn media_delete(ids: Vec<i64>, state: State<AppState>) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.delete_media(&ids))
}

#[tauri::command]
pub(crate) fn media_reorder(
    person: i64,
    order: Vec<i64>,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.reorder_media(person, &order))
}

/// Přepojí soubor a navrhne, jak najít i další chybějící soubory.
#[tauri::command]
pub(crate) fn media_relink(
    id: i64,
    path: String,
    state: State<AppState>,
) -> Result<Edited<Option<PathFix>>, UiError> {
    mutate(&state, |s| {
        let old = s.media_item(id)?.and_then(|m| m.linked_path);
        s.relink_media(id, &path)?;
        match old {
            Some(old) => s.suggest_path_fix(&old, &path),
            None => Ok(None),
        }
    })
}

#[tauri::command]
pub(crate) fn media_replace_paths(
    from: String,
    to: String,
    state: State<AppState>,
) -> Result<Edited<usize>, UiError> {
    mutate(&state, |s| s.replace_media_paths(&from, &to))
}

#[tauri::command]
pub(crate) fn media_embed(ids: Vec<i64>, state: State<AppState>) -> Result<Edited<usize>, UiError> {
    mutate(&state, |s| s.embed_media(&ids))
}

/// Obsah média a přípona: uložený v rodokmenu, nebo odkazovaný soubor.
fn content(s: &Store, id: i64) -> Result<(Vec<u8>, String), UiError> {
    if let Some(c) = s.media_content(id)? {
        return Ok((c.data, c.file_type));
    }
    let path = s
        .media_linked_path(id)?
        .ok_or_else(|| ui_error(atavia_core::tr!("app.media_gone")))?;
    let data = std::fs::read(&path).map_err(|e| {
        ui_error(atavia_core::tr!(
            "app.cannot_open_path",
            path = path,
            detail = e
        ))
    })?;
    Ok((data, atavia_core::media::extension(&path)))
}

/// Uloží fotku nebo soubor na disk.
#[tauri::command]
pub(crate) fn media_save(id: i64, path: String, state: State<AppState>) -> Result<(), UiError> {
    let (data, _) = read_tree(&state, |s| Ok(content(s, id)))??;
    safety::write_bytes_atomic(Path::new(&path), &data)
        .map_err(|e| ui_error(atavia_core::tr!("app.save_failed", detail = e)))
}

/// Bezpečný název souboru pro dočasnou kopii.
fn safe_name(title: &str) -> String {
    let name: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_.()".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let name = name.trim().trim_matches('.').to_string();
    if name.is_empty() {
        "soubor".into()
    } else {
        name
    }
}

/// Otevře fotku nebo soubor v programu, který ho v systému otevírá.
/// Soubor uložený v rodokmenu se nejdřív zkopíruje do dočasné složky.
#[tauri::command]
pub(crate) fn media_open(
    id: i64,
    app: tauri::AppHandle,
    state: State<AppState>,
) -> Result<(), UiError> {
    let target: PathBuf = read_tree(&state, |s| {
        let Some(item) = s.media_item(id)? else {
            return Ok(Err(ui_error(atavia_core::tr!("app.media_gone"))));
        };
        if let (false, Some(p)) = (item.embedded, &item.linked_path) {
            return Ok(Ok(PathBuf::from(p)));
        }
        let Some(c) = s.media_content(id)? else {
            return Ok(Err(ui_error(atavia_core::tr!("app.media_empty"))));
        };
        let dir = std::env::temp_dir().join("atavia-soubory");
        let ext = if c.file_type.is_empty() {
            String::new()
        } else {
            format!(".{}", c.file_type)
        };
        let path = dir.join(format!("{id}-{}{ext}", safe_name(&item.title)));
        Ok(std::fs::create_dir_all(&dir)
            .and_then(|()| std::fs::write(&path, &c.data))
            .map(|()| path)
            .map_err(|e| ui_error(atavia_core::tr!("app.file_prepare_failed", detail = e))))
    })??;
    if !target.exists() {
        return Err(ui_error(atavia_core::tr!(
            "app.file_missing",
            path = target.display()
        )));
    }
    app.opener()
        .open_path(target.to_string_lossy(), None::<&str>)
        .map_err(|e| ui_error(atavia_core::tr!("app.file_open_failed", detail = e)))
}

/// Náhled obrázku z disku (např. nově vybraného portrétu před uložením osoby).
#[tauri::command]
pub(crate) fn file_preview(path: String) -> Result<tauri::ipc::Response, UiError> {
    let ext = atavia_core::media::extension(&path);
    if !atavia_core::media::is_image(&ext) {
        return Err(ui_error(atavia_core::tr!(
            "app.not_image",
            name = paths::file_name(&path)
        )));
    }
    std::fs::read(&path)
        .map(tauri::ipc::Response::new)
        .map_err(|e| ui_error(atavia_core::tr!("app.file_read_failed", detail = e)))
}

// ───────────────────────── spojování rodokmenů ─────────────────────────

use atavia_core::media::merge::{
    MatchOptions, MergeChoices, MergeConflict, MergePairs, MergeProposal, MergeReport, OtherTree,
    load_other,
};
use std::sync::Mutex;

/// Druhý rodokmen otevřený v průvodci spojením.
struct MergeSession {
    other: OtherTree,
    name: String,
    /// Velké obrázky převedené na JPG; použijí se, když s tím uživatel souhlasí.
    images: Vec<LoadedImage>,
}

static MERGE: Mutex<Option<MergeSession>> = Mutex::new(None);

fn with_session<T>(f: impl FnOnce(&MergeSession) -> Result<T, UiError>) -> Result<T, UiError> {
    let guard = MERGE.lock().expect("zámek spojování");
    let session = guard
        .as_ref()
        .ok_or_else(|| ui_error(atavia_core::tr!("app.other_tree_closed")))?;
    f(session)
}

#[derive(Serialize)]
pub(crate) struct MergeStart {
    name: String,
    proposal: MergeProposal,
    /// Osoby se poznávají podle ID (u souboru GEDCOM s čísly osob samo).
    same_ident: bool,
    /// Soubor GEDCOM odkazuje na obrázky na disku; jde vybrat, zda je vložit.
    links: bool,
    /// Co se ze souboru GEDCOM nepřevzalo.
    warnings: Vec<String>,
}

/// Otevře druhý rodokmen a navrhne shodné osoby.
#[tauri::command]
pub(crate) fn merge_open(
    path: String,
    password: Option<String>,
    mut options: MatchOptions,
    state: State<AppState>,
) -> Result<MergeStart, UiError> {
    let file = Path::new(&path);
    let open_path = {
        let guard = state.tree.lock().expect("zámek stavu");
        guard.as_ref().and_then(|t| t.path.clone())
    };
    if open_path.as_deref().is_some_and(|p| p == file) {
        return Err(ui_error(atavia_core::tr!("app.same_tree")));
    }
    let password = password.as_deref().filter(|p| !p.is_empty());
    let mut other = load_other(file, password, false)?;
    options.same_ident |= read_tree(&state, |s| other.ids_match(s))?;
    let warnings = std::mem::take(&mut other.warnings);
    let name = file
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let proposal = read_tree(&state, |s| s.merge_proposal(&other.store, options))?;
    let links = other.has_links()?;
    *MERGE.lock().expect("zámek spojování") = Some(MergeSession {
        other,
        name: name.clone(),
        images: Vec::new(),
    });
    Ok(MergeStart {
        name,
        proposal,
        same_ident: options.same_ident,
        links,
        warnings,
    })
}

/// Znovu navrhne shodné osoby (po změně voleb).
#[tauri::command]
pub(crate) fn merge_proposal(
    options: MatchOptions,
    state: State<AppState>,
) -> Result<MergeProposal, UiError> {
    with_session(|m| read_tree(&state, |s| s.merge_proposal(&m.other.store, options)))
}

fn pairs_of(pairs: Vec<(i64, i64)>) -> MergePairs {
    pairs.into_iter().collect()
}

#[tauri::command]
pub(crate) fn merge_conflicts(
    pairs: Vec<(i64, i64)>,
    state: State<AppState>,
) -> Result<Vec<MergeConflict>, UiError> {
    let pairs = pairs_of(pairs);
    with_session(|m| read_tree(&state, |s| s.merge_conflicts(&m.other.store, &pairs)))
}

/// Snímky, které má soubor GEDCOM odebrat od zápisů nebo vyměnit.
#[tauri::command]
pub(crate) fn merge_images(
    state: State<AppState>,
) -> Result<atavia_core::media::merge_images::ImagePlan, UiError> {
    with_session(|m| read_tree(&state, |s| s.merge_images(&m.other.store)))
}

/// Obrázek z druhého rodokmenu (pro porovnání portrétů).
#[tauri::command]
pub(crate) fn merge_media(id: i64) -> Result<tauri::ipc::Response, UiError> {
    with_session(|m| {
        let (data, _) = content(&m.other.store, id)?;
        Ok(tauri::ipc::Response::new(data))
    })
}

/// Velký obrázek ze souboru GEDCOM pro dotaz, zda ho uložit jako JPG.
#[derive(Serialize)]
pub(crate) struct ImageSaving {
    name: String,
    before: u64,
    after: u64,
}

pub(crate) fn image_savings(images: &[LoadedImage]) -> Vec<ImageSaving> {
    images
        .iter()
        .map(|i| ImageSaving {
            name: i.name.clone(),
            before: i.saving.before,
            after: i.saving.after,
        })
        .collect()
}

/// Velké obrázky ze souboru GEDCOM, které by se vložily a jdou uložit úsporněji jako JPG.
/// Převod trvá, běží proto mimo hlavní vlákno.
#[tauri::command]
pub(crate) async fn merge_savings(
    media_as_links: bool,
    app: tauri::AppHandle,
) -> Result<Vec<ImageSaving>, UiError> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = MERGE.lock().expect("zámek spojování");
        let session = guard
            .as_mut()
            .ok_or_else(|| ui_error(atavia_core::tr!("app.other_tree_closed")))?;
        session.other.keep_links(media_as_links)?;
        session.images = read_tree(&app.state::<AppState>(), |s| session.other.shrinkable(s))?;
        Ok(image_savings(&session.images))
    })
    .await
    .map_err(|e| ui_error(e.to_string()))?
}

/// Spojí rodokmeny podle dvojic a voleb; jeden krok historie (Zpět ho vrátí celý).
/// Těsně předtím se rodokmen zálohuje, protože Zpět funguje jen do zavření programu. Na zálohu
/// se čeká, proto příkaz běží mimo hlavní vlákno.
#[tauri::command(async)]
pub(crate) fn merge_apply(
    pairs: Vec<(i64, i64)>,
    choices: MergeChoices,
    media_as_links: bool,
    shrink: Option<bool>,
    app: tauri::AppHandle,
    state: State<AppState>,
) -> Result<Edited<MergeReport>, UiError> {
    let pairs = pairs_of(pairs);
    let mut guard = MERGE.lock().expect("zámek spojování");
    let session = guard
        .as_ref()
        .ok_or_else(|| ui_error(atavia_core::tr!("app.other_tree_closed")))?;
    session.other.keep_links(media_as_links)?;
    let images: &[LoadedImage] = match shrink {
        Some(true) => &session.images,
        _ => &[],
    };
    session.other.shrink(images)?;
    crate::backup_now(&app, &state);
    let result = crate::mutate_existing(&state, |s| {
        s.merge_from(&session.other.store, &pairs, &choices, &session.name)
    })?;
    *guard = None;
    Ok(result)
}

#[tauri::command]
pub(crate) fn merge_close() {
    *MERGE.lock().expect("zámek spojování") = None;
}
