//! Kontrola smysluplnosti údajů: nerozpoznaná nebo nemožná data a časové
//! rozpory (úmrtí před narozením, rodič mladší než dítě …).
//!
//! Data bývají neúplná nebo přibližná, proto se každé převádí na rozmezí
//! nejdřívějšího a nejpozdějšího možného dne a upozornění vzniká jen tehdy,
//! když si rozmezí odporují s jistotou.

use serde::{Deserialize, Serialize};

use crate::card::PersonRef;
use crate::date::{DateQualifier, GenDate, PartialDate};
use crate::edit::{EventData, PersonData, Relative};
use crate::living::Estimate;
use crate::loops::Loop;
use crate::model::{FamilyId, PersonId, Sex};
use crate::relation;
use crate::store::{Store, StoreError};

/// Upozornění pro formulář. `event` je pořadí události ve formuláři, ke které patří.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warning {
    pub event: Option<usize>,
    pub message: String,
}

/// Kontrola připojení osoby, která už v rodokmenu je.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkCheck {
    pub warnings: Vec<String>,
    /// Připojit nejde, vznikla by smyčka: dvojice osob, jejichž dosavadní vztah tomu brání.
    pub cycle: Option<[PersonId; 2]>,
}

/// Rozmezí možných dnů (klíče `rrrrmmdd`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    min: i64,
    max: i64,
}

const YEAR: i64 = 10_000;

/// Meze kontrol, které si uživatel může nastavit (v Ancestry 1 „Nastavení → Meze“).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CheckLimits {
    /// Rok, před kterým je datum podezřele dávno (nechybí číslice?).
    pub min_year: i32,
    /// Rok, po kterém je datum podezřelé; `None` = upozornit jen na budoucnost.
    pub max_year: Option<i32>,
    /// Nejvyšší věk, kterého se osoba může dožít.
    pub max_age: i64,
    /// Nejnižší věk rodiče při narození dítěte (a partnera při sňatku).
    pub min_parent_age: i64,
    /// Nejvyšší věk matky při narození dítěte.
    pub max_mother_age: i64,
    /// Nejvyšší věk otce při narození dítěte.
    pub max_father_age: i64,
    /// Upozornit, když otec zemřel víc než rok před narozením dítěte.
    pub father_death: bool,
}

impl Default for CheckLimits {
    fn default() -> Self {
        CheckLimits {
            min_year: 1000,
            max_year: None,
            max_age: 120,
            min_parent_age: 12,
            max_mother_age: 55,
            max_father_age: 80,
            father_death: true,
        }
    }
}

static LIMITS: std::sync::RwLock<CheckLimits> = std::sync::RwLock::new(CheckLimits {
    min_year: 1000,
    max_year: None,
    max_age: 120,
    min_parent_age: 12,
    max_mother_age: 55,
    max_father_age: 80,
    father_death: true,
});

/// Nastaví meze kontrol pro celý program (z nastavení uživatele).
pub fn set_check_limits(limits: CheckLimits) {
    *LIMITS.write().unwrap_or_else(|e| e.into_inner()) = limits;
}

/// Platné meze kontrol.
pub fn check_limits() -> CheckLimits {
    *LIMITS.read().unwrap_or_else(|e| e.into_inner())
}

