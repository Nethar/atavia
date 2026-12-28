//! Co přibylo: porovná rodokmen s jeho starším stavem (zálohou) a vybere z předků osoby
//! jen ty větve, kde se něco našlo: nového předka, zápis z pramene nebo dosud neznámý údaj.
//!
//! Porovnávají se výsledné stavy, ne jednotlivé úpravy, takže nezáleží na tom, jestli údaj
//! přišel z GEDCOM, nebo ho někdo napsal. Opravy textů, poznámky a obrázky se nepočítají.

use std::collections::{HashMap, HashSet, VecDeque};

use rusqlite::Connection;
use serde::Serialize;

use super::evidence::{self, EvidenceFact, EvidenceState, Row};
use crate::card::PersonRef;
use crate::model::{FamilyId, PersonId};
use crate::store::{Store, StoreError};

/// Pojistka proti kruhu v rodičích.
const MAX_GENERATIONS: u32 = 100;

/// V čem je údaj dál než dřív.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Gain {
    /// Přibyl zápis z pramene.
    Record,
    /// Údaj dřív nebyl známý, zápis u něj zatím není.
    Filled,
    /// Údaj už není označený jako neověřený.
    Verified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NewsStatus {
    /// Osoba byla mezi předky už dřív.
    Known,
    /// Osoba v rodokmenu dřív nebyla.
    New,
    /// Osoba v rodokmenu byla, ale až teď je mezi předky.
    Joined,
}

/// Údaj a to, co je na něm nového.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NewsFact {
    #[serde(flatten)]
    pub fact: EvidenceFact,
    pub gain: Option<Gain>,
}

/// Předek ve výřezu stromu. Každý je v něm jednou, i když k němu vede víc cest.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NewsNode {
    pub person: PersonRef,
    /// Dítě, nad kterým osoba stojí; `None` u osoby, od které se jde.
    pub child: Option<PersonId>,
    /// Je to matka dítěte `child`.
    pub mother: bool,
    pub status: NewsStatus,
    /// U dítěte je osoba zapsaná jako neověřený rodič.
    pub unverified: bool,
    /// Rodič dřív neověřený byl a už není.
    pub parent_verified: bool,
    pub birth: NewsFact,
    pub death: NewsFact,
    /// Děti, přes které je osoba předkem, je-li jich víc.
    pub through: Vec<String>,
}

/// Svatba rodičů dítěte `child`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NewsUnion {
    pub child: PersonId,
    pub marriage: NewsFact,
}

/// Osoba mimo výřez stromu, u které něco přibylo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NewsOther {
    pub person: PersonRef,
    pub new: bool,
    pub birth: Option<Gain>,
    pub death: Option<Gain>,
    pub marriage: Option<Gain>,
}

/// Souhrn za celý rodokmen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct NewsSummary {
    /// Noví nebo nově připojení předci.
    pub ancestors: usize,
    pub people: usize,
    /// Údaje, ke kterým přibyl zápis.
    pub records: usize,
    /// Doplněné nebo ověřené údaje osob, které v rodokmenu už byly.
    pub facts: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct News {
    pub summary: NewsSummary,
    /// Od osoby nahoru; dítě je vždy před svými rodiči. Bez novinek jen osoba sama.
    pub nodes: Vec<NewsNode>,
    pub unions: Vec<NewsUnion>,
    pub others: Vec<NewsOther>,
}

/// Údaj ve snímku a druhy událostí, u kterých je zápis.
#[derive(Debug, Clone, Default)]
struct Fact {
    fact: EvidenceFact,
    cited: Vec<String>,
}

impl Fact {
    fn new(rows: &[Row], kinds: &[&str]) -> Self {
        Fact {
            fact: evidence::fact(rows, kinds),
            cited: rows
                .iter()
                .filter(|r| r.cited && kinds.contains(&r.kind.as_str()))
                .map(|r| r.kind.clone())
                .collect(),
        }
    }

