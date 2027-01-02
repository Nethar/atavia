//! Rozšířené hledání, skupiny, hromadné úpravy a mazání, kontrola rodokmenu.

use std::sync::atomic::{AtomicU64, Ordering};

use atavia_core::check::TreeIssue;
use atavia_core::living::suspect::NotLivingReport;
use atavia_core::search::groups::{FieldValue, FillReport};
use atavia_core::search::{
    Cutoff, DetailQuery, DuplicatePair, Expand, FillField, GroupFill, GroupId, GroupInfo,
    PersonMergePreview, QuickHit, SearchResult,
};
use tauri::State;

use crate::{
    AppState, Edited, TreeOverview, UiError, mutate, read_tree, read_tree_bg, replace_tree,
};

/// Číslo posledního podrobného hledání; starší se podle něj přeruší.
static DETAIL: AtomicU64 = AtomicU64::new(0);

/// Podrobné hledání při psaní. `None` = mezitím přišel novější dotaz. Bez dotazu jen přeruší
/// běžící hledání.
#[tauri::command]
pub(crate) async fn detail_search(
    seq: u64,
    query: Option<DetailQuery>,
    app: tauri::AppHandle,
) -> Result<Option<SearchResult>, UiError> {
    DETAIL.store(seq, Ordering::Relaxed);
    let Some(query) = query else {
        return Ok(None);
    };
    read_tree_bg(app, move |s| {
        s.detail_search(&query, &|| DETAIL.load(Ordering::Relaxed) != seq)
    })
    .await
}

/// Číslo posledního dotazu z rychlého skoku; starší hledání se podle něj přeruší.
static QUICK: AtomicU64 = AtomicU64::new(0);

/// Hledání ve všech údajích při psaní v rychlém skoku. `None` = mezitím přišel novější
/// dotaz. Prázdný text jen přeruší běžící hledání (okno se zavřelo).
#[tauri::command]
pub(crate) async fn quick_search(
    seq: u64,
    text: String,
    limit: usize,
    long_texts: bool,
    app: tauri::AppHandle,
) -> Result<Option<Vec<QuickHit>>, UiError> {
    QUICK.store(seq, Ordering::Relaxed);
    if text.trim().is_empty() {
        return Ok(None);
    }
    read_tree_bg(app, move |s| {
        s.quick_search(&text, limit, long_texts, &|| {
            QUICK.load(Ordering::Relaxed) != seq
        })
    })
    .await
}

/// Místo narození a otec pro seznam osob vlevo (hledání, stejnojmenné osoby).
#[tauri::command]
pub(crate) fn list_extras(
    state: State<AppState>,
) -> Result<Vec<atavia_core::search::list_extras::ListExtra>, UiError> {
    read_tree(&state, |s| s.list_extras())
}

#[tauri::command]
pub(crate) fn list_groups(state: State<AppState>) -> Result<Vec<GroupInfo>, UiError> {
    read_tree(&state, |s| s.groups())
}

#[tauri::command]
pub(crate) fn group_members(id: GroupId, state: State<AppState>) -> Result<Vec<i64>, UiError> {
    read_tree(&state, |s| s.group_members(id))
}

#[tauri::command]
pub(crate) fn create_group(
    name: String,
    state: State<AppState>,
) -> Result<Edited<GroupId>, UiError> {
    mutate(&state, |s| s.create_group(&name))
}

#[tauri::command]
pub(crate) fn copy_group(
    id: GroupId,
    name: String,
    state: State<AppState>,
) -> Result<Edited<GroupId>, UiError> {
    mutate(&state, |s| s.copy_group(id, &name))
}

#[tauri::command]
pub(crate) fn rename_group(
    id: GroupId,
    name: String,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.rename_group(id, &name))
}

#[tauri::command]
pub(crate) fn delete_group(id: GroupId, state: State<AppState>) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.delete_group(id))
}

#[tauri::command]
pub(crate) fn clear_group(id: GroupId, state: State<AppState>) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.clear_group(id))
}

#[tauri::command]
pub(crate) fn set_group_member(
    id: GroupId,
    person: i64,
    member: bool,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.set_group_member(id, person, member))
}

#[tauri::command]
pub(crate) fn fill_group(
    id: GroupId,
    how: GroupFill,
    state: State<AppState>,
) -> Result<Edited<usize>, UiError> {
    mutate(&state, |s| s.fill_group(id, &how))
}

#[tauri::command]
pub(crate) fn set_group_locked(
    id: GroupId,
    locked: bool,
    state: State<AppState>,
) -> Result<Edited<usize>, UiError> {
    mutate(&state, |s| s.set_group_locked(id, locked))
}

/// Nová skupina rovnou s vybranými osobami (jeden krok historie).
#[tauri::command]
pub(crate) fn create_group_with(
    name: String,
    persons: Vec<i64>,
    state: State<AppState>,
) -> Result<Edited<GroupId>, UiError> {
    mutate(&state, |s| s.create_group_with(&name, &persons))
}

/// Hromadné vyplnění údaje vybraným osobám (`persons`), jinak skupině
/// (`group` prázdné = všem osobám).
#[tauri::command]
pub(crate) fn fill_field(
    group: Option<GroupId>,
    persons: Option<Vec<i64>>,
    field: FillField,
    value: String,
    only_empty: Option<bool>,
    state: State<AppState>,
) -> Result<Edited<FillReport>, UiError> {
    mutate(&state, |s| match &persons {
        Some(ids) => s.fill_field_persons(ids, field, &value, only_empty.unwrap_or(false)),
        None => s.fill_field(group, field, &value),
    })
}

