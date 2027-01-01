//! Kroky ukládání webu pro ukazatel postupu.

use serde::Serialize;

use crate::progress::Weighted;

/// Ukazatel přes kroky ukládání webu.
pub type Progress<'a> = crate::progress::Progress<'a, Step>;

/// Co se právě dělá.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// Čtení fotek, souborů a snímků pramenů z rodokmenu a jejich zmenšení.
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
            // zmenšování snímků a fotek trvá mnohem déle než všechno ostatní dohromady
            Step::Media => 12.0,
            Step::Pages | Step::Encrypt => 2.0,
            Step::Pack | Step::Write => 1.0,
        }
    }
}
