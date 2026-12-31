//! Připnuté osoby: záložky na osoby, ke kterým se uživatel vrací (oddíl nad seznamem osob).
//! Jsou uložené v rodokmenu (meta `pinned_people`, čísla osob oddělená čárkou v pořadí připnutí),
//! takže platí na každém počítači. Starší verze programu tento údaj neznají a nevadí jim.

use atavia_core::{Store, StoreError};
use tauri::State;

use crate::{AppState, UiError, read_tree};

const KEY: &str = "pinned_people";

/// Připnuté osoby v pořadí připnutí (i ty, které mezitím z rodokmenu zmizely; po Zpět se vrátí).
pub(crate) fn pinned(store: &Store) -> Result<Vec<i64>, StoreError> {
    Ok(parse(&store.meta(KEY)?.unwrap_or_default()))
}

fn parse(text: &str) -> Vec<i64> {
    text.split(',').filter_map(|s| s.parse().ok()).collect()
}

fn format(ids: &[i64]) -> String {
    ids.iter()
        .map(|id| id.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// Uloží seznam připnutých osob.
#[tauri::command]
pub(crate) fn set_pinned_people(ids: Vec<i64>, state: State<AppState>) -> Result<(), UiError> {
    read_tree(&state, |s| {
        s.ensure_writable()?;
        s.set_meta(KEY, &format(&ids))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_survives_saving_and_tolerates_nonsense() {
        assert_eq!(parse(&format(&[7, 3, 12])), [7, 3, 12]);
        assert!(parse("").is_empty());
        assert_eq!(parse("4,x,,5"), [4, 5]);
    }
}
