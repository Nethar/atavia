//! Dotazník pro příbuzné: z vybraných osob se připraví údaje, ze kterých rozhraní
//! sestaví samostatnou stránku HTML. Příbuzný ji otevře v prohlížeči, doplní a opraví
//! údaje a odpovědi pošle zpět jako text (e-mailem) nebo soubor.

use std::collections::{HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::card::{CardEvent, PersonCard};
use crate::model::{NameKind, PersonId};
use crate::store::{Store, StoreError};

pub mod answers;

/// Nejvíc osob v jednom dotazníku (víc by příbuzný stejně nevyplnil).
pub const MAX_PERSONS: usize = 150;
/// Kolik generací předků nebo potomků dotazník projde.
pub const MAX_GENERATIONS: u32 = 5;

/// Koho dotazník obsahuje.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Osoba, rodiče, sourozenci, partneři a děti.
    Family,
    /// Osoba a její předci.
    Ancestors,
    /// Osoba, její potomci a jejich partneři.
    Descendants,
}

/// Svazek osoby s partnerem (sňatek) v dotazníku.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QUnion {
    pub family: i64,
    pub partner: Option<PersonId>,
    pub partner_name: String,
    pub marriage_date: String,
    pub marriage_place: String,
}

/// Osoba v dotazníku s údaji, které může příbuzný opravit nebo doplnit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QPerson {
    pub id: PersonId,
    /// Kód pohlaví (M, F, U).
    pub sex: String,
    pub name: String,
    pub given: String,
    pub surname: String,
    pub birth_surname: String,
    pub birth_date: String,
    pub birth_place: String,
    pub death_date: String,
    pub death_place: String,
    pub occupation: String,
    pub living: bool,
    pub father: Option<PersonId>,
    pub father_name: String,
    pub mother: Option<PersonId>,
    pub mother_name: String,
    pub unions: Vec<QUnion>,
    /// Děti (id a jméno), i ty, které v dotazníku nejsou.
    pub children: Vec<(PersonId, String)>,
}

/// Údaje dotazníku.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Questionnaire {
    /// Náhodný kód dotazníku (aby se odpovědi daly přiřadit a koncept v prohlížeči nepletl).
    pub token: String,
    pub tree_name: String,
    pub root: PersonId,
    pub persons: Vec<QPerson>,
}

fn event<'a>(card: &'a PersonCard, kind: &str) -> Option<&'a CardEvent> {
    card.events.iter().find(|e| e.kind == kind)
}

fn date_place(e: Option<&CardEvent>) -> (String, String) {
    e.map(|e| (e.date.clone(), e.place.clone()))
        .unwrap_or_default()
}

fn token(seed: &str) -> String {
    use sha2::{Digest, Sha256};
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let hash = Sha256::digest(format!("{seed}/{nanos}").as_bytes());
    hash.iter().take(6).map(|b| format!("{b:02x}")).collect()
}

fn to_qperson(card: &PersonCard) -> QPerson {
    let primary = card
        .names
        .iter()
        .find(|n| n.kind == NameKind::Primary)
        .or(card.names.first());
    let birth_surname = card
        .names
        .iter()
        .find(|n| n.kind == NameKind::Birth)
        .map(|n| n.surname.clone())
        .unwrap_or_default();
    let (birth_date, birth_place) = date_place(event(card, "birth"));
    let (death_date, death_place) = date_place(event(card, "death"));
    let occupation = event(card, "occupation")
        .map(|e| crate::event_note::first_line(&e.description).to_string())
        .unwrap_or_default();
    let parents = card.parents.first();
    let father = parents.and_then(|p| p.father.as_ref());
    let mother = parents.and_then(|p| p.mother.as_ref());
    QPerson {
        id: card.person.id,
        sex: card.person.sex.code().into(),
        name: card.person.name.clone(),
        given: primary.map(|n| n.given.clone()).unwrap_or_default(),
        surname: primary.map(|n| n.surname.clone()).unwrap_or_default(),
        birth_surname,
        birth_date,
        birth_place,
        death_date,
        death_place,
        occupation,
        living: card.person.living,
        father: father.map(|p| p.id),
        father_name: father.map(|p| p.name.clone()).unwrap_or_default(),
        mother: mother.map(|p| p.id),
        mother_name: mother.map(|p| p.name.clone()).unwrap_or_default(),
        unions: card
            .unions
            .iter()
            .map(|u| {
                let (marriage_date, marriage_place) =
                    date_place(u.events.iter().find(|e| e.kind == "marriage"));
                QUnion {
                    family: u.family_id,
                    partner: u.partner.as_ref().map(|p| p.id),
                    partner_name: u
                        .partner
                        .as_ref()
                        .map(|p| p.name.clone())
                        .unwrap_or_default(),
                    marriage_date,
                    marriage_place,
                }
            })
            .collect(),
        children: card
            .unions
            .iter()
            .flat_map(|u| u.children.iter().map(|c| (c.id, c.name.clone())))
            .collect(),
    }
}

impl Store {
    /// Údaje dotazníku pro osobu `root` a okruh `scope`.
    pub fn questionnaire(&self, root: PersonId, scope: Scope) -> Result<Questionnaire, StoreError> {
        let mut cards: HashMap<PersonId, PersonCard> = HashMap::new();
        let mut order: Vec<PersonId> = Vec::new();
        let mut seen: HashSet<PersonId> = HashSet::new();
        let mut queue: VecDeque<(PersonId, u32)> = VecDeque::from([(root, 0)]);
        while let Some((id, generation)) = queue.pop_front() {
            if order.len() >= MAX_PERSONS || !seen.insert(id) {
                continue;
            }
            let Some(card) = self.person_card(id)? else {
                continue;
            };
            order.push(id);
            let next = Self::next_in_scope(&card, scope, generation);
            cards.insert(id, card);
            queue.extend(next);
        }
        let persons = order.iter().map(|id| to_qperson(&cards[id])).collect();
        let tree_name = self.tree_info()?.name;
        Ok(Questionnaire {
            token: token(&tree_name),
            tree_name,
            root,
            persons,
        })
    }

    /// Koho dál projít od osoby `card` v generaci `generation`.
    fn next_in_scope(card: &PersonCard, scope: Scope, generation: u32) -> Vec<(PersonId, u32)> {
        let parents = card.parents.first();
        let parent_ids = parents
            .into_iter()
            .flat_map(|p| [p.father.as_ref(), p.mother.as_ref()])
            .flatten()
            .map(|p| p.id);
        let partners = card
            .unions
            .iter()
            .filter_map(|u| u.partner.as_ref().map(|p| p.id));
        let children = card
            .unions
            .iter()
            .flat_map(|u| u.children.iter().map(|c| c.id));
        let next: Vec<(PersonId, u32)> = match scope {
            Scope::Family if generation == 0 => parent_ids
                .chain(
                    parents
                        .into_iter()
                        .flat_map(|p| p.siblings.iter().map(|s| s.id)),
                )
                .chain(partners)
                .chain(children)
                .map(|p| (p, 1))
                .collect(),
            Scope::Family => Vec::new(),
            Scope::Ancestors if generation < MAX_GENERATIONS => {
                parent_ids.map(|p| (p, generation + 1)).collect()
            }
            Scope::Ancestors => Vec::new(),
            // potomci a jejich partneři; partner má generaci u32::MAX, dál se neprochází
            Scope::Descendants if generation < MAX_GENERATIONS => partners
                .map(|p| (p, u32::MAX))
                .chain(children.map(|c| (c, generation + 1)))
                .collect(),
            Scope::Descendants => Vec::new(),
        };
        next
    }
}

#[cfg(test)]
mod tests;
