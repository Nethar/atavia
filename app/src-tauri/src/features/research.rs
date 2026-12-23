//! Pátrání po předcích: kde hledat osobu online (jádro: `atavia_core::research`).

use atavia_core::research::OnlineSearch;
use tauri::State;

use crate::{AppState, UiError, read_tree};

/// Archiv s matrikami a odkazy s vyplněným hledáním pro osobu.
#[tauri::command]
pub(crate) fn online_search(
    person: i64,
    state: State<AppState>,
) -> Result<Option<OnlineSearch>, UiError> {
    read_tree(&state, |s| s.online_search(person))
}

/// Co chybí ve vývodu předků osoby.
#[tauri::command]
pub(crate) fn tree_gaps(
    person: i64,
    state: State<AppState>,
) -> Result<Option<atavia_core::research::TreeGaps>, UiError> {
    read_tree(&state, |s| s.tree_gaps(person))
}

/// Události, které čekají na ověření v prameni.
#[tauri::command]
pub(crate) fn unverified_events(
    state: State<AppState>,
) -> Result<Vec<atavia_core::research::UnverifiedEvent>, UiError> {
    read_tree(&state, |s| s.unverified_events())
}

/// Jak jsou doložené údaje osob a sňatky svazků (barvy ve stromu předků).
#[tauri::command]
pub(crate) fn evidence(
    people: Vec<i64>,
    unions: Vec<i64>,
    state: State<AppState>,
) -> Result<atavia_core::research::Evidence, UiError> {
    read_tree(&state, |s| s.evidence(&people, &unions))
}

/// Zápisy z pramenů u událostí.
#[tauri::command]
pub(crate) fn event_records(
    events: Vec<i64>,
    state: State<AppState>,
) -> Result<Vec<atavia_core::sources::Citation>, UiError> {
    read_tree(&state, |s| s.event_records(&events))
}