fn day_key(y: i32, m: u8, d: u8) -> i64 {
    y as i64 * YEAR + m as i64 * 100 + d as i64
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn partial_span(d: &PartialDate) -> Span {
    match (d.month, d.day) {
        (Some(m), Some(day)) => Span {
            min: day_key(d.year, m, day),
            max: day_key(d.year, m, day),
        },
        (Some(m), None) => Span {
            min: day_key(d.year, m, 1),
            max: day_key(d.year, m, 31),
        },
        _ => Span {
            min: day_key(d.year, 1, 1),
            max: day_key(d.year, 12, 31),
        },
    }
}

fn span(date: &GenDate) -> Option<Span> {
    const OPEN_MIN: i64 = i64::MIN / 2;
    const OPEN_MAX: i64 = i64::MAX / 2;
    match date {
        GenDate::Single { date, qualifier } => {
            let s = partial_span(date);
            Some(match qualifier {
                DateQualifier::Exact | DateQualifier::Calculated => s,
                DateQualifier::About | DateQualifier::Estimated => Span {
                    min: s.min - 10 * YEAR,
                    max: s.max + 10 * YEAR,
                },
                DateQualifier::Before => Span {
                    min: OPEN_MIN,
                    max: s.max,
                },
                DateQualifier::After => Span {
                    min: s.min,
                    max: OPEN_MAX,
                },
            })
        }
        GenDate::Between { from, to } => Some(Span {
            min: partial_span(from).min,
            max: partial_span(to).max,
        }),
        GenDate::Period { from, to } => Some(Span {
            min: from.map_or(OPEN_MIN, |d| partial_span(&d).min),
            max: to.map_or(OPEN_MAX, |d| partial_span(&d).max),
        }),
        GenDate::Text(_) => None,
    }
}

/// Rozmezí možných dnů data jako klíče `rrrrmmdd` (pro hledání v datech).
pub(crate) fn date_span(date: &GenDate) -> Option<(i64, i64)> {
    span(date).map(|s| (s.min, s.max))
}

fn text_span(text: &str) -> Option<Span> {
    GenDate::parse_legacy(text).as_ref().and_then(span)
}

/// Dnešní datum jako klíč `rrrrmmdd`.
fn today() -> i64 {
    let iso = crate::edit::now_iso();
    let n = |r: std::ops::Range<usize>| iso[r].parse::<i64>().unwrap_or(0);
    n(0..4) * YEAR + n(5..7) * 100 + n(8..10)
}

/// O kolik let se smí lišit jiné datum v rodokmenu, aby dávný rok nebyl podezřelý.
const OLD_NEIGHBOUR: i32 = 150;

/// Dávné letopočty v rodokmenu. Rok 742 je nejspíš překlep, když jsou všichni ostatní
/// z 19. století, ale ne v rodokmenu, kde jsou i jiná data ze stejné doby.
#[derive(Debug, Default)]
struct OldYears(Vec<i32>);

impl OldYears {
    fn new(mut years: Vec<i32>) -> Self {
        years.sort_unstable();
        OldYears(years)
    }

    /// Je v rodokmenu kromě kontrolovaného data (to je v seznamu také) ještě jiné z té doby?
    fn has_neighbour(&self, year: i32) -> bool {
        let from = self.0.partition_point(|&y| y < year - OLD_NEIGHBOUR);
        let to = self.0.partition_point(|&y| y <= year + OLD_NEIGHBOUR);
        to - from >= 2
    }
}

/// Zkontroluje zápis jednoho data. Vrací popis problému, nebo `None`. Rodokmen nezná, takže
/// upozorní na každý dávný rok; s rodokmenem viz `Store::check_date`.
pub fn check_date(text: &str) -> Option<String> {
    check_date_with(text, &check_limits(), &|_| false)
}

/// Kontrola zápisu data se zadanými mezemi. `known_old` říká, zda dávný rok do rodokmenu patří.
fn check_date_with(
    text: &str,
    limits: &CheckLimits,
    known_old: &dyn Fn(i32) -> bool,
) -> Option<String> {
    let date = GenDate::parse_legacy(text)?;
    if let GenDate::Text(_) = date {
        return Some(tr!("check.date_text", date = text.trim()));
    }
    let unclear = crate::date::unclear::read(text).is_some();
    let parts: Vec<PartialDate> = match &date {
        GenDate::Single { date, .. } => vec![*date],
        GenDate::Between { from, to } => vec![*from, *to],
        GenDate::Period { from, to } => from.iter().chain(to.iter()).copied().collect(),
        GenDate::Text(_) => vec![],
    };
    for d in &parts {
        if let (Some(m), Some(day)) = (d.month, d.day)
            && day > days_in_month(d.year, m)
        {
            return Some(tr!(
                "check.no_such_day",
                day = day,
                month = m,
                year = d.year
            ));
        }
        // mez vyšší než výchozí nastavil uživatel, ta platí vždy
        let excused = limits.min_year <= CheckLimits::default().min_year && known_old(d.year);
        // „1xxx“ nebo „20xx“ je v mezích, když do nich zasahuje aspoň část rozmezí
        let other = parts.iter().map(|p| p.year);
        let (newest, oldest) = if unclear {
            (other.clone().max(), other.min())
        } else {
            (Some(d.year), Some(d.year))
        };
        if newest.is_some_and(|y| y < limits.min_year) && !excused {
            return Some(tr!("check.year_too_old", year = d.year));
        }
        if limits.max_year.zip(oldest).is_some_and(|(max, y)| y > max) {
            return Some(tr!("check.year_over_limit", year = d.year));
        }
    }
    if let Some(s) = span(&date)
        && s.min > today()
    {
        return Some(tr!("check.future"));
    }
    if let GenDate::Between { from, to } = &date
        && partial_span(from).min > partial_span(to).max
    {
        return Some(tr!("check.range_reversed"));
    }
    None
}

/// Narození a úmrtí osoby (s náhradou křtem a pohřbem).
struct Life {
    birth: Option<Span>,
    death: Option<Span>,
}

fn life_from_events(events: &[EventData]) -> (Life, [Option<usize>; 2]) {
    let find = |kinds: &[&str]| {
        kinds.iter().find_map(|k| {
            events
                .iter()
                .enumerate()
                .find(|(_, e)| e.kind == *k)
                .and_then(|(i, e)| text_span(&e.date).map(|s| (i, s)))
        })
    };
    let birth = find(&["birth", "baptism"]);
    let death = find(&["death", "burial"]);
    (
        Life {
            birth: birth.map(|b| b.1),
            death: death.map(|d| d.1),
        },
        [birth.map(|b| b.0), death.map(|d| d.0)],
    )
}

fn life_from_ref(r: &PersonRef) -> Life {
    Life {
        birth: r.birth.as_deref().and_then(text_span),
        death: r.death.as_deref().and_then(text_span),
    }
}

/// `a` určitě nastalo dřív než `b` (o víc než `gap` let).
fn surely_before(a: Option<Span>, b: Option<Span>, gap_years: i64) -> bool {
    matches!((a, b), (Some(a), Some(b)) if a.max + gap_years * YEAR < b.min)
}

pub(crate) fn name(r: &PersonRef) -> String {
    if r.name.is_empty() {
        tr!("common.no_name")
    } else {
        r.name.clone()
    }
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_lowercase().chain(c).collect())
}

