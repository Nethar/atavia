//! Porovnání rodičů při hledání duplicit. Stejně staré děti stejného jména se v obci rodily
//! běžně, a proto rozhodují celá jména otce i matky. Jiný zápis téhož rodiče (Jan a Johann,
//! matka pod rodným příjmením a pod příjmením po sňatku, chybějící příjmení) shodu nevyvrací.

use std::collections::BTreeSet;

use super::duplicates::{
    GivenKey, GivenMatch, SurnameMatch, given_key, given_match_keys, levenshtein, normalize,
    surname_key, surname_match, surname_words,
};
use crate::media::merge::PersonRow;
use crate::model::PersonId;

/// Čím bývá nahrazené neznámé jméno.
const UNKNOWN: &[&str] = &[
    "neznam",
    "nezist",
    "unbekannt",
    "unknown",
    "nieznan",
    "inconnu",
    "desconhecid",
    "nepojmenovan",
    "bezejmen",
    "bezjmen",
];

/// Čím se nahrazuje jméno dítěte, o kterém se ví jen to, že žilo (příjmením být mohou).
const UNNAMED_CHILD: &[&str] = &[
    "syn", "dcera", "dite", "dieta", "dziecko", "corka", "sohn", "tochter", "kind", "fils",
    "fille", "enfant", "filho", "filha", "crianca", "infans", "filius", "filia",
];

fn letters(name: &str) -> String {
    super::fold(name)
        .chars()
        .filter(|c| c.is_alphabetic())
        .collect()
}

/// Je to skutečné jméno (ne prázdné, „?“, „N. N.“ ani „neznámý“)?
pub(super) fn known(name: &str) -> bool {
    let letters = letters(name);
    letters.chars().any(|c| c != 'n') && !UNKNOWN.iter().any(|u| letters.starts_with(u))
}

/// Je to skutečné křestní jméno (ani „syn“, „dcera 2“)?
pub(super) fn known_given(name: &str) -> bool {
    known(name) && !UNNAMED_CHILD.contains(&letters(name).as_str())
}

/// Zapsané rodné příjmení k porovnání; prázdné = nezapsané nebo nejisté.
#[derive(Debug, Default)]
pub(super) struct BirthSurname {
    /// Bez přechýlení, jako ostatní příjmení (nejvýš jedno).
    key: BTreeSet<String>,
    /// Celé, i s příponou.
    full: String,
}

impl BirthSurname {
    pub(super) fn new(row: &PersonRow) -> BirthSurname {
        row.names
            .iter()
            .find(|n| n.kind == "birth" && known(&n.surname))
            .map(|n| BirthSurname {
                key: BTreeSet::from([surname_key(&n.surname)]),
                full: normalize(&surname_words(&n.surname)),
            })
            .unwrap_or_default()
    }

    pub(super) fn is(&self, key: &str) -> bool {
        self.key.contains(key)
    }

    /// Obě příjmení jsou zapsaná a jsou různá, ne jen jinak napsaná. U krátkých jmen se rozdíl
    /// v jednom písmenu pozná jen s příponou (Botková a Bodková).
    pub(super) fn differs(&self, other: &BirthSurname) -> bool {
        surname_match(&self.key, &other.key) == SurnameMatch::None
            && !(self.full.chars().count().min(other.full.chars().count()) >= 5
                && levenshtein(&self.full, &other.full) <= 1)
    }
}

/// Rodič připravený k porovnání (spočítá se jednou za osobu).
#[derive(Debug)]
pub(super) struct ParentKey {
    id: PersonId,
    given: GivenKey,
    surnames: BTreeSet<String>,
    birth_surname: BirthSurname,
}

impl ParentKey {
    fn new(row: &PersonRow) -> Option<ParentKey> {
        let name = row.primary()?;
        if !known_given(&name.given) {
            return None;
        }
        let surnames = row
            .names
            .iter()
            .filter(|n| known(&n.surname))
            .map(|n| surname_key(&n.surname))
            .collect();
        Some(ParentKey {
            id: row.id,
            given: given_key(&name.given),
            surnames,
            birth_surname: BirthSurname::new(row),
        })
    }
}

