//! Časová osa: životy osob na ose let.

use atavia_core::timeline::TimelineData;
use tauri::State;

use crate::{AppState, UiError, read_tree};

/// Podklady časové osy vybraných osob (`None` = celý rodokmen).
#[tauri::command]
pub(crate) fn timeline_data(
    persons: Option<Vec<i64>>,
    state: State<AppState>,
) -> Result<TimelineData, UiError> {
    read_tree(&state, |s| s.timeline(persons.as_deref()))
}

/// Vlastní události časové osy uložené v rodokmenu (JSON, prázdný text = žádné).
#[tauri::command]
pub(crate) fn timeline_events(state: State<AppState>) -> Result<String, UiError> {
    read_tree(&state, |s| s.timeline_events())
}

/// Uloží vlastní události „jen pro tento rodokmen“ (krok historie, jde vrátit).
#[tauri::command]
pub(crate) fn set_timeline_events(
    json: String,
    state: State<AppState>,
) -> Result<crate::Edited<()>, UiError> {
    crate::mutate(&state, |s| s.set_timeline_events(&json))
}