/// Kontroly vztahu rodič – dítě.
/// `who` je popis rodiče do hlášky („Otec Jan Novák“), `sex` jeho pohlaví (tvar slovesa).
fn parent_child(parent: &Life, child: &Life, who: &str, sex: Sex, out: &mut Vec<String>) {
    parent_child_with(parent, child, who, sex, &check_limits(), out)
}

fn parent_child_with(
    parent: &Life,
    child: &Life,
    who: &str,
    sex: Sex,
    limits: &CheckLimits,
    out: &mut Vec<String>,
) {
    let female = sex == Sex::Female;
    let min_age = limits.min_parent_age;
    if surely_before(child.birth, parent.birth, 0) {
        out.push(trs!("check.parent_born_after", Some(sex), who = who));
    } else if min_age > 0 && surely_before(child.birth, parent.birth, -min_age) {
        out.push(trs!(
            "check.parent_too_young",
            Some(sex),
            who = who,
            age = min_age
        ));
    }
    let max_age = if female {
        limits.max_mother_age
    } else {
        limits.max_father_age
    };
    if surely_before(parent.birth, child.birth, max_age) {
        out.push(trs!(
            "check.parent_too_old",
            Some(sex),
            who = who,
            age = max_age
        ));
    }
    // Otec mohl zemřít až devět měsíců před narozením dítěte.
    if (female || limits.father_death)
        && surely_before(parent.death, child.birth, if female { 0 } else { 1 })
    {
        out.push(trs!("check.parent_died_before", Some(sex), who = who));
    }
}

/// Od kolika let věku je „žijící“ osoba podezřelá (o něco méně než nejvyšší věk).
pub(crate) fn living_limit(limits: &CheckLimits) -> i64 {
    (limits.max_age - 10).max(1)
}

/// Kontroly údajů jedné osoby bez ohledu na příbuzné (data, pořadí událostí, věk).
fn own_checks(data: &PersonData, limits: &CheckLimits, old: &OldYears) -> Vec<Warning> {
    let mut out = Vec::new();
    for (i, e) in data.events.iter().enumerate() {
        if let Some(m) = check_date_with(&e.date, limits, &|y| old.has_neighbour(y)) {
            out.push(Warning {
                event: Some(i),
                message: m,
            });
        }
    }
    let (life, [_, death_ix]) = life_from_events(&data.events);
    if surely_before(life.death, life.birth, 0) {
        out.push(Warning {
            event: death_ix,
            message: tr!("check.death_before_birth"),
        });
    } else if surely_before(life.birth, life.death, limits.max_age) {
        out.push(Warning {
            event: death_ix,
            message: tr!("check.too_old", age = limits.max_age),
        });
    }
    for (i, e) in data
        .events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind == "burial")
    {
        let s = text_span(&e.date);
        let death = data
            .events
            .iter()
            .find(|e| e.kind == "death")
            .and_then(|e| text_span(&e.date));
        if surely_before(s, death, 0) {
            out.push(Warning {
                event: Some(i),
                message: tr!("check.burial_before_death"),
            });
        }
    }
    for (i, e) in data
        .events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind == "baptism")
    {
        let birth = data
            .events
            .iter()
            .find(|e| e.kind == "birth")
            .and_then(|e| text_span(&e.date));
        if surely_before(text_span(&e.date), birth, 0) {
            out.push(Warning {
                event: Some(i),
                message: tr!("check.baptism_before_birth"),
            });
        }
    }
    out
}

/// Osoba je označená jako žijící, ale podle vlastního data narození už by byla moc stará.
fn living_too_old(data: &PersonData, limits: &CheckLimits) -> Option<Warning> {
    let (life, [birth_ix, _]) = life_from_events(&data.events);
    let now = Span {
        min: today(),
        max: today(),
    };
    let age = living_limit(limits);
    (data.living && life.death.is_none() && surely_before(life.birth, Some(now), age)).then(|| {
        Warning {
            event: birth_ix,
            message: tr!("check.living_too_old", age = age),
        }
    })
}

impl Store {
    /// Zkontroluje zápis jednoho data; dávný rok nevadí, když jsou v rodokmenu jiná data z té doby.
    pub fn check_date(&self, text: &str) -> Result<Option<String>, StoreError> {
        let form = [EventData {
            date: text.into(),
            ..Default::default()
        }];
        let old = self.old_years(&form, None, None)?;
        Ok(check_date_with(text, &check_limits(), &|y| {
            old.has_neighbour(y)
        }))
    }

