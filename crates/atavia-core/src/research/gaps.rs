//! Co v rodokmenu chybí: úplnost vývodu předků po generacích, kde linie končí
//! a kterým předkům chybí datum, místo nebo pramen. Slouží jako vodítko, koho
//! a co hledat dál.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::Serialize;

use super::evidence::{EvidenceFact, EvidenceState};
use super::online::{Archive, POLISH_ARCHIVES, SLOVAK_REGISTERS, archive_for, portals};
use crate::card::{CardEvent, PersonCard, PersonRef};
use crate::date::GenDate;
use crate::model::{FamilyId, PersonId};
use crate::places::gazetteer;
use crate::sources::{SearchCount, searches};
use crate::store::{Store, StoreError};

/// Nejvíc generací předků, které přehled prochází.
pub const MAX_GENERATIONS: u32 = 20;
/// Víc míst v jedné generaci už přehled neprochází (samí opakovaní předci dávných rodů).
const MAX_SLOTS: usize = 1 << 16;

/// Úplnost jedné generace předků (1 = rodiče, 2 = prarodiče …).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GenerationStat {
    pub generation: u32,
    /// Kolik míst jde obsadit: 2, 4, 8 … bez míst nad otcem zapsaným jako neznámý.
    pub expected: u64,
    /// Kolik z nich je v rodokmenu (opakovaný předek se počítá na každém místě).
    pub known: u64,
    /// Kolik z nich obsadil předek, který už ve vývodu je (ztráta předků).
    pub repeated: u64,
    /// Místa, která obsadit nejde: „otec neznámý“ a všichni nad ním.
    pub closed: u64,
    /// Chybějící rodiče předků, které už známe; ty se dají hledat hned.
    pub remaining: u64,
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
    /// Nejbližší generace, ve které je.
    pub generation: u32,
    /// Všechny generace, ve kterých je (opakovaný předek jich může mít víc).
    pub generations: Vec<u32>,
    pub missing_father: bool,
    pub missing_mother: bool,
    /// Rok narození (nebo křtu), je-li známý.
    pub birth_year: Option<i32>,
    /// Místo narození (nebo křtu).
    pub place: String,
    /// Archiv s matrikami pro místo narození, kde hledat rodiče.
    pub archive: Option<Archive>,
}

/// Předek, kterému chybí pramen u narození, svatby nebo úmrtí, nebo má zápis bez obrázku.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SourceGap {
    pub person: PersonRef,
    /// Svazek a druhý z partnerů (jen u svatby).
    pub family: Option<FamilyId>,
    pub partner: Option<PersonRef>,
    /// Pramen je zapsaný obecně u celé osoby (u svatby u některého z partnerů).
    pub general: bool,
    /// Druhy událostí se zápisem bez obrázku, každý jednou; prázdný text = zápis u celé osoby.
    pub records: Vec<String>,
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
    /// Předkové bez pramene u narození i u křtu.
    pub no_birth_source: Vec<SourceGap>,
    /// Manželství předků bez pramene u svatby, každé jednou.
    pub no_marriage_source: Vec<SourceGap>,
    /// Zemřelí předkové bez pramene u úmrtí i u pohřbu.
    pub no_death_source: Vec<SourceGap>,
    /// Předkové, kteří mají aspoň jeden zápis z pramene bez obrázku.
    pub no_source_image: Vec<SourceGap>,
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

/// U údaje není žádný zápis z pramene (i neověřený údaj se zápisem pramen má).
fn unsourced(fact: &EvidenceFact) -> bool {
    fact.cited.is_empty() && fact.state != EvidenceState::Living
}

