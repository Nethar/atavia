//! Jádro programu Atavia 2.
//!
//! Neví nic o uživatelském rozhraní. Obsahuje datový model rodokmenu,
//! práci se souborem `.atavia` (SQLite) a později importy a exporty
//! (staré `.rod`/`.rodz`, GEDCOM) a generování PDF.

// Překlady první, aby makra tr!, trn! a trs! byla vidět ve všech modulech.
#[macro_use]
pub mod i18n;

pub mod backup_diff;
pub mod card;
pub mod changelog;
pub mod changes;
pub mod check;
pub mod date;
pub mod edit;
mod event_note;
mod event_order;
pub mod forms;
pub mod import;
pub mod info;
pub mod kin;
pub mod legacy;
pub mod marks;
pub mod model;
pub mod names;
pub mod notice;
mod numbers;
pub mod open_marker;
pub mod outside;
pub mod progress;
mod relation;
pub mod render;
pub mod safety;
mod savepoint;
pub mod sqlite;
pub mod store;
pub mod suggest;
pub mod summary;
pub mod tree;
pub mod views;
mod witness;

// Samostatné funkce vyvíjené souběžně, každá ve vlastním adresáři (viz CLAUDE.md).
pub mod biography;
pub mod calendar;
pub mod fan;
pub mod folder_export;
pub mod gedcom;
pub mod links;
pub mod living;
pub mod lock;
mod loops;
pub mod media;
pub mod person_fields;
pub mod places;
pub mod questionnaire;
pub mod research;
pub mod search;
pub mod sex_guess;
pub mod sources;
pub mod support;
pub mod timeline;
pub mod video;
pub mod web;

pub use card::{MediaContent, PersonCard, PersonRef};
pub use check::{CheckLimits, LinkCheck, Warning, check_date, check_limits, set_check_limits};
pub use date::{DateQualifier, GenDate};
pub use edit::{
    AttributeData, EventData, HistoryEntry, HistoryList, HistoryState, PersonData, Relative,
    RelativeSource,
};
pub use import::ImportReport;
pub use info::TreeInfo;
pub use model::*;
pub use store::{Store, StoreError};
pub use suggest::Suggestions;
pub use tree::{
    BoxDetails, FamilyTree, StepDown, TreeDepth, TreeFamily, TreeGraph, TreeLine, TreeOptions,
    UnionChoice, UnionDetails,
};

/// Verze jádra (shodná s verzí workspace).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Přípona nového formátu souboru.
pub const FILE_EXTENSION: &str = "atavia";

/// Přípona stejného formátu z doby, kdy se program jmenoval Ancestry 2. Otevírá se stejně.
pub const OLD_FILE_EXTENSION: &str = "ancestry";

/// Je to přípona rodokmenu v novém formátu (`.atavia`, dřív `.ancestry`)?
pub fn is_tree_extension(ext: &str) -> bool {
    ext.eq_ignore_ascii_case(FILE_EXTENSION) || ext.eq_ignore_ascii_case(OLD_FILE_EXTENSION)
}

/// Převede starý rodokmen (`.rod`, `.rodz`, `.rodx`) do nového rodokmenu v paměti.
pub fn import_legacy_file(
    path: impl AsRef<std::path::Path>,
    password: Option<&str>,
) -> Result<(Store, ImportReport), ImportError> {
    let tree = legacy::load(path, password)?;
    let mut store = Store::in_memory()?;
    let report = store.import_legacy(&tree)?;
    #[cfg(debug_assertions)]
    links::assert_kept(&store.conn, &[], "převod z Ancestry 1")?;
    Ok((store, report))
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error(transparent)]
    Legacy(#[from] legacy::LegacyError),
    #[error(transparent)]
    Store(#[from] StoreError),
}