/// Dosavadní hodnoty údaje (náhled Hromadných úprav).
#[tauri::command]
pub(crate) async fn field_values(
    field: FillField,
    app: tauri::AppHandle,
) -> Result<Vec<FieldValue>, UiError> {
    read_tree_bg(app, move |s| s.field_values(field)).await
}

#[tauri::command]
pub(crate) async fn unconnected_persons(app: tauri::AppHandle) -> Result<Vec<i64>, UiError> {
    read_tree_bg(app, |s| s.unconnected_persons()).await
}

/// Osoby, kterých se týkaly poslední úpravy, od nejnovější.
#[tauri::command]
pub(crate) async fn recently_edited(app: tauri::AppHandle) -> Result<Vec<i64>, UiError> {
    read_tree_bg(app, |s| Ok(s.recently_edited(RECENT_LIMIT))).await
}
/// Kolik naposledy upravených osob seznam nabídne.
const RECENT_LIMIT: usize = 100;

#[tauri::command]
pub(crate) fn expand_selection(
    ids: Vec<i64>,
    how: Expand,
    state: State<AppState>,
) -> Result<Vec<i64>, UiError> {
    read_tree(&state, |s| s.expand_selection(&ids, how))
}

/// Co se výběrem ztratí: chybějící příbuzní a nepropojené části.
#[tauri::command]
pub(crate) async fn selection_cutoff(
    ids: Vec<i64>,
    app: tauri::AppHandle,
) -> Result<Cutoff, UiError> {
    read_tree_bg(app, move |s| s.selection_cutoff(&ids)).await
}

/// Smaže vybrané osoby jedním krokem historie.
#[tauri::command]
pub(crate) fn delete_persons(
    ids: Vec<i64>,
    state: State<AppState>,
) -> Result<Edited<usize>, UiError> {
    mutate(&state, |s| s.delete_persons(&ids))
}

/// Nový rodokmen z vybraných osob uložený do `save_to`; nahradí otevřený rodokmen v okně.
#[tauri::command]
pub(crate) fn extract_tree(
    ids: Vec<i64>,
    save_to: String,
    app: tauri::AppHandle,
    state: State<AppState>,
) -> Result<TreeOverview, UiError> {
    let target = crate::save_target(save_to, &state)?;
    crate::features::last_person::write_open(&state);
    let store = read_tree(&state, |s| {
        let name = s.meta("name")?.unwrap_or_else(|| "Rodokmen".into());
        let part = s.extract(&ids)?;
        part.set_meta("name", &atavia_core::tr!("app.selection_name", name = name))?;
        let first = part.person_ids()?.first().copied();
        if let Some(first) = first {
            let active = s.meta("active_person")?.and_then(|a| a.parse::<i64>().ok());
            let keep = active.filter(|a| ids.contains(a)).unwrap_or(first);
            part.set_meta("active_person", &keep.to_string())?;
        }
        Ok(part)
    })?;
    replace_tree(store, None, target, &app, &state)
}

/// Kontrola celého rodokmenu.
#[tauri::command]
pub(crate) async fn check_tree(app: tauri::AppHandle) -> Result<Vec<TreeIssue>, UiError> {
    read_tree_bg(app, |s| s.check_tree()).await
}

/// Údaje, které na sebe v souboru správně nenavazují, a zápisy jiných programů.
#[derive(serde::Serialize)]
pub(crate) struct FileReport {
    broken: Vec<atavia_core::links::BrokenLink>,
    outside: Vec<atavia_core::outside::OutsideChange>,
    version: &'static str,
}

/// Kontrola souboru rodokmenu po otevření.
#[tauri::command]
pub(crate) async fn check_file(app: tauri::AppHandle) -> Result<FileReport, UiError> {
    read_tree_bg(app, |s| {
        Ok(FileReport {
            broken: s.broken_links()?,
            outside: s.outside_changes()?,
            version: env!("CARGO_PKG_VERSION"),
        })
    })
    .await
}

/// Odškrtne „žijící“ u osob, které podle kontroly už nežijí (jeden krok historie).
#[tauri::command]
pub(crate) fn mark_not_living(
    ids: Vec<i64>,
    state: State<AppState>,
) -> Result<Edited<NotLivingReport>, UiError> {
    mutate(&state, |s| s.mark_not_living(&ids))
}

/// Možné duplicity v celém rodokmenu.
#[tauri::command]
pub(crate) async fn find_duplicates(app: tauri::AppHandle) -> Result<Vec<DuplicatePair>, UiError> {
    read_tree_bg(app, |s| s.find_duplicates()).await
}

/// Náhled sloučení osoby `remove` do osoby `keep`.
#[tauri::command]
pub(crate) fn person_merge_preview(
    keep: i64,
    remove: i64,
    state: State<AppState>,
) -> Result<PersonMergePreview, UiError> {
    read_tree(&state, |s| s.person_merge_preview(keep, remove))
}

/// Sloučí osobu `remove` do osoby `keep`; `choices`: klíč rozdílu → převzít údaj slučované osoby.
#[tauri::command]
pub(crate) fn merge_persons(
    keep: i64,
    remove: i64,
    choices: atavia_core::media::merge::MergeChoices,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.merge_persons(keep, remove, &choices))
}

/// Označí dvojici jako „nejsou totožné“.
#[tauri::command]
pub(crate) fn mark_not_duplicate(
    a: i64,
    b: i64,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.mark_not_duplicate(a, b))
}
