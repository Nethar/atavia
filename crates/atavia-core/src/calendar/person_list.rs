//! Seznam osob po generacích vzhledem ke zvolené osobě (jako „Seznam osob“
//! v Ancestry 1), nebo všech osob najednou. Osoby jsou vždy podle abecedy, jiné
//! řazení (klepnutím na sloupec) si udělá okno.

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::model::{PersonId, Sex};
use crate::store::{Store, StoreError};

use super::data::{PersonInfo, TreeData};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListOrder {
    Generations,
    Alphabetical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListPerson {
    pub id: PersonId,
    pub name: String,
    pub sex: Sex,
    pub ident: String,
    pub birth: String,
    /// Klíč pro řazení podle data ([`crate::date::GenDate::sort_key`]), `None` = datum není.
    pub birth_sort: Option<i64>,
    pub birth_place: String,
    pub death: String,
    pub death_sort: Option<i64>,
    pub death_place: String,
    pub residence: String,
    pub education: String,
    pub occupation: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListGroup {
    /// „Generace rodičů“ apod.; u seznamu všech osob najednou prázdné.
    pub label: String,
    /// Generace vzhledem k hlavní osobě (+1 rodiče, −1 děti), `None` = mimo linii.
    pub generation: Option<i32>,
    pub persons: Vec<ListPerson>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonList {
    pub root: Option<String>,
    pub groups: Vec<ListGroup>,
}

/// Název generace vzhledem k hlavní osobě.
pub fn generation_label(g: i32) -> String {
    match g {
        -4..=3 => crate::i18n::text(match g {
            0 => "generation.main",
            1 => "generation.parents",
            2 => "generation.grandparents",
            3 => "generation.great_grandparents",
            -1 => "generation.children",
            -2 => "generation.grandchildren",
            -3 => "generation.great_grandchildren",
            _ => "generation.great_great_grandchildren",
        })
        .to_string(),
        g if g > 0 => tr!("generation.ancestors", n = g),
        g => tr!("generation.descendants", n = -g),
    }
}

fn list_person(p: &PersonInfo) -> ListPerson {
    ListPerson {
        id: p.id,
        name: p.name_with_titles(),
        sex: p.sex,
        ident: p.ident.clone(),
        birth: p.birth.text.clone(),
        birth_sort: p.birth.date.as_ref().and_then(|d| d.sort_key()),
        birth_place: p.birth.place.clone(),
        death: if p.death.text.is_empty() && p.deceased() {
            "?".into()
        } else {
            p.death.text.clone()
        },
        death_sort: p.death.date.as_ref().and_then(|d| d.sort_key()),
        death_place: p.death.place.clone(),
        residence: p.residence.clone(),
        education: p.education.clone(),
        occupation: p.occupation.clone(),
    }
}

/// Generace všech osob spojených s `root` přes rodiče, děti a partnery.
pub(crate) fn generations_from(data: &TreeData, root: PersonId) -> HashMap<PersonId, i32> {
    let unions = data.unions_of();
    let parents = data.parent_families();
    let mut level = HashMap::from([(root, 0)]);
    let mut queue = VecDeque::from([root]);
    while let Some(id) = queue.pop_front() {
        let g = level[&id];
        let mut next: Vec<(PersonId, i32)> = Vec::new();
        for &fi in parents.get(&id).into_iter().flatten() {
            next.extend(data.families[fi].partners().map(|p| (p, g + 1)));
        }
        for &fi in unions.get(&id).into_iter().flatten() {
            let f = &data.families[fi];
            next.extend(f.partners().filter(|p| *p != id).map(|p| (p, g)));
            next.extend(f.children.iter().map(|(c, _)| (*c, g - 1)));
        }
        for (p, pg) in next {
            if let std::collections::hash_map::Entry::Vacant(e) = level.entry(p) {
                e.insert(pg);
                queue.push_back(p);
            }
        }
    }
    level
}

impl Store {
    pub fn person_list(
        &self,
        root: Option<PersonId>,
        order: ListOrder,
    ) -> Result<PersonList, StoreError> {
        let data = self.calendar_data()?;
        let by_name = |a: &&PersonInfo, b: &&PersonInfo| a.sort_name().cmp(&b.sort_name());
        let mut all: Vec<&PersonInfo> = data.persons.iter().collect();
        all.sort_by(by_name);
        let root_name = root.and_then(|r| data.person(r)).map(|p| p.name());
        let groups = match (order, root.filter(|r| data.person(*r).is_some())) {
            (ListOrder::Generations, Some(root)) => {
                let gens = generations_from(&data, root);
                let mut by_gen: HashMap<Option<i32>, Vec<&PersonInfo>> = HashMap::new();
                for p in &all {
                    by_gen.entry(gens.get(&p.id).copied()).or_default().push(p);
                }
                let mut keys: Vec<Option<i32>> = by_gen.keys().copied().collect();
                // předkové první, osoby mimo linii na konci
                keys.sort_by_key(|k| match k {
                    Some(g) => (0, -g),
                    None => (1, 0),
                });
                keys.into_iter()
                    .map(|k| ListGroup {
                        label: match k {
                            Some(g) => generation_label(g),
                            None => tr!("generation.outside"),
                        },
                        generation: k,
                        persons: by_gen[&k].iter().map(|p| list_person(p)).collect(),
                    })
                    .collect()
            }
            _ => vec![ListGroup {
                label: String::new(),
                generation: None,
                persons: all.into_iter().map(list_person).collect(),
            }],
        };
        Ok(PersonList {
            root: root_name,
            groups: groups
                .into_iter()
                .filter(|g| !g.persons.is_empty())
                .collect(),
        })
    }
}
