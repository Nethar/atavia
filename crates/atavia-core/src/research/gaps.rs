//! Co v rodokmenu chybí: úplnost vývodu předků po generacích, kde linie končí
//! a kterým předkům chybí datum, místo nebo pramen. Slouží jako vodítko, koho
//! a co hledat dál.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;

use super::online::{Archive, archive_for};
use crate::card::{CardEvent, PersonCard, PersonRef};
use crate::date::GenDate;
use crate::model::PersonId;
use crate::places::gazetteer;
use crate::sources::{SearchCount, searches};
use crate::store::{Store, StoreError};

/// Nejvíc generací předků, které přehled prochází.
pub const MAX_GENERATIONS: u32 = 10;

/// Úplnost jedné generace předků (1 = rodiče, 2 = prarodiče …).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GenerationStat {
    pub generation: u32,
    /// Počet míst ve vývodu (2, 4, 8 …).
    pub expected: u64,
    /// Kolik z nich je v rodokmenu (opakovaný předek se počítá na každém místě).
    pub known: u64,
    /// Kolik z nich obsadil předek, který už ve vývodu je (ztráta předků).
    pub repeated: u64,
}

/// Předek, který je ve vývodu víckrát (rodiče jsou příbuzní). Uvádí se jen
/// první osoba opakované větve, ne už její předci.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RepeatedAncestor {
    pub person: PersonRef,
    /// Na kolika místech vývodu je.
    pub slots: u32,
    /// Nejbližší generace, ve které je.
    pub generation: u32,
}

/// Předek, u kterého linie končí: chybí mu otec, matka nebo oba.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LineEnd {
    pub person: PersonRef,
    pub generation: u32,
    pub missing_father: bool,
    pub missing_mother: bool,
    /// Rok narození (nebo křtu), je-li známý.
    pub birth_year: Option<i32>,
    /// Místo narození (nebo křtu).
    pub place: String,
    /// Archiv s matrikami pro místo narození, kde hledat rodiče.
    pub archive: Option<Archive>,
}

/// Přehled toho, co ve vývodu osoby chybí.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TreeGaps {
    pub root: PersonRef,
    /// Generace od rodičů po poslední, ve které je aspoň jeden předek, a jedna prázdná za ní.
    pub generations: Vec<GenerationStat>,
    /// Počet různých známých předků.
    pub ancestors: usize,
    /// Kde linie končí, od nejbližších generací.
    pub ends: Vec<LineEnd>,
    /// Opakovaní předci, od nejbližších generací.
    pub repeated: Vec<RepeatedAncestor>,
    pub no_birth_date: Vec<PersonRef>,
    pub no_birth_place: Vec<PersonRef>,
    /// Zemřelí předkové bez data úmrtí.
    pub no_death_date: Vec<PersonRef>,
    /// Předkové bez jediného pramene.
    pub no_sources: Vec<PersonRef>,
    /// Kolik knih je u osoby prohledaných a kolik zbývá („Kde už jsem hledal“); jen osoby,
    /// které nějaký záznam mají.
    pub searches: BTreeMap<PersonId, SearchCount>,
}

fn first<'a>(card: &'a PersonCard, kinds: &[&str]) -> Option<&'a CardEvent> {
    kinds
        .iter()
        .find_map(|k| card.events.iter().find(|e| e.kind == *k))
}

fn has_date(e: Option<&CardEvent>) -> bool {
    e.is_some_and(|e| !e.date.trim().is_empty())
}

fn has_place(card: &PersonCard, kinds: &[&str]) -> Option<String> {
    kinds.iter().find_map(|k| {
        card.events
            .iter()
            .find(|e| e.kind == *k && !e.place.trim().is_empty())
            .map(|e| e.place.trim().to_string())
    })
}

/// Vlastní rodiče (adoptivní nejsou předci).
fn parents(card: &PersonCard) -> (Option<PersonId>, Option<PersonId>) {
    match card.parents.iter().find(|f| f.relation == "birth") {
        Some(f) => (f.own_father().map(|p| p.id), f.own_mother().map(|p| p.id)),
        None => (None, None),
    }
}

