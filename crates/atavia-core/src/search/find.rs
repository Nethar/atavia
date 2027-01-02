//! Pole, ve kterých se hledají slova (podrobné hledání i rychlý skok).

use serde::{Deserialize, Serialize};

/// Pole, ve kterém se hledá (jako v Ancestry 1, s několika navíc). Nejvýš 64 polí, viz
/// `Found::fields`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextField {
    Given,
    Surname,
    BirthSurname,
    Titles,
    Ident,
    BirthPlace,
    BaptismPlace,
    Godparents,
    DeathPlace,
    BurialPlace,
    DeathCause,
    /// Porodní bába u narození.
    Midwife,
    /// Kdo křtil (oddávající u křtu).
    BaptizedBy,
    /// Kdo biřmoval (oddávající u biřmování).
    ConfirmedBy,
    /// Kdo zaopatřil umírajícího.
    LastRites,
    /// Kdo pohřbil (oddávající u pohřbu).
    BuriedBy,
    /// Popis události osoby (bydliště, vzdělání a povolání mají vlastní pole).
    EventNote,
    MarriagePlace,
    Officiant,
    Witnesses,
    Residence,
    Education,
    Occupation,
    Religion,
    Nationality,
    Citizenship,
    Contacts,
    Custom,
    Notes,
    Registry,
    /// Místo ostatních událostí osoby i svazku (ty hlavní mají vlastní pole).
    EventPlace,
    /// Prameny u údajů: název pramene, strana a přepis zápisu.
    Citations,
    /// Názvy a popisy fotek, dokumentů a souborů osoby.
    Media,
    /// Data všech událostí osoby i svazku; nález má místo kódu pole druh události.
    Dates,
}

impl TextField {
    pub const ALL: [TextField; 34] = [
        TextField::Given,
        TextField::Surname,
        TextField::BirthSurname,
        TextField::Titles,
        TextField::Ident,
        TextField::BirthPlace,
        TextField::BaptismPlace,
        TextField::Godparents,
        TextField::DeathPlace,
        TextField::BurialPlace,
        TextField::DeathCause,
        TextField::Midwife,
        TextField::BaptizedBy,
        TextField::ConfirmedBy,
        TextField::LastRites,
        TextField::BuriedBy,
        TextField::EventNote,
        TextField::MarriagePlace,
        TextField::Officiant,
        TextField::Witnesses,
        TextField::Residence,
        TextField::Education,
        TextField::Occupation,
        TextField::Religion,
        TextField::Nationality,
        TextField::Citizenship,
        TextField::Contacts,
        TextField::Custom,
        TextField::Notes,
        TextField::Registry,
        TextField::EventPlace,
        TextField::Citations,
        TextField::Media,
        TextField::Dates,
    ];
}

/// Místa s rozšířeným názvem pro hledání: „Brno (Brünn, Morava, Česko)“ – vlastní
/// název, jiné a historické názvy a názvy všech nadřazených míst (i jejich jiné názvy).
pub(super) const WIDE_PLACES: &str = "WITH RECURSIVE
    up(start, id, depth) AS (
        SELECT id, id, 0 FROM place
        UNION SELECT up.start, p.parent, up.depth + 1 FROM up JOIN place p ON p.id = up.id
              WHERE p.parent IS NOT NULL AND up.depth < 50),
    alias(start, n, depth) AS (
        SELECT up.start, pl.name, up.depth FROM up JOIN place pl ON pl.id = up.id
              WHERE up.depth > 0
        UNION ALL SELECT up.start, pn.name, up.depth FROM up
              JOIN place_name pn ON pn.place_id = up.id),
    wide(id, name) AS (
        SELECT p.id, p.name || coalesce(' (' || (SELECT group_concat(n, ', ') FROM
            (SELECT a.n FROM alias a WHERE a.start = p.id AND a.n <> p.name
             AND trim(a.n) <> '' GROUP BY a.n ORDER BY min(a.depth), a.n)) || ')', '')
        FROM place p)";

pub(super) fn code<T: Serialize>(v: T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}
