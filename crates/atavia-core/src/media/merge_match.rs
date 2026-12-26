//! Co mluví proti tomu, že dvě osoby se stejným jménem jsou tentýž člověk. Příjmení po sňatku
//! jedné osoby bývá rodným příjmením jiné, a ve stejném roce se v obci rodily děti stejného
//! jména; rozhodnou proto rodiče, rodné příjmení a celé datum narození. Chybějící údaj ani
//! překlep nevadí.

use std::collections::BTreeSet;

use super::merge::{PersonRow, TreeData};
use crate::search::duplicates::{
    GivenMatch, SurnameMatch, given_match, levenshtein, normalize, surname_key, surname_match,
};

/// Křest zapsaný jako narození nebo jiný kalendář posune datum nejvýš o tolik dní.
const DATE_SLIP: i64 = 14;
/// Dvě děti téže matky se nenarodí blíž než tolik dní po sobě.
const NEXT_CHILD: i64 = 270;

/// Údaj, který shodu osob vyvrací.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Against {
    Parents,
    BirthSurname,
    BirthDate,
}

impl Against {
    /// Upozornění u osob spojených podle ID; opravené datum k němu nestačí.
    pub(super) fn warning(self) -> String {
        match self {
            Against::Parents => tr!("merge.doubt.parents"),
            Against::BirthSurname => tr!("merge.doubt.birth_surname"),
            Against::BirthDate => String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Parent {
    /// Chybí, nebo jméno souhlasí jen zčásti.
    Unknown,
    Same,
    /// Stejné příjmení, ale jiné křestní jméno.
    OtherGiven,
    /// Jiné křestní jméno i příjmení.
    Other,
}

fn known(s: &str) -> bool {
    s.chars().any(char::is_alphabetic)
}

fn given(p: &PersonRow) -> &str {
    p.primary().map_or("", |n| n.given.as_str())
}

fn surnames(p: &PersonRow) -> BTreeSet<String> {
    p.names
        .iter()
        .filter(|n| known(&n.surname))
        .map(|n| surname_key(&n.surname))
        .collect()
}

fn same_given(a: &str, b: &str) -> bool {
    given_match(a, b) != GivenMatch::None || {
        let (a, b) = (normalize(a), normalize(b));
        a.chars().count().min(b.chars().count()) >= 5 && levenshtein(&a, &b) <= 1
    }
}

fn compare_parent(a: Option<&PersonRow>, b: Option<&PersonRow>) -> Parent {
    let (Some(a), Some(b)) = (a, b) else {
        return Parent::Unknown;
    };
    if !known(given(a)) || !known(given(b)) {
        return Parent::Unknown;
    }
    let surname = surname_match(&surnames(a), &surnames(b));
    match (same_given(given(a), given(b)), surname) {
        (true, SurnameMatch::None) => Parent::Unknown,
        (true, _) => Parent::Same,
        (false, SurnameMatch::None) => Parent::Other,
        (false, _) => Parent::OtherGiven,
    }
}

fn parent<'a>(tree: &'a TreeData, p: &PersonRow, sex: &str) -> Option<&'a PersonRow> {
    tree.birth_family(p.id)?
        .partners()
        .filter_map(|x| tree.persons.get(&x))
        .find(|x| x.sex == sex)
}

fn parents(this: &TreeData, t: &PersonRow, other: &TreeData, o: &PersonRow) -> [Parent; 2] {
    ["M", "F"].map(|sex| compare_parent(parent(this, t, sex), parent(other, o, sex)))
}

/// Mají osoby v obou rodokmenech aspoň jednoho rodiče stejného jména?
pub(super) fn common_parent(
    this: &TreeData,
    t: &PersonRow,
    other: &TreeData,
    o: &PersonRow,
) -> bool {
    parents(this, t, other, o).contains(&Parent::Same)
}

/// Rodné příjmení, je-li jisté: zapsané, nebo stejné jako u otce. Samotné příjmení ženy může
/// být i po manželovi.
fn birth_surname(tree: &TreeData, p: &PersonRow) -> BTreeSet<String> {
    if let Some(n) = p
        .names
        .iter()
        .find(|n| n.kind == "birth" && known(&n.surname))
    {
        return BTreeSet::from([surname_key(&n.surname)]);
    }
    let own = surnames(p);
    match parent(tree, p, "M").map(surnames) {
        Some(f)
            if matches!(
                surname_match(&own, &f),
                SurnameMatch::Same | SurnameMatch::Similar
            ) =>
        {
            own
        }
        _ => BTreeSet::new(),
    }
}

/// Co vyvrací, že osoba `t` tohoto rodokmenu a `o` druhého jsou tentýž člověk.
pub(super) fn against(
    this: &TreeData,
    t: &PersonRow,
    other: &TreeData,
    o: &PersonRow,
) -> Option<Against> {
    let day = |p: &PersonRow| p.event("birth")?.date()?.exact_day();
    let days = day(t).zip(day(o)).map(|(a, b)| (a - b).abs());
    let parents = parents(this, t, other, o);
    let common = parents.contains(&Parent::Same);

    if !common {
        let others = parents.iter().filter(|p| **p == Parent::Other).count();
        let given = parents.iter().filter(|p| **p == Parent::OtherGiven).count();
        // u stejného dne narození je spíš chyba v jednom z rodičů než dva různí lidé
        if others == 2 || days != Some(0) && (others == 1 || given == 2) {
            return Some(Against::Parents);
        }
        if days != Some(0)
            && surname_match(&birth_surname(this, t), &birth_surname(other, o))
                == SurnameMatch::None
        {
            return Some(Against::BirthSurname);
        }
    }
    // stejní rodiče: jiné datum v témže roce je oprava, o rok později už další dítě téhož jména
    let differs = days.is_some_and(|d| {
        if common {
            d >= NEXT_CHILD
        } else {
            d > DATE_SLIP
        }
    });
    differs.then_some(Against::BirthDate)
}
