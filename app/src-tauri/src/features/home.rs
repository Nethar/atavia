//! Domovská osoba: osoba, na kterou se rodokmen otevře a na kterou vrátí tlačítko 🏠.
//! Je uložená v rodokmenu (meta `home_person`), takže platí na každém počítači.
//! Starší verze programu tento údaj neznají a nevadí jim.

use tauri::State;

use crate::{AppState, UiError, read_tree};

/// Nastaví domovskou osobu, nebo ji zruší (`id` je `None`).
#[tauri::command]
pub(crate) fn set_home_person(id: Option<i64>, state: State<AppState>) -> Result<(), UiError> {
    read_tree(&state, |s| {
        s.set_meta(
            "home_person",
            &id.map(|i| i.to_string()).unwrap_or_default(),
        )
    })
}
