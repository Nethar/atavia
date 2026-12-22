//! Karta osoby a ovládání: názvy vlastních údajů.

use atavia_core::Relative;
use atavia_core::person_fields::{CustomTarget, MoveReport};
use tauri::State;

use crate::{AppState, Edited, UiError, mutate};

/// Pojmenuje vlastní údaj 1–5 (prázdný název pojmenování zruší).
#[tauri::command]
pub(crate) fn set_custom_label(
    index: usize,
    label: String,
    state: State<AppState>,
) -> Result<Edited<Vec<String>>, UiError> {
    mutate(&state, |s| {
        s.set_custom_label(index, &label)?;
        s.custom_labels()
    })
}

/// Co by převod vlastního údaje 1–5 k události udělal (náhled, nic nemění).
#[tauri::command]
pub(crate) fn custom_move_preview(
    index: usize,
    target: CustomTarget,
    state: State<AppState>,
) -> Result<MoveReport, UiError> {
    crate::read_tree(&state, |s| s.custom_move_preview(index, &target))
}

/// Převede vlastní údaj 1–5 všech osob k události (jeden krok Zpět).
#[tauri::command]
pub(crate) fn move_custom_field(
    index: usize,
    target: CustomTarget,
    state: State<AppState>,
) -> Result<Edited<MoveReport>, UiError> {
    mutate(&state, |s| s.move_custom_field(index, &target))
}

/// Názvy vlastních údajů 1–5 otevřeného rodokmenu (do šablony boxů ve stromu).
#[tauri::command]
pub(crate) fn custom_labels(state: State<AppState>) -> Result<Vec<String>, UiError> {
    crate::read_tree(&state, |s| s.custom_labels())
}

/// Křestní jména z rodokmenu s pohlavím jejich nositelů (odhad pohlaví nové osoby).
#[tauri::command]
pub(crate) fn given_name_sexes(
    state: State<AppState>,
) -> Result<std::collections::BTreeMap<String, atavia_core::Sex>, UiError> {
    crate::read_tree(&state, |s| s.given_name_sexes())
}

/// Je nově přidávaný příbuzný podle dat rodiny tak starý, že už nežije? (předvyplnění „žijící“)
#[tauri::command]
pub(crate) fn relative_lived_long_ago(
    anchor: i64,
    relative: Relative,
    family: Option<i64>,
    state: State<AppState>,
) -> Result<bool, UiError> {
    crate::read_tree(&state, |s| {
        s.relative_lived_long_ago(anchor, relative, family)
    })
}