    fn gain(&self, old: &Fact) -> Option<Gain> {
        use EvidenceState as S;
        let (now, before) = (&self.fact, &old.fact);
        match now.state {
            // i další zápis se počítá: narození doložené dřív jen ze svatby teď má i křest
            S::Record => (before.state != S::Record
                || self.cited.iter().any(|k| !old.cited.contains(k)))
            .then_some(Gain::Record),
            S::Known if matches!(before.state, S::Unknown | S::Living) => Some(Gain::Filled),
            S::Known if before.unverified && !now.unverified => Some(Gain::Verified),
            _ => None,
        }
    }

    fn news(&self, old: &Fact) -> NewsFact {
        NewsFact {
            fact: self.fact.clone(),
            gain: self.gain(old),
        }
    }
}

#[derive(Debug, Clone, Default)]
struct PersonFacts {
    birth: Fact,
    death: Fact,
}

#[derive(Debug, Clone)]
struct Union {
    partners: Vec<PersonId>,
    marriage: Fact,
}

/// Předek a dítě, přes které k němu vede nejkratší cesta.
struct Step {
    child: Option<PersonId>,
    mother: bool,
    /// Všechny děti, přes které je osoba předkem.
    through: Vec<PersonId>,
}

/// Údaje rodokmenu potřebné k porovnání.
pub struct Snapshot {
    people: HashMap<PersonId, PersonFacts>,
    unions: HashMap<FamilyId, Union>,
    unverified: HashSet<(PersonId, PersonId)>,
    ancestors: HashMap<PersonId, Step>,
    /// Předci v pořadí po generacích.
    order: Vec<PersonId>,
}

impl Snapshot {
    /// Stav rodokmenu; `root` je osoba, jejíž předci se porovnávají.
    pub fn new(store: &Store, root: PersonId) -> Result<Self, StoreError> {
        let conn = &store.conn;
        let mut events = evidence::all_rows(conn, "person_id")?;
        let mut people = HashMap::new();
        let mut stmt = conn.prepare("SELECT id, living FROM person")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let (id, living): (PersonId, bool) = (r.get(0)?, r.get(1)?);
            let events = events.remove(&id).unwrap_or_default();
            let mut death = Fact::new(&events, &["death", "burial"]);
            if living && death.fact.state == EvidenceState::Unknown {
                death.fact.state = EvidenceState::Living;
            }
            let birth = Fact::new(&events, &["birth", "baptism"]);
            people.insert(id, PersonFacts { birth, death });
        }
        let (ancestors, order) = ancestors(store, root, &people)?;
        Ok(Snapshot {
            people,
            unions: unions(conn)?,
            unverified: crate::relation::unverified::all(conn)?,
            ancestors,
            order,
        })
    }

    /// Dřívější podoba svazku. Čísla rodin se po smazání mohou použít znovu, proto rozhodují
    /// partneři; svazku, kterému jen přibyl druhý partner, zůstalo číslo.
    fn union_before(&self, id: FamilyId, now: &Union) -> Fact {
        let same = self.unions.get(&id);
        same.filter(|u| u.partners.iter().all(|p| now.partners.contains(p)))
            .or_else(|| {
                self.unions
                    .values()
                    .find(|u| u.partners == now.partners && !u.partners.is_empty())
            })
            .map(|u| u.marriage.clone())
            .unwrap_or_default()
    }
}

fn unions(conn: &Connection) -> Result<HashMap<FamilyId, Union>, StoreError> {
    let mut events = evidence::all_rows(conn, "family_id")?;
    let mut stmt = conn.prepare("SELECT id, partner1, partner2 FROM family")?;
    let mut rows = stmt.query([])?;
    let mut out = HashMap::new();
    while let Some(r) = rows.next()? {
        let id = r.get(0)?;
        let pair: [Option<PersonId>; 2] = [r.get(1)?, r.get(2)?];
        let mut partners: Vec<PersonId> = pair.into_iter().flatten().collect();
        partners.sort_unstable();
        let marriage = Fact::new(&events.remove(&id).unwrap_or_default(), &["marriage"]);
        out.insert(id, Union { partners, marriage });
    }
    Ok(out)
}