    /// Upozornění k údajům osoby z formuláře. `id` je `None` u nové osoby;
    /// `relative` říká, jak bude nová osoba připojena (k osobě `anchor`).
    pub fn check_person(
        &self,
        id: Option<PersonId>,
        data: &PersonData,
        relative: Option<(PersonId, Relative)>,
    ) -> Result<Vec<Warning>, StoreError> {
        let limits = check_limits();
        let old = self.old_years(&data.events, id, None)?;
        let mut out = own_checks(data, &limits, &old);
        out.extend(living_too_old(data, &limits));
        let (life, _) = life_from_events(&data.events);
        let sex = data.sex.unwrap_or(Sex::Unknown);
        let mut rel = Vec::new();
        if let Some(card) = id.map(|id| self.person_card(id)).transpose()?.flatten() {
            // u adoptivních a nevlastních rodičů věk nerozhoduje
            for fam in &card.parents {
                if let Some(f) = fam.own_father() {
                    parent_child(
                        &life_from_ref(f),
                        &life,
                        &tr!("check.father", name = name(f)),
                        Sex::Male,
                        &mut rel,
                    );
                }
                if let Some(m) = fam.own_mother() {
                    parent_child(
                        &life_from_ref(m),
                        &life,
                        &tr!("check.mother", name = name(m)),
                        Sex::Female,
                        &mut rel,
                    );
                }
            }
            for u in &card.unions {
                for c in &u.children {
                    if !relation::link_in(&self.conn, u.family_id, c.id)?
                        .is_some_and(|l| l.is_own(card.person.id))
                    {
                        continue;
                    }
                    let mut msgs = Vec::new();
                    parent_child(
                        &life,
                        &life_from_ref(c),
                        &tr!("check.this_person"),
                        sex,
                        &mut msgs,
                    );
                    rel.extend(
                        msgs.into_iter()
                            .map(|m| tr!("check.with_child", message = m, child = name(c))),
                    );
                }
            }
        } else if let Some((anchor, relation)) = relative {
            let anchor_ref = self.person_ref(anchor)?;
            if let Some(a) = &anchor_ref {
                match relation {
                    Relative::Parent | Relative::ParentIn { .. } | Relative::OtherParents => {
                        if self.adds_own_parent(anchor, relation)? {
                            parent_child(
                                &life,
                                &life_from_ref(a),
                                &tr!("check.new_parent"),
                                sex,
                                &mut rel,
                            )
                        }
                    }
                    Relative::Child { family } => {
                        parent_child(&life_from_ref(a), &life, &name(a), a.sex, &mut rel);
                        if let Some(f) = family {
                            for p in self
                                .family_partners(f)?
                                .into_iter()
                                .filter(|p| p.id != a.id)
                            {
                                parent_child(&life_from_ref(&p), &life, &name(&p), p.sex, &mut rel);
                            }
                        }
                    }
                    Relative::HalfSibling { parent } => {
                        if let Some(p) = self.person_ref(parent)? {
                            parent_child(&life_from_ref(&p), &life, &name(&p), p.sex, &mut rel);
                        }
                    }
                    Relative::Partner | Relative::Sibling => {}
                }
            }
        }
        if let Some(id) = id.filter(|_| data.living) {
            let est = Estimate::new(self, limits).with_events(id, &data.events);
            rel.extend(
                est.suspect(id, sex)?
                    .map(|m| tr!("check.living_card", message = lower_first(&m))),
            );
        }
        out.extend(rel.into_iter().map(|message| Warning {
            event: None,
            message,
        }));
        Ok(out)
    }

    /// Bude připojovaný rodič vlastním rodičem osoby? Jen u něj se hlídá věk.
    fn adds_own_parent(&self, child: PersonId, relative: Relative) -> Result<bool, StoreError> {
        Ok(match relative {
            Relative::ParentIn { family } => {
                relation::link_in(&self.conn, family, child)?.is_some_and(|l| l.is_primary())
            }
            Relative::OtherParents => relation::others_are_own(&self.conn, child)?,
            _ => true,
        })
    }

    /// Upozornění při připojení osoby, která už v rodokmenu je, jako příbuzného
    /// osoby `anchor` (v Ancestry 1 kontroly při výběru otce, matky a partnera).
    pub fn check_link(
        &self,
        anchor: PersonId,
        relative: Relative,
        other: PersonId,
    ) -> Result<LinkCheck, StoreError> {
        let mut out = Vec::new();
        let (Some(a), Some(o)) = (self.person_ref(anchor)?, self.person_ref(other)?) else {
            return Ok(LinkCheck::default());
        };
        let who = |r: &PersonRef| match r.sex {
            Sex::Male => tr!("check.father", name = name(r)),
            Sex::Female => tr!("check.mother", name = name(r)),
            Sex::Unknown => tr!("check.parent", name = name(r)),
        };
        let conn = &self.conn;
        // vazba dítě – rodič, kterou by se uzavřela smyčka
        let mut cycle = None;
        // nové rodiče připojované osoby (u dítěte a sourozence)
        let new_parents: Vec<PersonRef> = match relative {
            Relative::Parent | Relative::ParentIn { .. } | Relative::OtherParents => {
                if self.adds_own_parent(anchor, relative)? {
                    parent_child(
                        &life_from_ref(&o),
                        &life_from_ref(&a),
                        &who(&o),
                        o.sex,
                        &mut out,
                    );
                }
                if anchor == other || crate::edit::is_ancestor(conn, anchor, other)? {
                    cycle = Some((anchor, other));
                }
                Vec::new()
            }
            Relative::Partner => {
                let (la, lo) = (life_from_ref(&a), life_from_ref(&o));
                for (dead, born, r) in [(&la, &lo, &a), (&lo, &la, &o)] {
                    if surely_before(dead.death, born.birth, 0) {
                        out.push(trs!(
                            "check.partner_died_before",
                            Some(r.sex),
                            name = name(r)
                        ));
                    }
                }
                Vec::new()
            }
            Relative::Child { family } => {
                // dítě, které už má rodiče stejného pohlaví, se přeřadí (Ancestry 1 se ptala)
                if let Some(card) = self.person_card(other)?
                    && let Some(f) = card.parents.iter().find(|f| f.relation == "birth")
                {
                    let replaced = match a.sex {
                        Sex::Male => f.own_father(),
                        Sex::Female => f.own_mother(),
                        Sex::Unknown => None,
                    };
                    if let Some(r) = replaced.filter(|r| r.id != anchor) {
                        out.push(tr!("check.reassign_child", name = name(r)));
                    }
                }
                let mut ps = vec![a.clone()];
                if let Some(f) = family {
                    ps.extend(
                        self.family_partners(f)?
                            .into_iter()
                            .filter(|p| p.id != anchor),
                    );
                }
                ps
            }
            Relative::Sibling => {
                let ids: Vec<PersonId> = self
                    .person_card(anchor)?
                    .map(|c| {
                        c.parents
                            .iter()
                            .flat_map(|f| [f.father.as_ref(), f.mother.as_ref()])
                            .flatten()
                            .map(|p| p.id)
                            .collect()
                    })
                    .unwrap_or_default();
                self.refs(ids)?
            }
            Relative::HalfSibling { parent } => self.person_ref(parent)?.into_iter().collect(),
        };
        let child = life_from_ref(&o);
        for p in &new_parents {
            parent_child(&life_from_ref(p), &child, &who(p), p.sex, &mut out);
            if p.id == other || crate::edit::is_ancestor(conn, other, p.id)? {
                cycle = cycle.or(Some((other, p.id)));
            }
        }
        if let Some(link) = cycle {
            out.insert(0, self.loop_message(link)?);
        }
        Ok(LinkCheck {
            warnings: out,
            cycle: cycle.map(|(child, parent)| {
                if child == parent {
                    [anchor, other]
                } else {
                    [child, parent]
                }
            }),
        })
    }

