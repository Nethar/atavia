//! Pole data: nápověda pod polem (jak program datum pochopil, štítky upřesnění) a klíče pro
//! řazení událostí podle data.

use atavia_core::calendar::date_hint::{DateHint, date_hint as hint};
use atavia_core::date::GenDate;

/// Rozebere text pole data pro nápovědu pod polem.
#[tauri::command]
pub fn date_hint(text: String) -> DateHint {
    hint(&text)
}

/// Klíče pro chronologické řazení rozepsaných dat (`None` = prázdné nebo jen text).
#[tauri::command]
pub fn date_sort_keys(texts: Vec<String>) -> Vec<Option<i64>> {
    texts
        .iter()
        .map(|t| GenDate::parse_legacy(t).and_then(|d| d.sort_key()))
        .collect()
}
