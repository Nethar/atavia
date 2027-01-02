//! Příkazy samostatných funkcí. Každá funkce má vlastní soubor, aby na nich šlo
//! pracovat souběžně v oddělených větvích (viz CLAUDE.md, „Paralelní vývoj“).
//!
//! Společné pomůcky jsou v `crate`: [`crate::mutate`] (úprava se Zpět/Znovu),
//! [`crate::read_tree`] (čtení), [`crate::replace_tree`] (nový neuložený rodokmen),
//! [`crate::ui_error`] a typy [`crate::Edited`], [`crate::TreeOverview`], [`crate::UiError`].

pub mod backup_diff;
pub mod biography;
pub mod calendar;
pub mod date_input;
pub mod diagnostics;
pub mod faces;
pub mod fan;
pub mod folder_export;
pub mod gedcom;
#[cfg(target_os = "linux")]
pub mod graphics;
pub mod home;
pub mod last_person;
pub mod lock;
pub mod media;
pub mod media_crops;
pub mod media_place;
pub mod open_marker;
pub mod page_preview;
pub mod person;
pub mod photos_drop;
pub mod pins;
pub mod places;
pub mod portable;
pub mod progress;
pub mod questionnaire;
pub mod research;
pub mod search;
pub mod shrink;
pub mod small_copy;
pub mod sources;
pub mod support;
pub mod system;
pub mod timeline;
pub mod tree_copy;
pub mod trees;
pub mod updates;
pub mod video;
pub mod web;