    /// Upozornění k událostem svazku (datum sňatku proti životům partnerů).
    pub fn check_family(
        &self,
        family: FamilyId,
        events: &[EventData],
    ) -> Result<Vec<Warning>, StoreError> {
        let partners = self.family_partners(family)?;
        let limits = check_limits();
        let min_age = limits.min_parent_age;
        let old = self.old_years(events, None, Some(family))?;
        let mut out = Vec::new();
        for (i, e) in events.iter().enumerate() {
            if let Some(m) = check_date_with(&e.date, &limits, &|y| old.has_neighbour(y)) {
                out.push(Warning {
                    event: Some(i),
                    message: m,
                });
                continue;
            }
            let s = text_span(&e.date);
            for p in &partners {
                let life = life_from_ref(p);
                if surely_before(s, life.birth, 0) {
                    out.push(Warning {
                        event: Some(i),
                        message: trs!("check.not_born_yet", Some(p.sex), name = name(p)),
                    });
                } else if min_age > 0 && surely_before(s, life.birth, -min_age) {
                    out.push(Warning {
                        event: Some(i),
                        message: trs!(
                            "check.younger_than",
                            Some(p.sex),
                            name = name(p),
                            age = min_age
                        ),
                    });
                }
                if surely_before(life.death, s, 0) {
                    out.push(Warning {
                        event: Some(i),
                        message: trs!("check.already_dead", Some(p.sex), name = name(p)),
                    });
                }
            }
        }
        Ok(out)
    }

    /// Dávné letopočty rodokmenu a událostí z formuláře. Uložené události kontrolované osoby
    /// nebo svazku se vynechají, nahrazují je ty z formuláře.
    fn old_years(
        &self,
        form: &[EventData],
        person: Option<PersonId>,
        family: Option<FamilyId>,
    ) -> Result<OldYears, StoreError> {
        let limit = i64::from(CheckLimits::default().min_year);
        let mut years: Vec<i32> = form
            .iter()
            .filter_map(|e| Some((GenDate::parse_legacy(&e.date)?.sort_key()? / YEAR) as i32))
            .collect();
        // bez dávného data ve formuláři není co posuzovat
        if !form.is_empty() && !years.iter().any(|&y| i64::from(y) < limit) {
            return Ok(OldYears::default());
        }
        let mut stmt = self.conn.prepare(
            "SELECT sort_key / 10000 FROM event
             WHERE sort_key < ?1
               AND (?2 IS NULL OR person_id IS NOT ?2)
               AND (?3 IS NULL OR family_id IS NOT ?3)",
        )?;
        let below = (limit + i64::from(OLD_NEIGHBOUR)) * YEAR;
        for y in stmt.query_map((below, person, family), |r| r.get(0))? {
            years.push(y?);
        }
        Ok(OldYears::new(years))
    }

    fn family_partners(&self, family: FamilyId) -> Result<Vec<PersonRef>, StoreError> {
        let ids: Vec<Option<PersonId>> = self.conn.query_row(
            "SELECT partner1, partner2 FROM family WHERE id = ?1",
            [family],
            |r| Ok(vec![r.get(0)?, r.get(1)?]),
        )?;
        let mut out = Vec::new();
        for id in ids.into_iter().flatten() {
            if let Some(r) = self.person_ref(id)? {
                out.push(r);
            }
        }
        Ok(out)
    }

