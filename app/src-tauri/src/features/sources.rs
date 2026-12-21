//! Prameny a citace: správa pramenů rodokmenu.

use atavia_core::sources::{
    EventQuery, SourceData, SourceId, SourceInfo, SourceScope, SourceUse, Suggestions,
};
use tauri::State;

use crate::{AppState, Edited, UiError, mutate, read_tree};

/// Všechny prameny rodokmenu.
#[tauri::command]
pub(crate) fn sources_list(state: State<AppState>) -> Result<Vec<SourceInfo>, UiError> {
    read_tree(&state, |s| s.sources())
}

/// Nový pramen; vrátí jeho číslo.
#[tauri::command]
pub(crate) fn source_create(
    data: SourceData,
    state: State<AppState>,
) -> Result<Edited<SourceId>, UiError> {
    mutate(&state, |s| s.create_source(&data))
}

#[tauri::command]
pub(crate) fn source_update(
    id: SourceId,
    data: SourceData,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.update_source(id, &data))
}

#[tauri::command]
pub(crate) fn source_delete(id: SourceId, state: State<AppState>) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.delete_source(id))
}

/// Sloučí pramen `other` do pramene `into`.
#[tauri::command]
pub(crate) fn source_merge(
    into: SourceId,
    other: SourceId,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| s.merge_sources(into, other))
}

/// Kde je pramen citovaný.
#[tauri::command]
pub(crate) fn source_uses(id: SourceId, state: State<AppState>) -> Result<Vec<SourceUse>, UiError> {
    read_tree(&state, |s| s.source_uses(id))
}

/// Připojí obrázek z fotek rodokmenu jako pramen k události osoby (nebo k osobě obecně).
#[tauri::command]
pub(crate) fn source_cite_media(
    person: i64,
    event: Option<i64>,
    source: SourceId,
    page: String,
    media: i64,
    state: State<AppState>,
) -> Result<Edited<()>, UiError> {
    mutate(&state, |s| {
        s.cite_with_media(person, event, source, &page, media)
    })
}

/// Prameny k událostem: které sedí (druh, rok, obec) a které byly naposledy použité.
#[tauri::command]
pub(crate) fn sources_suggest(
    events: Vec<EventQuery>,
    state: State<AppState>,
) -> Result<Vec<Suggestions>, UiError> {
    read_tree(&state, |s| s.suggest_sources(&events))
}

/// Odhad rozsahu pramene z názvu („Matrika N 1784–1830, Mirotice“).
#[tauri::command]
pub(crate) fn source_guess_scope(title: String) -> SourceScope {
    atavia_core::sources::guess_scope(&title)
}