impl Store {
    /// Co chybí ve vývodu předků osoby (`None`, když osoba neexistuje).
    pub fn tree_gaps(&self, root: PersonId) -> Result<Option<TreeGaps>, StoreError> {
        let mut cards: HashMap<PersonId, PersonCard> = HashMap::new();
        if !self.load_card(&mut cards, root)? {
            return Ok(None);
        }

        let mut generations = Vec::new();
        // nejbližší generace, ve které se předek objevil (kvůli opakovaným předkům)
        let mut first_gen: HashMap<PersonId, u32> = HashMap::new();
        let mut order: Vec<PersonId> = Vec::new();
        // místo ve vývodu: osoba a zda už ve vývodu byla dřív
        let mut level: Vec<(Option<PersonId>, bool)> = vec![(Some(root), false)];
        let mut slots: HashMap<PersonId, u32> = HashMap::new();
        let mut entry: Vec<PersonId> = Vec::new();
        for generation in 1..=MAX_GENERATIONS {
            let mut next = Vec::with_capacity(level.len() * 2);
            for (slot, child_repeated) in &level {
                match slot {
                    Some(id) => {
                        let (f, m) = parents(&cards[id]);
                        for p in [f, m] {
                            let p = match p {
                                Some(p) if self.load_card(&mut cards, p)? => p,
                                _ => {
                                    next.push((None, false));
                                    continue;
                                }
                            };
                            let count = slots.entry(p).or_insert(0);
                            *count += 1;
                            let repeated = *count > 1;
                            // začátek opakované větve: dítě na tomto místě opakované není
                            if repeated && !child_repeated && !entry.contains(&p) {
                                entry.push(p);
                            }
                            next.push((Some(p), repeated));
                        }
                    }
                    None => next.extend([(None, false), (None, false)]),
                }
            }
            let known = next.iter().filter(|(p, _)| p.is_some()).count() as u64;
            let repeated = next.iter().filter(|(_, r)| *r).count() as u64;
            generations.push(GenerationStat {
                generation,
                expected: 1u64 << generation,
                known,
                repeated,
            });
            for id in next.iter().filter_map(|(p, _)| *p) {
                if let std::collections::hash_map::Entry::Vacant(e) = first_gen.entry(id) {
                    e.insert(generation);
                    order.push(id);
                }
            }
            if known == 0 {
                break;
            }
            level = next;
        }
        let mut repeated = Vec::new();
        for id in entry {
            repeated.push(RepeatedAncestor {
                person: cards[&id].person.clone(),
                slots: slots[&id],
                generation: first_gen[&id],
            });
        }
        repeated.sort_by_key(|r| r.generation);

        let mut ends = Vec::new();
        let mut no_birth_date = Vec::new();
        let mut no_birth_place = Vec::new();
        let mut no_death_date = Vec::new();
        let mut no_sources = Vec::new();
        let mut seen = HashSet::new();
        let mut archives: HashMap<String, Option<Archive>> = HashMap::new();
        // vlastní osoba se do seznamů chybějících údajů počítá také
        for id in std::iter::once(root).chain(order.iter().copied()) {
            if !seen.insert(id) {
                continue;
            }
            let card = &cards[&id];
            let generation = first_gen.get(&id).copied().unwrap_or(0);
            let birth = first(card, &["birth", "baptism"]);
            let place = has_place(card, &["birth", "baptism"]);
            if !has_date(birth) {
                no_birth_date.push(card.person.clone());
            }
            if place.is_none() {
                no_birth_place.push(card.person.clone());
            }
            if !card.person.living && !has_date(first(card, &["death", "burial"])) {
                no_death_date.push(card.person.clone());
            }
            if card.citations.is_empty() && card.events.iter().all(|e| e.citations.is_empty()) {
                no_sources.push(card.person.clone());
            }
            let (f, m) = parents(card);
            // „otec neznámý“: hledat ho nemá smysl
            let missing_father = f.is_none() && !card.father_unknown;
            if (missing_father || m.is_none()) && generation < MAX_GENERATIONS {
                let place = place.unwrap_or_default();
                let archive = if place.is_empty() {
                    None
                } else {
                    archives
                        .entry(place.clone())
                        .or_insert_with(|| place_archive(&place))
                        .clone()
                };
                ends.push(LineEnd {
                    person: card.person.clone(),
                    generation,
                    missing_father,
                    missing_mother: m.is_none(),
                    birth_year: birth
                        .and_then(|e| GenDate::parse_legacy(&e.date))
                        .and_then(|d| d.sort_key())
                        .map(|k| (k / 10_000) as i32),
                    place,
                    archive,
                });
            }
        }
        ends.sort_by_key(|e| e.generation);

        Ok(Some(TreeGaps {
            root: cards[&root].person.clone(),
            generations,
            ancestors: order.len(),
            ends,
            repeated,
            no_birth_date,
            no_birth_place,
            no_death_date,
            no_sources,
            searches: searches::counts(cards.iter().map(|(id, c)| (*id, c.searches.as_slice()))),
        }))
    }
}

impl Store {
    /// Načte kartu osoby do mezipaměti; vrátí false, když osoba neexistuje.
    fn load_card(
        &self,
        cards: &mut HashMap<PersonId, PersonCard>,
        id: PersonId,
    ) -> Result<bool, StoreError> {
        if cards.contains_key(&id) {
            return Ok(true);
        }
        match self.person_card(id)? {
            Some(c) => {
                cards.insert(id, c);
                Ok(true)
            }
            None => Ok(false),
        }
    }
}

/// Archiv pro místo podle seznamu obcí (bez znalosti nadřazených míst).
fn place_archive(place: &str) -> Option<Archive> {
    let head = place.split(',').next().unwrap_or_default().trim();
    let head = gazetteer::split_house_number(head)
        .map(|(n, _)| n)
        .unwrap_or_else(|| head.to_string());
    let rest: Vec<&str> = place.split(',').skip(1).map(str::trim).collect();
    let query = std::iter::once(head.as_str())
        .chain(rest)
        .collect::<Vec<_>>()
        .join(", ");
    gazetteer::lookup(&query, 5)
        .into_iter()
        .find(|h| h.kind != "region" && h.kind != "district" && h.country == "CZ")
        .and_then(|h| archive_for(&h.region, &h.district))
}
