//! „Svatby a rodiče“: rekordy v rodině (nejmladší nevěsta, nejdelší manželství, nejstarší
//! babička …), společné pro program i web.
//!
//! Rodiče, prarodiče a praprarodiče se počítají jen po vlastních rodičích. Kdo se narození
//! vnoučete nebo pravnoučete nedožil, se nepočítá; do nejvyššího věku se dostane jen ten,
//! o kom se ví, že tehdy žil. Nemožný věk (nevěsta v kolébce, matka po dvoustých narozeninách)
//! je chyba v datech a přeskočí se, jinak by zakryl skutečný rekord.

use std::cmp::Ordering;
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::model::{PersonId, Sex};

use super::age::{Age, Moment};
use super::highlights::{Input, InputEvent, InputPerson, first_date};
use super::stats::{MAX_AGE, MAX_LIVING_AGE, Record, StatPerson};

/// Mladší nevěsta, ženich nebo rodič je chyba v datech; u prarodičů dvojnásobek, u praprarodičů
/// trojnásobek.
const MIN_AGE: i32 = 10;

/// Skupina rekordů s nadpisem.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordGroup {
    /// „Rodiče“
    pub title: String,
    /// Čí věk se počítá: „věk při narození dítěte“.
    pub note: String,
    pub records: Vec<Record>,
}

/// Nejlepší dosavadní věk a komu patří; při shodě zůstává první.
struct Best<T> {
    highest: bool,
    found: Option<(Age, T)>,
}

impl<T> Best<T> {
    fn new(highest: bool) -> Self {
        Self {
            highest,
            found: None,
        }
    }

    fn add(&mut self, age: Age, who: T) {
        if self
            .found
            .as_ref()
            .is_none_or(|(best, _)| age.rank(best, self.highest) == Ordering::Less)
        {
            self.found = Some((age, who));
        }
    }
}

/// Bod v čase první vyplněné události daného druhu.
fn moment(events: &[InputEvent], kind: &str) -> Option<Moment> {
    Moment::of(first_date(events, kind)?)
}

struct Life<'a> {
    person: &'a InputPerson,
    birth: Option<Moment>,
    death: Option<Moment>,
    /// Osoba dnes žije.
    alive: bool,
}

impl Life<'_> {
    /// Žila osoba v daný den? `None`, když se to neví.
    fn alive_at(&self, day: Moment) -> Option<bool> {
        match self.death {
            Some(death) => Some(death.compare(day) != Ordering::Less),
            None => self.alive.then_some(true),
        }
    }
}

pub(super) fn compute(
    input: &Input,
    person: &dyn Fn(PersonId) -> Option<StatPerson>,
) -> Vec<RecordGroup> {
    let today = Moment::exact(input.today);
    let lives: HashMap<PersonId, Life> = input
        .persons
        .iter()
        .map(|p| {
            let birth = moment(&p.events, "birth");
            // osoba bez úmrtí starší než 110 let nejspíš jen nemá úmrtí zapsané
            let too_old = birth
                .and_then(|b| Age::between(b, today))
                .is_some_and(|a| f64::from(a.years) >= MAX_LIVING_AGE);
            let life = Life {
                person: p,
                birth,
                death: moment(&p.events, "death").or_else(|| moment(&p.events, "burial")),
                alive: p.living && !too_old,
            };
            (p.id, life)
        })
        .collect();
    let record = |label: String, age: Age, ids: &[PersonId]| Record {
        label,
        value: age.detailed(),
        persons: ids.iter().filter_map(|id| person(*id)).collect(),
    };

    let mut groups = vec![RecordGroup {
        title: tr!("web.stats.weddings"),
        note: tr!("stats.age_at_wedding"),
        records: weddings(input, &lives, today, &record),
    }];

    // vlastní děti každé osoby
    let mut children: HashMap<PersonId, Vec<PersonId>> = HashMap::new();
    for f in &input.families {
        for &parent in &f.partners {
            children.entry(parent).or_default().extend(
                f.children
                    .iter()
                    .filter(|&&c| !f.not_own.contains(&(c, parent))),
            );
        }
    }
    let next = |ids: &[PersonId]| -> Vec<PersonId> {
        ids.iter()
            .filter_map(|id| children.get(id))
            .flatten()
            .copied()
            .collect()
    };
    let titles = [
        (tr!("web.stats.parents"), tr!("stats.age_at_child")),
        (
            tr!("web.stats.grandparents"),
            tr!("stats.age_at_grandchild"),
        ),
        (
            tr!("web.stats.great_grandparents"),
            tr!("stats.age_at_great_grandchild"),
        ),
    ];
    // [nejmladší, nejstarší, nejvyšší věk při prvním] pro ženy a muže v každé generaci
    let slots = || [false, true, true].map(Best::new);
    let mut best: [[[Best<PersonId>; 3]; 2]; 3] = std::array::from_fn(|_| [slots(), slots()]);
    for p in &input.persons {
        let life = &lives[&p.id];
        let (Some(birth), Some(sex)) = (life.birth, sex_index(life.person.sex)) else {
            continue;
        };
        let mut descendants = vec![p.id];
        for (generation, slots) in best.iter_mut().enumerate() {
            descendants = next(&descendants);
            let mut first: Option<(Moment, bool)> = None;
            for born in descendants.iter().filter_map(|id| lives.get(id)?.birth) {
                // dítě se může narodit i po smrti otce, vnouče už prarodiče nemá
                let alive = if generation == 0 {
                    Some(true)
                } else {
                    life.alive_at(born)
                };
                if alive == Some(false) {
                    continue;
                }
                let youngest = MIN_AGE * (generation as i32 + 1);
                let Some(age) = plausible(birth, born, youngest) else {
                    continue;
                };
                slots[sex][0].add(age, p.id);
                if alive == Some(true) {
                    slots[sex][1].add(age, p.id);
                }
                if first.is_none_or(|(f, _)| born.approx_days() < f.approx_days()) {
                    first = Some((born, alive == Some(true)));
                }
            }
            if let Some((born, true)) = first
                && let Some(age) = Age::between(birth, born)
            {
                slots[sex][2].add(age, p.id);
            }
        }
    }
    for (((title, note), slots), labels) in titles.into_iter().zip(best).zip(labels()) {
        let [women, men] = slots;
        let [women_labels, men_labels] = labels;
        // nejmladší žena a muž, nejstarší žena a muž, první dítě ženy a muže
        let records = women
            .into_iter()
            .zip(women_labels)
            .zip(men.into_iter().zip(men_labels))
            .flat_map(|(w, m)| [w, m])
            .filter_map(|(b, label)| b.found.map(|(age, id)| record(label, age, &[id])))
            .collect();
        groups.push(RecordGroup {
            title,
            note,
            records,
        });
    }
    groups.retain(|g| !g.records.is_empty());
    groups
}