    /// Všechna místa v rodokmenu podle české abecedy (pro nabídku při psaní).
    pub fn place_names(&self) -> Result<Vec<String>, StoreError> {
        let mut stmt = self.conn.prepare("SELECT name FROM place")?;
        let mut names: Vec<String> = stmt
            .query_map([], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        crate::suggest::sort_cs(&mut names);
        Ok(names)
    }
}

/// Problém nalezený při kontrole celého rodokmenu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeIssue {
    pub person: PersonRef,
    /// Druh problému: `date` (zápis data), `life` (údaje osoby), `parents` (rodiče a děti),
    /// `union` (svazek), `name` (jméno), `duplicate` (možná dvakrát zapsaná osoba),
    /// `living` (označená jako žijící, ale nejspíš už nežije), `cycle` (smyčka: osoba
    /// je sama sobě předkem).
    pub kind: String,
    pub message: String,
    /// Uzamčenou osobu nejde hromadně opravit.
    #[serde(default)]
    pub locked: bool,
}

fn event_label(kind: &str) -> String {
    crate::i18n::event_label(kind)
}

impl Store {
    /// Kontrola celého rodokmenu: nesprávná data, časové rozpory u osob, rodičů
    /// a svazků, osoby bez jména, možné duplicity a chybné propojení předků.
    pub fn check_tree(&self) -> Result<Vec<TreeIssue>, StoreError> {
        use std::collections::{BTreeMap, HashMap};

        let mut people: BTreeMap<PersonId, (crate::model::Sex, bool, bool)> = BTreeMap::new();
        {
            let mut stmt = self
                .conn
                .prepare("SELECT id, sex, living, locked FROM person")?;
            for row in stmt.query_map([], |r| {
                Ok((
                    r.get::<_, PersonId>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, bool>(2)?,
                    r.get::<_, bool>(3)?,
                ))
            })? {
                let (id, sex, living, locked) = row?;
                people.insert(id, (crate::model::Sex::from_code(&sex), living, locked));
            }
        }
        let mut names: HashMap<PersonId, String> = HashMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT n.person_id, n.given, n.surname,
                        coalesce((SELECT b.surname FROM person_name b
                                  WHERE b.person_id = n.person_id AND b.kind = 'birth' LIMIT 1), '')
                 FROM person_name n
                 ORDER BY n.person_id, n.kind <> 'primary', n.position",
            )?;
            for row in stmt.query_map([], |r| {
                Ok((
                    r.get::<_, PersonId>(0)?,
                    crate::names::full_name(
                        &r.get::<_, String>(1)?,
                        &r.get::<_, String>(2)?,
                        &r.get::<_, String>(3)?,
                    ),
                ))
            })? {
                let (id, n) = row?;
                if !n.is_empty() {
                    names.entry(id).or_insert(n);
                }
            }
        }
        let name_of = |id: PersonId| {
            names
                .get(&id)
                .cloned()
                .unwrap_or_else(|| tr!("common.no_name"))
        };
        let mut events: HashMap<PersonId, Vec<EventData>> = HashMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT person_id, kind, date_text FROM event
                 WHERE person_id IS NOT NULL ORDER BY person_id, is_primary DESC, id",
            )?;
            for row in stmt.query_map([], |r| {
                Ok((
                    r.get::<_, PersonId>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })? {
                let (id, kind, date) = row?;
                events.entry(id).or_default().push(EventData {
                    kind,
                    date,
                    ..Default::default()
                });
            }
        }

        let limits = check_limits();
        let min_age = limits.min_parent_age;
        let old = self.old_years(&[], None, None)?;
        let known_old = |y: i32| old.has_neighbour(y);
        let est = Estimate::new(self, limits);
        let mut issues: Vec<(PersonId, &str, String)> = Vec::new();
        let mut lives: HashMap<PersonId, Life> = HashMap::new();
        let no_events = Vec::new();
        for (&id, &(sex, living, _)) in &people {
            let evs = events.get(&id).unwrap_or(&no_events);
            let data = PersonData {
                sex: Some(sex),
                living,
                events: evs.clone(),
                ..Default::default()
            };
            for w in own_checks(&data, &limits, &old) {
                match w.event.and_then(|i| evs.get(i)) {
                    Some(e) if check_date_with(&e.date, &limits, &known_old).is_some() => issues
                        .push((
                            id,
                            "date",
                            format!("{}: {}", event_label(&e.kind), w.message),
                        )),
                    _ => issues.push((id, "life", w.message)),
                }
            }
            if living {
                let message = match living_too_old(&data, &limits) {
                    Some(w) => Some(w.message),
                    None => est.suspect(id, sex)?,
                };
                issues.extend(message.map(|m| (id, "living", m)));
            }
            if !names.contains_key(&id) {
                issues.push((id, "name", tr!("check.no_name")));
            }
            lives.insert(id, life_from_events(evs).0);
        }

        // rodiče a děti
        let mut partners: HashMap<i64, Vec<PersonId>> = HashMap::new();
        {
            let mut stmt = self
                .conn
                .prepare("SELECT id, partner1, partner2 FROM family")?;
            for row in stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<PersonId>>(1)?,
                    r.get::<_, Option<PersonId>>(2)?,
                ))
            })? {
                let (f, a, b) = row?;
                partners.insert(f, [a, b].into_iter().flatten().collect());
            }
        }
        let mut parents_of: HashMap<PersonId, Vec<PersonId>> = HashMap::new();
        {
            let mut stmt = self
                .conn
                .prepare("SELECT family_id, person_id, relation, other_parent, other_relation FROM family_child")?;
            for row in stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, PersonId>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<PersonId>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            })? {
                let (f, child, relation, other, other_relation) = row?;
                for &p in partners.get(&f).into_iter().flatten() {
                    parents_of.entry(child).or_default().push(p);
                    // u adoptivních a nevlastních rodičů věk nerozhoduje
                    let to_parent = if other == Some(p) {
                        other_relation.as_deref()
                    } else {
                        Some(relation.as_str())
                    };
                    if to_parent != Some("birth") {
                        continue;
                    }
                    let (Some(pl), Some(cl)) = (lives.get(&p), lives.get(&child)) else {
                        continue;
                    };
                    let (sex, ..) = people[&p];
                    let who = match sex {
                        Sex::Male => tr!("check.father", name = name_of(p)),
                        Sex::Female => tr!("check.mother", name = name_of(p)),
                        Sex::Unknown => tr!("check.parent", name = name_of(p)),
                    };
                    let mut msgs = Vec::new();
                    parent_child(pl, cl, &who, sex, &mut msgs);
                    issues.extend(msgs.into_iter().map(|m| (child, "parents", m)));
                }
            }
        }

        // svazky (sňatek, rozvod)
        {
            let mut stmt = self.conn.prepare(
                "SELECT family_id, kind, date_text FROM event WHERE family_id IS NOT NULL ORDER BY id",
            )?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            for (f, kind, date) in rows {
                let ps = partners.get(&f).cloned().unwrap_or_default();
                let with = |me: PersonId| {
                    ps.iter()
                        .find(|&&p| p != me)
                        .map(|&p| {
                            tr!(
                                "check.event_with",
                                event = event_label(&kind),
                                name = name_of(p)
                            )
                        })
                        .unwrap_or_else(|| event_label(&kind))
                };
                if let Some(m) = check_date_with(&date, &limits, &known_old) {
                    if let Some(&p) = ps.first() {
                        issues.push((p, "date", format!("{}: {m}", with(p))));
                    }
                    continue;
                }
                let s = text_span(&date);
                for &p in &ps {
                    let Some(life) = lives.get(&p) else { continue };
                    let msg = if surely_before(s, life.birth, 0) {
                        Some(tr!("check.union_not_born"))
                    } else if min_age > 0 && surely_before(s, life.birth, -min_age) {
                        Some(tr!("check.union_too_young"))
                    } else if surely_before(life.death, s, 0) {
                        Some(tr!("check.union_dead"))
                    } else {
                        None
                    };
                    if let Some(m) = msg {
                        issues.push((p, "union", format!("{}: {m}", with(p))));
                    }
                }
            }
        }

        // možné duplicity: stejné jméno a stejné datum narození
        let mut same: HashMap<(String, String), Vec<PersonId>> = HashMap::new();
        for (&id, evs) in &events {
            let Some(birth) = evs
                .iter()
                .find(|e| e.kind == "birth" && !e.date.trim().is_empty())
            else {
                continue;
            };
            if let Some(n) = names.get(&id) {
                same.entry((crate::search::fold(n), birth.date.trim().to_string()))
                    .or_default()
                    .push(id);
            }
        }
        for ids in same.values().filter(|ids| ids.len() > 1) {
            for &id in ids {
                let others: Vec<String> = ids
                    .iter()
                    .filter(|&&o| o != id)
                    .map(|&o| name_of(o))
                    .collect();
                issues.push((
                    id,
                    "duplicate",
                    tr!("check.duplicate", others = others.join(", ")),
                ));
            }
        }

        // smyčky: osoba je sama sobě předkem
        let birth = |id: PersonId| lives.get(&id).and_then(|l| l.birth);
        let younger = |child, parent| {
            let gap = birth(parent)?.min - birth(child)?.max;
            (gap > 0).then_some(gap)
        };
        for found in crate::loops::find_loops(&parents_of, younger) {
            issues.push(match found {
                Loop::Link { child, parent } => {
                    let years = birth(parent).map_or_else(String::new, |b| {
                        match (b.min / YEAR, b.max / YEAR) {
                            (a, b) if a == b => a.to_string(),
                            (a, b) => format!("{a}–{b}"),
                        }
                    });
                    let message = trs!(
                        "check.cycle_link",
                        people.get(&parent).map(|p| p.0),
                        parent = name_of(parent),
                        years = years
                    );
                    (child, "cycle", message)
                }
                Loop::People(ids) => (ids[0], "cycle", crate::loops::people_message(&ids, name_of)),
            });
        }

        let mut refs: HashMap<PersonId, Option<PersonRef>> = HashMap::new();
        let mut out = Vec::new();
        for (id, kind, message) in issues {
            let person = match refs.entry(id) {
                std::collections::hash_map::Entry::Occupied(e) => e.get().clone(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    e.insert(self.person_ref(id)?).clone()
                }
            };
            if let Some(person) = person {
                out.push(TreeIssue {
                    person,
                    kind: kind.to_string(),
                    message,
                    locked: people.get(&id).is_some_and(|p| p.2),
                });
            }
        }
        out.sort_by_cached_key(|i| (crate::search::fold(&i.person.name), i.person.id));
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_checks() {
        assert!(check_date("12.3.1890").is_none());
        assert!(check_date("okolo 1890").is_none());
        assert!(check_date("").is_none());
        assert!(check_date("148.").unwrap().contains("Rok 148"));
        assert!(check_date("31.2.1890").unwrap().contains("neexistuje"));
        assert!(check_date("29.2.1896").is_none());
        assert!(check_date("29.2.1900").is_some());
        assert!(check_date("za Rakouska").unwrap().contains("nerozumí"));
        assert!(check_date("3000").unwrap().contains("budoucnosti"));
        assert!(check_date("mezi 1900 a 1890").unwrap().contains("rozmezí"));
    }

    #[test]
    fn approximate_dates_do_not_conflict() {
        // okolo 1890 může být i 1885
        assert!(!surely_before(
            text_span("1886"),
            text_span("okolo 1890"),
            0
        ));
        assert!(surely_before(text_span("1870"), text_span("1890"), 0));
        assert!(!surely_before(text_span("1890"), text_span("1890"), 0));
        assert!(!surely_before(text_span("před 1890"), text_span("1880"), 0));
    }
}