/// Otec a matka se známým křestním jménem.
#[derive(Debug, Default)]
pub(super) struct Parents {
    father: Option<ParentKey>,
    mother: Option<ParentKey>,
}

impl Parents {
    pub(super) fn new<'a>(rows: impl Iterator<Item = &'a PersonRow>) -> Parents {
        let mut parents = Parents::default();
        for row in rows {
            match row.sex.as_str() {
                "M" => parents.father = ParentKey::new(row),
                "F" => parents.mother = ParentKey::new(row),
                _ => {}
            }
        }
        // Rodné příjmení stejné jako u manžela bývá příjmení po sňatku na špatném místě.
        if let (Some(father), Some(mother)) = (&parents.father, &mut parents.mother)
            && father.surnames.iter().any(|s| mother.birth_surname.is(s))
        {
            mother.birth_surname = BirthSurname::default();
        }
        parents
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParentMatch {
    /// Rodič chybí, nebo se jeho jméno shoduje jen zčásti.
    Unknown,
    /// Shoduje se celé jméno.
    Same,
    /// Jiné jméno.
    Other,
}

fn compare_given(a: &GivenKey, b: &GivenKey) -> ParentMatch {
    match given_match_keys(a, b) {
        GivenMatch::Same | GivenMatch::Variant => ParentMatch::Same,
        GivenMatch::Initial => ParentMatch::Unknown,
        // překlep
        GivenMatch::None
            if a.first.chars().count().min(b.first.chars().count()) >= 5
                && levenshtein(&a.first, &b.first) <= 1 =>
        {
            ParentMatch::Unknown
        }
        GivenMatch::None => ParentMatch::Other,
    }
}

fn compare_parent(a: Option<&ParentKey>, b: Option<&ParentKey>, mother: bool) -> ParentMatch {
    let (Some(a), Some(b)) = (a, b) else {
        return ParentMatch::Unknown;
    };
    if a.id == b.id {
        return ParentMatch::Same;
    }
    let given = compare_given(&a.given, &b.given);
    if given == ParentMatch::Other {
        return ParentMatch::Other;
    }
    if a.birth_surname.differs(&b.birth_surname) {
        return ParentMatch::Other;
    }
    match surname_match(&a.surnames, &b.surnames) {
        SurnameMatch::Same | SurnameMatch::Similar => given,
        // jednou rodné příjmení, podruhé příjmení po sňatku
        SurnameMatch::None if !mother => ParentMatch::Other,
        SurnameMatch::None | SurnameMatch::Unknown => ParentMatch::Unknown,
    }
}

/// Co o dvojici osob říkají jejich rodiče.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ParentsMatch {
    /// Nic: rodiče chybějí, nebo se jejich jména shodují jen zčásti.
    Unknown,
    /// Otec i matka stejného jména.
    Both,
    Father,
    Mother,
    /// Rodiče se jmenují jinak, nejde o tutéž osobu.
    Other,
}

/// Porovná rodiče dvou osob. Je-li `same_day` (narození ve stejný den) a jeden z rodičů se
/// shoduje, je u druhého spíš chyba v zápisu, a dvojice zůstane.
pub(super) fn compare_parents(a: &Parents, b: &Parents, same_day: bool) -> ParentsMatch {
    use ParentMatch::{Other, Same};
    let father = compare_parent(a.father.as_ref(), b.father.as_ref(), false);
    let mother = compare_parent(a.mother.as_ref(), b.mother.as_ref(), true);
    match (father, mother) {
        (Same, Same) => ParentsMatch::Both,
        (Same, Other) if same_day => ParentsMatch::Father,
        (Other, Same) if same_day => ParentsMatch::Mother,
        (Other, _) | (_, Other) => ParentsMatch::Other,
        (Same, _) => ParentsMatch::Father,
        (_, Same) => ParentsMatch::Mother,
        _ => ParentsMatch::Unknown,
    }
}