/// Věk, je-li možný.
fn plausible(from: Moment, to: Moment, min: i32) -> Option<Age> {
    Age::between(from, to).filter(|a| (min..=MAX_AGE).contains(&a.years))
}

fn sex_index(sex: Sex) -> Option<usize> {
    match sex {
        Sex::Female => Some(0),
        Sex::Male => Some(1),
        Sex::Unknown => None,
    }
}

/// Popisky po generacích: ženy a muži, vždy nejmladší, nejstarší a při prvním dítěti.
fn labels() -> [[[String; 3]; 2]; 3] {
    [
        [
            [
                tr!("stats.youngest_mother"),
                tr!("stats.oldest_mother"),
                tr!("stats.oldest_first_mother"),
            ],
            [
                tr!("stats.youngest_father"),
                tr!("stats.oldest_father"),
                tr!("stats.oldest_first_father"),
            ],
        ],
        [
            [
                tr!("stats.youngest_grandmother"),
                tr!("stats.oldest_grandmother"),
                tr!("stats.oldest_first_grandmother"),
            ],
            [
                tr!("stats.youngest_grandfather"),
                tr!("stats.oldest_grandfather"),
                tr!("stats.oldest_first_grandfather"),
            ],
        ],
        [
            [
                tr!("stats.youngest_great_grandmother"),
                tr!("stats.oldest_great_grandmother"),
                tr!("stats.oldest_first_great_grandmother"),
            ],
            [
                tr!("stats.youngest_great_grandfather"),
                tr!("stats.oldest_great_grandfather"),
                tr!("stats.oldest_first_great_grandfather"),
            ],
        ],
    ]
}

fn weddings(
    input: &Input,
    lives: &HashMap<PersonId, Life>,
    today: Moment,
    record: &dyn Fn(String, Age, &[PersonId]) -> Record,
) -> Vec<Record> {
    let mut youngest = [Best::new(false), Best::new(false)];
    let mut oldest = [Best::new(true), Best::new(true)];
    let mut shortest = Best::new(false);
    let mut longest = Best::new(true);
    for f in &input.families {
        let Some(wedding) = moment(&f.events, "marriage") else {
            continue;
        };
        for id in &f.partners {
            let Some(life) = lives.get(id) else { continue };
            if let (Some(sex), Some(birth)) = (sex_index(life.person.sex), life.birth)
                && let Some(age) = plausible(birth, wedding, MIN_AGE)
            {
                youngest[sex].add(age, *id);
                oldest[sex].add(age, *id);
            }
        }
        let [a, b] = f.partners[..] else { continue };
        let (Some(a), Some(b)) = (lives.get(&a), lives.get(&b)) else {
            continue;
        };
        // manželství končí rozvodem, jinak úmrtím toho, kdo zemřel dřív; trvá-li, počítá se
        // k dnešku, ale jen do nejdelšího
        let ended = if f.divorced {
            moment(&f.events, "divorce")
        } else {
            // jen skutečné úmrtí: pohřeb by délku na dny zkreslil
            let death = |l: &Life| moment(&l.person.events, "death");
            match (death(a), death(b)) {
                (Some(x), Some(y)) if y.approx_days() < x.approx_days() => Some(y),
                (Some(x), Some(_)) => Some(x),
                (Some(x), None) if b.alive => Some(x),
                (None, Some(y)) if a.alive => Some(y),
                _ => None,
            }
        };
        let lasting = !f.divorced && a.alive && b.alive;
        let Some(end) = ended.or(lasting.then_some(today)) else {
            continue;
        };
        if let Some(length) = plausible(wedding, end, 0) {
            if !lasting {
                shortest.add(length, &f.partners);
            }
            longest.add(length, &f.partners);
        }
    }
    let [young_bride, young_groom] = youngest;
    let [old_bride, old_groom] = oldest;
    let mut out: Vec<Record> = [
        (tr!("stats.youngest_bride"), young_bride),
        (tr!("stats.youngest_groom"), young_groom),
        (tr!("stats.oldest_bride"), old_bride),
        (tr!("stats.oldest_groom"), old_groom),
    ]
    .into_iter()
    .filter_map(|(label, b)| b.found.map(|(age, id)| record(label, age, &[id])))
    .collect();
    out.extend(
        [
            (tr!("stats.shortest_marriage"), shortest),
            (tr!("stats.longest_marriage"), longest),
        ]
        .into_iter()
        .filter_map(|(label, b)| b.found.map(|(age, ids)| record(label, age, ids))),
    );
    out
}