/// U čeho má osoba zápis bez obrázku (viz [`SourceGap::records`]).
fn records_without_image(card: &PersonCard) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let events = card
        .events
        .iter()
        .chain(card.unions.iter().flat_map(|u| &u.events))
        .map(|e| (e.kind.as_str(), &e.citations));
    for (kind, citations) in std::iter::once(("", &card.citations)).chain(events) {
        if citations.iter().any(|c| c.images.is_empty()) && !out.iter().any(|k| k == kind) {
            out.push(kind.to_string());
        }
    }
    out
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

        // počty stejně jako ve Statistice a v Pokrytí; navíc první generace, kde už nikdo není
        let fill = self.pedigree_fill(root)?;
        let mut generations = fill.generations;
        generations.extend(fill.next);

        // generace, ve kterých předek je (opakovaný jich může mít víc)
        let mut in_gens: HashMap<PersonId, BTreeSet<u32>> =
            HashMap::from([(root, BTreeSet::from([0]))]);
        let mut order: Vec<PersonId> = Vec::new();
        // obsazené místo ve vývodu: osoba a zda už ve vývodu byla dřív
        let mut level: Vec<(PersonId, bool)> = vec![(root, false)];
        let mut slots: HashMap<PersonId, u32> = HashMap::new();
        let mut entry: Vec<PersonId> = Vec::new();
        for generation in 1..=MAX_GENERATIONS {
            let mut next = Vec::new();
            for (id, child_repeated) in &level {
                let (f, m) = parents(&cards[id]);
                for p in [f, m].into_iter().flatten() {
                    if !self.load_card(&mut cards, p)? {
                        continue;
                    }
                    let count = slots.entry(p).or_insert(0);
                    *count += 1;
                    let repeated = *count > 1;
                    // začátek opakované větve: dítě na tomto místě opakované není
                    if repeated && !child_repeated && !entry.contains(&p) {
                        entry.push(p);
                    }
                    if !repeated {
                        order.push(p);
                    }
                    in_gens.entry(p).or_default().insert(generation);
                    next.push((p, repeated));
                }
            }
            if next.is_empty() || next.len() > MAX_SLOTS {
                break;
            }
            level = next;
        }
        let first_gen = |id: &PersonId| in_gens[id].first().copied().unwrap_or(0);
        let mut repeated = Vec::new();
        for id in entry {
            repeated.push(RepeatedAncestor {
                person: cards[&id].person.clone(),
                slots: slots[&id],
                generation: first_gen(&id),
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
            let generation = first_gen(&id);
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
                    generations: in_gens[&id].iter().copied().collect(),
                    missing_father,
                    missing_mother: m.is_none(),
                    birth_year: birth
                        .and_then(|e| GenDate::parse_legacy(&e.date))
                        .and_then(|d| d.known_year()),
                    place,
                    archive,
                });
            }
        }
        ends.sort_by_key(|e| e.generation);

        let people: Vec<PersonId> = std::iter::once(root).chain(order.iter().copied()).collect();
        let gaps = self.source_gaps(&people, &cards)?;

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
            no_birth_source: gaps.birth,
            no_marriage_source: gaps.marriage,
            no_death_source: gaps.death,
            no_source_image: gaps.image,
        }))
    }
}

#[derive(Default)]
struct SourceGaps {
    birth: Vec<SourceGap>,
    marriage: Vec<SourceGap>,
    death: Vec<SourceGap>,
    image: Vec<SourceGap>,
}

impl Store {
    /// Komu chybí pramen u jednotlivých událostí. Co událost dokládá, určuje [`Store::evidence`],
    /// stejně jako ve stromu „Co je doložené“.
    fn source_gaps(
        &self,
        people: &[PersonId],
        cards: &HashMap<PersonId, PersonCard>,
    ) -> Result<SourceGaps, StoreError> {
        let mut out = SourceGaps::default();
        // manželství v pořadí předků, každé jen u prvního z partnerů
        let mut seen = HashSet::new();
        let mut families: Vec<FamilyId> = Vec::new();
        let mut weddings: HashMap<FamilyId, SourceGap> = HashMap::new();
        for id in people {
            let card = &cards[id];
            for u in &card.unions {
                // u partnerů bez svatby pramen svatby nechybí, stejně když druhý z páru není známý
                let wedding = (u.kind != "partners" && u.partner.is_some())
                    || u.events.iter().any(|e| e.kind == "marriage");
                if !wedding || !seen.insert(u.family_id) {
                    continue;
                }
                let partner_general = match &u.partner {
                    Some(p) => match cards.get(&p.id) {
                        Some(c) => !c.citations.is_empty(),
                        None => self
                            .person_card(p.id)?
                            .is_some_and(|c| !c.citations.is_empty()),
                    },
                    None => false,
                };
                families.push(u.family_id);
                weddings.insert(
                    u.family_id,
                    SourceGap {
                        person: card.person.clone(),
                        family: Some(u.family_id),
                        partner: u.partner.clone(),
                        general: !card.citations.is_empty() || partner_general,
                        records: Vec::new(),
                    },
                );
            }
        }
        let evidence = self.evidence(people, &families)?;
        for p in &evidence.people {
            let card = &cards[&p.id];
            let gap = |records| SourceGap {
                person: card.person.clone(),
                family: None,
                partner: None,
                general: !card.citations.is_empty(),
                records,
            };
            if unsourced(&p.birth) {
                out.birth.push(gap(Vec::new()));
            }
            if unsourced(&p.death) {
                out.death.push(gap(Vec::new()));
            }
            let records = records_without_image(card);
            if !records.is_empty() {
                out.image.push(gap(records));
            }
        }
        for u in evidence.unions.iter().filter(|u| unsourced(&u.marriage)) {
            out.marriage.extend(weddings.remove(&u.id));
        }
        Ok(out)
    }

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
    let hits = gazetteer::lookup(&query, 5);
    let town = |country: &str| {
        hits.iter()
            .find(|h| h.kind != "region" && h.kind != "district" && h.country == country)
    };
    match town("CZ") {
        Some(h) => archive_for(&h.region, &h.district),
        // slovenské církevní matriky jsou na jednom místě
        None => town("SK")
            .map(|_| SLOVAK_REGISTERS)
            .or_else(|| town("PL").map(|_| POLISH_ARCHIVES))
            .or_else(|| {
                let h = town("AT").or_else(|| town("DE"))?;
                let found = portals(&h.country, &h.region, &h.district);
                // u víc portálů není jasné, který to je
                (found.len() == 1).then(|| found[0].clone())
            }),
    }
}
