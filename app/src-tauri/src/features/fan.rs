//! Vějířový graf předků.

use tauri::State;

use crate::{AppState, UiError, read_tree};

/// Předkové osoby do zvoleného počtu generací pro vějířový graf.
#[tauri::command]
pub fn fan_chart(
    root: i64,
    generations: u32,
    state: State<AppState>,
) -> Result<Option<atavia_core::fan::FanChart>, UiError> {
    read_tree(&state, |s| s.fan_chart(root, generations))
}

/// Pokrytí předků osoby po generacích (volba Pokrytí ve vějíři).
#[tauri::command]
pub fn ancestor_coverage(
    root: i64,
    state: State<AppState>,
) -> Result<atavia_core::research::Coverage, UiError> {
    read_tree(&state, |s| s.ancestor_coverage(root))
}
