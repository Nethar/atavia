//! Import rodokmenů ze staré verze Ancestry 1.x.
//!
//! Podporované formáty:
//! - `.rodz`: archiv ZIP (volitelně s heslem) se souborem `project.rodx` (XML)
//!   a s médii v adresářích `photos`, `documents`, `files`, `heads`,
//! - `.rodx`: samotné XML (testovací formát),
//! - `.rod`: starý textový formát se sekcemi `[klic]` a adresářem médií
//!   `<název>/foto`, `dokumenty`, `soubory`, `hlavy` vedle souboru
//!   (verze 1.0.17 a 1.0.18 ho ukládaly s posunutými znaky),
//! - `.rod` z verzí 1.0.13 až 1.0.16: značky `<cislo>` na samostatných řádcích
//!   a přílohy v adresářích `<název>/osoba<číslo>`.
//!
//! Všechny formáty se nejdřív načtou do společné struktury [`LegacyTree`], kterou
//! pak [`crate::Store::import_legacy`] převede do nového modelu.

mod archive;
mod extended;
mod rod;
mod rod_shifted;
mod rod_tags;
mod rodx;
mod text;

use std::collections::HashMap;
use std::path::Path;

use thiserror::Error;

pub use archive::open_legacy_file;

#[derive(Debug, Error)]
pub enum LegacyError {
    #[error("{}", tr!("error.cannot_read", detail = .0))]
    Io(#[from] std::io::Error),
    #[error("{}", tr!("error.rodz_damaged", detail = .0))]
    Zip(#[from] zip::result::ZipError),
    #[error("{}", tr!("error.password_required"))]
    PasswordRequired,
    #[error("{}", tr!("error.wrong_password"))]
    WrongPassword,
    #[error("{}", tr!("error.xml", detail = .0))]
    Xml(String),
    #[error("{}", tr!("error.unknown_format"))]
    UnknownFormat,
    /// Soubor `.rod` z verze starší než 1.0.13 (s číslem verze).
    #[error("{}", tr!("error.rod_too_old", version = .0))]
    TooOld(String),
    /// V souboru se nenašla žádná osoba (verze programu, která ho uložila, může být prázdná).
    #[error("{}", no_people(.0))]
    NoPeople(String),
}

/// Kam poslat soubor, který se nepodařilo načíst.
const EMAIL: &str = concat!("atavia", "@", "atavia.cz");

fn no_people(version: &str) -> String {
    if version.is_empty() {
        tr!("error.no_people", email = EMAIL)
    } else {
        tr!("error.no_people_version", version = version, email = EMAIL)
    }
}

/// Údaje o rodokmenu jako celku.
#[derive(Debug, Clone, Default)]
pub struct LegacyGeneral {
    pub name: String,
    pub author: String,
    pub created: String,
    pub coworkers: String,
    /// Popisky pěti uživatelských polí (`Uživ.def.` …).
    pub user_labels: [String; 5],
    pub additional_info: Vec<String>,
    pub active_person: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LegacyMediaKind {
    Photo,
    Document,
    File,
}

/// Fotka, dokument nebo soubor.
#[derive(Debug, Clone)]
pub struct LegacyMedia {
    pub kind: LegacyMediaKind,
    pub number: i64,
    pub name: String,
    pub year: String,
    pub comment: Vec<String>,
    /// Přípona souboru (u fotek a dokumentů `jpg`).
    pub file_type: String,
    /// Cesta k souboru, pokud byl vložen jen odkazem.
    pub linked_path: Option<String>,
    /// Obsah souboru, pokud byl uložen přímo v rodokmenu a podařilo se ho najít.
    pub data: Option<Vec<u8>>,
    /// Cesta k souboru v archivu, když neplatí pojmenování Ancestry 1
    /// (rozšířené soubory .rodz).
    pub archive_path: Option<String>,
}

/// Zeměpisné souřadnice (šířka, délka) ve stupních.
pub type Coords = (f64, f64);

/// Uložené zobrazení stromu: rozmístěné boxy osob a komentáře.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LegacyView {
    pub name: String,
    pub boxes: Vec<LegacyViewBox>,
    pub comments: Vec<LegacyViewComment>,
    /// Čáry mezi entitami (rovné, lomené, dvakrát lomené).
    pub lines: Vec<LegacyViewLine>,
}

/// Tvar čáry v zobrazení Ancestry 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyLineShape {
    /// `EntityLine`: rovná čára mezi středy.
    Straight,
    /// `EntityBrokenLine`: vodorovně a pak svisle.
    Elbow,
    /// `EntityDoubleBrokenLine` typ 0: svisle – vodorovně – svisle.
    DoubleVertical,
    /// `EntityDoubleBrokenLine` typ 1: vodorovně – svisle – vodorovně.
    DoubleHorizontal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LegacyViewLine {
    pub shape: LegacyLineShape,
    /// ID entit na koncích čáry (box osoby, komentář, spojnice …).
    pub entity1: i64,
    pub entity2: i64,
    pub color: Option<i64>,
    /// Poloha zlomu dvakrát lomené čáry; -1 = uprostřed.
    pub at: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LegacyViewBox {
    /// ID entity v zobrazení (na ni odkazují čáry).
    pub id: Option<i64>,
    /// Číslo osoby.
    pub person: i64,
    pub x: i64,
    pub y: i64,
    /// Barva pozadí jako `TColor` (0x00BBGGRR).
    pub background: Option<i64>,
    /// Barva rámečku a písma, tučné písmo a kurzíva.
    pub border: Option<i64>,
    pub font_color: Option<i64>,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LegacyViewComment {
    pub id: Option<i64>,
    pub lines: Vec<String>,
    pub x: i64,
    pub y: i64,
    pub background: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct LegacyGroup {
    pub name: String,
    pub members: Vec<i64>,
}

/// Bydliště, povolání nebo vzdělání s obdobím.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LegacyPeriod {
    pub text: String,
    pub from: String,
    pub to: String,
    pub primary: bool,
    /// Souřadnice místa (jen rozšířené soubory .rodz).
    pub coords: Option<Coords>,
}

#[derive(Debug, Clone, Default)]
pub struct LegacyPerson {
    pub number: i64,
    pub id: String,
    pub first_name: String,
    pub last_name: String,
    pub birth_name: String,
    pub male: bool,
    pub prefix: String,
    pub suffix: String,
    pub locked: bool,
    pub living: bool,
    pub birth_date: String,
    pub birth_place: String,
    pub death_date: String,
    pub death_place: String,
    pub burial_place: String,
    pub death_cause: String,
    /// Portrét („hlava“) uložený v rodokmenu.
    pub head: Option<Vec<u8>>,
    /// Portrét vložený odkazem.
    pub head_link: Option<String>,
    pub father: Option<i64>,
    pub mother: Option<i64>,
    pub residences: Vec<LegacyPeriod>,
    pub occupations: Vec<LegacyPeriod>,
    pub educations: Vec<LegacyPeriod>,
    pub religion: String,
    pub christening: String,
    pub godparent1: String,
    pub godparent2: String,
    pub nationality: String,
    pub citizenship: String,
    pub emails: [String; 2],
    pub phones: [String; 2],
    pub webs: [String; 2],
    pub insert_date: String,
    pub last_change: String,
    pub user: [String; 5],
    pub additional_text: Vec<String>,
    pub registry_text: Vec<String>,
    pub photos: Vec<i64>,
    pub documents: Vec<i64>,
    pub files: Vec<i64>,
    /// Souřadnice míst narození, úmrtí a pohřbu (jen rozšířené soubory .rodz).
    pub birth_coords: Option<Coords>,
    pub death_coords: Option<Coords>,
    pub burial_coords: Option<Coords>,
    /// Portrét uložený v archivu pod vlastní cestou (rozšířený .rodz).
    pub portrait_path: Option<String>,
}

/// Partnerský svazek. `kind`: 0 partneři, 1 oddáni, 2 rozvedeni.
#[derive(Debug, Clone, Default)]
pub struct LegacyPartnership {
    pub partner1: i64,
    pub partner2: i64,
    /// Pořadí svazku u prvního a druhého partnera.
    pub order1: i64,
    pub order2: i64,
    pub kind: u8,
    pub wedding_date: String,
    pub wedding_place: String,
    pub priest: String,
    pub witnesses: String,
    pub divorce_date: String,
    /// Souřadnice místa sňatku (jen rozšířené soubory .rodz).
    pub wedding_coords: Option<Coords>,
}

/// Rodokmen načtený ze starého formátu.
#[derive(Debug, Clone, Default)]
pub struct LegacyTree {
    pub format: &'static str,
    /// Verze programu, který soubor uložil (je-li známa).
    pub saved_by: String,
    pub general: LegacyGeneral,
    pub media: Vec<LegacyMedia>,
    pub groups: Vec<LegacyGroup>,
    pub people: Vec<LegacyPerson>,
    pub partnerships: Vec<LegacyPartnership>,
    /// Uložená zobrazení stromů.
    pub views: Vec<LegacyView>,
    /// Upozornění vzniklá při načítání (chybějící soubory apod.).
    pub warnings: Vec<String>,
}

/// Číslo „neznámého otce“ ve staré verzi.
pub const UNKNOWN_PERSON: i64 = -2;

impl LegacyTree {
    pub fn media_mut(&mut self, kind: LegacyMediaKind, number: i64) -> Option<&mut LegacyMedia> {
        self.media
            .iter_mut()
            .find(|m| m.kind == kind && m.number == number)
    }
}

/// Načte starý rodokmen ze souboru. Formát se pozná podle obsahu a přípony.
/// Soubor, ze kterého se nenačte žádná osoba, je chyba, ne prázdný rodokmen.
pub fn load(path: impl AsRef<Path>, password: Option<&str>) -> Result<LegacyTree, LegacyError> {
    let tree = open_legacy_file(path.as_ref(), password)?;
    if tree.people.is_empty() {
        return Err(LegacyError::NoPeople(tree.saved_by));
    }
    Ok(tree)
}

/// Média dostupná pro starý formát (cesta v archivu nebo adresáři → obsah).
pub(crate) type MediaFiles = HashMap<String, Vec<u8>>;
