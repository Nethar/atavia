//! Kroky ukládání webu pro ukazatel postupu.

use serde::Serialize;

use crate::progress::Weighted;

/// Ukazatel přes kroky ukládání webu.
pub type Progress<'a> = crate::progress::Progress<'a, Step>;

/// Co se právě dělá.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// Čtení fotek a souborů z rodokmenu a jejich náhledy.
    Media,
    /// Sestavení stránek osob, svazků a médií.
    Pages,
    /// Šifrování zaheslovaného webu.
    Encrypt,
    /// Skládání archivu ZIP nebo jednoho souboru.
    Pack,
    /// Zápis na disk.
    Write,
}

impl Weighted for Step {
    fn weight(self) -> f64 {
        match self {
            Step::Pages | Step::Media => 3.0,
            Step::Encrypt | Step::Pack => 3.0,
            Step::Write => 2.0,
        }
    }
}
