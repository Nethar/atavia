//! Domovská osoba: osoba, na kterou vrátí tlačítko 🏠 (podle volby v Nastavení se na ní rodokmen i otevře).
//! Je uložená v rodokmenu (meta `home_person`), takže platí na každém počítači.
//! Starší verze programu tento údaj neznají a nevadí jim.

use tauri::State;

use crate::{AppState, UiError, read_tree};

/// Nastaví domovskou osobu, nebo ji zruší (`id` je `None`).
#[tauri::command]
pub(crate) fn set_home_person(id: Option<i64>, state: State<AppState>) -> Result<(), UiError> {
    read_tree(&state, |s| {
        s.ensure_writable()?;
        s.set_meta(
            "home_person",
            &id.map(|i| i.to_string()).unwrap_or_default(),
        )
    })
}

/// Zvýraznění osob: přímí předci domovské osoby a děti zemřelé mladší než `young_age` let
/// (volby v Nastavení, výchozí vypnuté).
#[tauri::command]
pub(crate) fn lineage_marks(
    ancestors: bool,
    young_age: Option<u32>,
    state: State<AppState>,
) -> Result<atavia_core::marks::Marks, UiError> {
    read_tree(&state, |s| s.marks(ancestors, young_age))
}