#[cfg(test)]
mod limits_tests {
    //! Nastavitelné meze kontrol (s mezemi předanými přímo, aby se testy neovlivňovaly).
    use super::*;

    fn life(birth: &str, death: &str) -> Life {
        Life {
            birth: text_span(birth),
            death: text_span(death),
        }
    }

    fn person(birth: &str, death: &str) -> PersonData {
        PersonData {
            living: death.is_empty(),
            events: [("birth", birth), ("death", death)]
                .into_iter()
                .filter(|(_, d)| !d.is_empty())
                .map(|(k, d)| EventData {
                    kind: k.into(),
                    date: d.into(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn year_limits() {
        let l = CheckLimits {
            min_year: 1600,
            max_year: Some(1950),
            ..Default::default()
        };
        let check = |text: &str, l: &CheckLimits, known: bool| check_date_with(text, l, &|_| known);
        // vyšší mez nastavil uživatel, platí i mezi jinými dávnými daty
        assert!(check("1550", &l, true).is_some());
        assert!(check("1550", &CheckLimits::default(), false).is_none());
        assert!(check("1960", &l, false).unwrap().contains("mezí"));
        assert!(check("1900", &l, false).is_none());
        let old = check("148", &CheckLimits::default(), false);
        assert!(old.unwrap().contains("Rok 148"));
        assert!(check("148", &CheckLimits::default(), true).is_none());
    }

    #[test]
    fn old_year_needs_a_neighbour() {
        let lone = |s: &Store, p: &PersonData| {
            s.check_person(None, p, None)
                .unwrap()
                .iter()
                .any(|w| w.message.contains("neobvykle dávno"))
        };
        let mut s = Store::in_memory().unwrap();
        s.create_person(&person("1850", "1900")).unwrap();
        // jediné dávné datum je nejspíš překlep, narození s úmrtím z téže doby ne
        assert!(lone(&s, &person("148", "")));
        assert!(lone(&s, &person("742", "1814")));
        assert!(!lone(&s, &person("2.4.748", "28.1.814")));

        // uložené datum se samo za jiné nepočítá
        let id = s.create_person(&person("948", "")).unwrap();
        let own = s.check_person(Some(id), &person("948", ""), None).unwrap();
        assert!(own.iter().any(|w| w.message.contains("neobvykle dávno")));
        let dates = |s: &Store| {
            let issues = s.check_tree().unwrap();
            issues.iter().filter(|i| i.kind == "date").count()
        };
        assert_eq!(dates(&s), 1);
        // stačí jiná osoba z téže doby, i o něco mladší než rok 1000
        s.create_person(&person("1040", "")).unwrap();
        assert_eq!(dates(&s), 0);
        assert!(!lone(&s, &person("970", "")));
        assert!(lone(&s, &person("316", "")));
        assert!(s.check_date("okolo 970").unwrap().is_none());
        assert!(s.check_date("316").unwrap().is_some());
    }

    #[test]
    fn max_age() {
        let data = person("1800", "1905");
        assert!(own_checks(&data, &CheckLimits::default(), &OldYears::default()).is_empty());
        let l = CheckLimits {
            max_age: 100,
            ..Default::default()
        };
        let w = own_checks(&data, &l, &OldYears::default());
        assert_eq!(w.len(), 1);
        assert!(w[0].message.contains("100 let"));
    }

    #[test]
    fn parent_ages_and_father_death() {
        let child = life("1900", "");
        let mut out = Vec::new();
        parent_child_with(
            &life("1886", ""),
            &child,
            "Otec",
            Sex::Male,
            &CheckLimits::default(),
            &mut out,
        );
        assert!(out.is_empty());
        let strict = CheckLimits {
            min_parent_age: 15,
            ..Default::default()
        };
        parent_child_with(
            &life("1886", ""),
            &child,
            "Otec",
            Sex::Male,
            &strict,
            &mut out,
        );
        assert_eq!(out.len(), 1);
        assert!(out[0].contains("15 let"));

        out.clear();
        let mother = CheckLimits {
            max_mother_age: 40,
            ..Default::default()
        };
        parent_child_with(
            &life("1855", ""),
            &child,
            "Matka",
            Sex::Female,
            &mother,
            &mut out,
        );
        assert!(out[0].contains("40 let"));

        out.clear();
        let dead_father = life("1860", "1897");
        parent_child_with(
            &dead_father,
            &child,
            "Otec",
            Sex::Male,
            &CheckLimits::default(),
            &mut out,
        );
        assert_eq!(out.len(), 1);
        out.clear();
        let off = CheckLimits {
            father_death: false,
            ..Default::default()
        };
        parent_child_with(&dead_father, &child, "Otec", Sex::Male, &off, &mut out);
        assert!(out.is_empty());
    }
}