type Ancestors = (HashMap<PersonId, Step>, Vec<PersonId>);

fn ancestors(
    store: &Store,
    root: PersonId,
    people: &HashMap<PersonId, PersonFacts>,
) -> Result<Ancestors, StoreError> {
    let mut steps: HashMap<PersonId, Step> = HashMap::new();
    let mut order = Vec::new();
    if !people.contains_key(&root) {
        return Ok((steps, order));
    }
    let first = Step {
        child: None,
        mother: false,
        through: Vec::new(),
    };
    steps.insert(root, first);
    let mut queue = VecDeque::from([(root, 0u32)]);
    while let Some((id, generation)) = queue.pop_front() {
        order.push(id);
        if generation >= MAX_GENERATIONS {
            continue;
        }
        let (father, mother) = store.fan_parents(id)?;
        for (parent, mother) in [(father, false), (mother, true)] {
            let Some(parent) = parent else { continue };
            if let Some(step) = steps.get_mut(&parent) {
                step.through.push(id);
                continue;
            }
            let step = Step {
                child: Some(id),
                mother,
                through: vec![id],
            };
            steps.insert(parent, step);
            queue.push_back((parent, generation + 1));
        }
    }
    Ok((steps, order))
}

impl Store {
    /// Co v rodokmenu přibylo od stavu `old`; `now` je dnešní stav pro tutéž osobu.
    pub fn news(&self, old: &Snapshot, now: &Snapshot) -> Result<News, StoreError> {
        let unknown = PersonFacts::default();
        let before = |id: PersonId| old.people.get(&id).unwrap_or(&unknown);
        let is_new = |id: PersonId| !old.people.contains_key(&id);
        let mut summary = NewsSummary::default();
        let mut count = |gain: Option<Gain>, new: bool| match gain {
            Some(Gain::Record) => summary.records += 1,
            Some(_) if !new => summary.facts += 1,
            _ => {}
        };

        // co je nového u jednotlivých osob
        let mut others: HashMap<PersonId, NewsOther> = HashMap::new();
        for (&id, facts) in &now.people {
            let (new, was) = (is_new(id), before(id));
            let (birth, death) = (facts.birth.gain(&was.birth), facts.death.gain(&was.death));
            count(birth, new);
            count(death, new);
            if (new || birth.is_some() || death.is_some())
                && let Some(person) = self.person_ref(id)?
            {
                let other = NewsOther {
                    person,
                    new,
                    birth,
                    death,
                    marriage: None,
                };
                others.insert(id, other);
            }
        }
        let status = |id: PersonId| match () {
            () if is_new(id) => NewsStatus::New,
            () if !old.ancestors.contains_key(&id) => NewsStatus::Joined,
            () => NewsStatus::Known,
        };
        let parent_verified = |id: PersonId| {
            now.ancestors[&id].child.is_some_and(|c| {
                old.unverified.contains(&(c, id)) && !now.unverified.contains(&(c, id))
            })
        };

        // svatby; svazek rodičů předka patří do stromu, ostatní do seznamu
        let mut parents_union: HashMap<PersonId, FamilyId> = HashMap::new();
        for &id in &now.order {
            if let Some(link) = crate::relation::own_link(&self.conn, id)? {
                parents_union.insert(id, link.family);
            }
        }
        let in_tree: HashSet<FamilyId> = parents_union.values().copied().collect();
        let mut marriages: HashMap<FamilyId, NewsFact> = HashMap::new();
        for (&id, union) in &now.unions {
            let news = union.marriage.news(&old.union_before(id, union));
            count(news.gain, union.partners.iter().any(|&p| is_new(p)));
            if news.gain.is_some() && !in_tree.contains(&id) {
                let holder = union
                    .partners
                    .iter()
                    .find(|p| !now.ancestors.contains_key(p))
                    .or(union.partners.first());
                if let Some(&p) = holder
                    && let Some(person) = self.person_ref(p)?
                {
                    let other = others.entry(p).or_insert(NewsOther {
                        person,
                        new: false,
                        birth: None,
                        death: None,
                        marriage: None,
                    });
                    other.marriage = news.gain;
                }
            }
            marriages.insert(id, news);
        }

        // předci s novinkou, jejich partneři a cesta od nich dolů
        let mut shown: HashSet<PersonId> = now.order.first().copied().into_iter().collect();
        let mut keep = |mut id: PersonId| {
            while shown.insert(id) {
                match now.ancestors[&id].child {
                    Some(child) => id = child,
                    None => break,
                }
            }
        };
        for &id in now.order.iter().skip(1) {
            let step = &now.ancestors[&id];
            let child = step.child.expect("předek má dítě");
            let gained = others
                .get(&id)
                .is_some_and(|o| o.birth.is_some() || o.death.is_some());
            let fresh = status(id) != NewsStatus::Known;
            summary.ancestors += usize::from(fresh);
            let wedding = parents_union
                .get(&child)
                .and_then(|f| marriages.get(f))
                .is_some_and(|m| m.gain.is_some());
            if fresh || gained || wedding || parent_verified(id) {
                keep(id);
            }
            // k novému předkovi i druhý rodič téhož dítěte
            if fresh {
                let (father, mother) = self.fan_parents(child)?;
                for mate in [father, mother].into_iter().flatten() {
                    if now
                        .ancestors
                        .get(&mate)
                        .is_some_and(|s| s.child == Some(child))
                    {
                        keep(mate);
                    }
                }
            }
        }
        summary.people = now.people.keys().filter(|&&p| is_new(p)).count();

        let mut nodes = Vec::new();
        let mut unions = Vec::new();
        for &id in now.order.iter().filter(|p| shown.contains(p)) {
            let Some(person) = self.person_ref(id)? else {
                continue;
            };
            let (step, facts, was) = (&now.ancestors[&id], &now.people[&id], before(id));
            let through = if step.through.len() > 1 {
                self.refs(step.through.iter().copied())?
                    .into_iter()
                    .map(|p| p.name)
                    .collect()
            } else {
                Vec::new()
            };
            nodes.push(NewsNode {
                person,
                child: step.child,
                mother: step.mother,
                status: status(id),
                unverified: step
                    .child
                    .is_some_and(|c| now.unverified.contains(&(c, id))),
                parent_verified: parent_verified(id),
                birth: facts.birth.news(&was.birth),
                death: facts.death.news(&was.death),
                through,
            });
            // druhá svatba předka zůstává v seznamu, ostatní je vidět ve stromu
            if let Some(other) = others.get_mut(&id) {
                (other.new, other.birth, other.death) = (false, None, None);
                if other.marriage.is_none() {
                    others.remove(&id);
                }
            }
            if let Some(marriage) = parents_union.get(&id).and_then(|f| marriages.get(f)) {
                let marriage = marriage.clone();
                unions.push(NewsUnion {
                    child: id,
                    marriage,
                });
            }
        }
        let mut others: Vec<NewsOther> = others.into_values().collect();
        others.sort_by_key(|o| {
            let p = &o.person;
            (
                !o.new,
                p.surname.to_lowercase(),
                p.given.to_lowercase(),
                p.id,
            )
        });
        Ok(News {
            summary,
            nodes,
            unions,
            others,
        })
    }
}

/// Čas před `days` dny ve tvaru, v jakém ho mají zálohy (UTC).
pub fn days_ago(days: u32) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let iso = crate::edit::iso_at(now - i64::from(days) * 86_400);
    format!("{} {}", &iso[..10], &iso[11..19])
}
