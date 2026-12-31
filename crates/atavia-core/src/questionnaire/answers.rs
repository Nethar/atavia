//! Odpovědi z dotazníku: přečtení textu nebo souboru, přehled navržených změn
//! a jejich zapsání do rodokmenu jedním krokem (jde vrátit).
//!
//! Dotazník odpovědi zapíše jako JSON (UTF-8) v kódování Base64 mezi řádky
//! [`BEGIN`] a [`END`]. Base64 přežije zalomení řádků i citaci („> “) v e-mailu.

use std::collections::{BTreeMap, HashMap};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::card::{CardEvent, PersonCard};
use crate::edit::{AttributeData, EventData, PersonData};
use crate::model::{ChildRelation, FamilyId, Name, NameKind, PersonId, Sex, UnionKind};
use crate::sources::{Citation, SourceData};
use crate::store::{Store, StoreError};

pub const BEGIN: &str = "-----BEGIN ATAVIA-----";
pub const END: &str = "-----END ATAVIA-----";
/// Značka formátu odpovědí.
pub const FORMAT: &str = "atavia-dotaznik";

/// Údaje osoby, které dotazník nabízí k opravě.
pub const PERSON_FIELDS: [&str; 8] = [
    "given",
    "surname",
    "birth_surname",
    "birth_date",
    "birth_place",
    "death_date",
    "death_place",
    "occupation",
];
/// Údaje svazku (sňatku).
pub const UNION_FIELDS: [&str; 2] = ["marriage_date", "marriage_place"];

/// Změna jednoho údaje: co dotazník ukázal a co příbuzný napsal.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Change {
    pub was: String,
    pub new: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonAnswer {
    pub id: PersonId,
    /// Jméno, jak ho dotazník ukázal.
    pub name: String,
    pub changes: BTreeMap<String, Change>,
    /// Co o osobě příbuzný ví (vzpomínky, příběhy).
    pub note: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UnionAnswer {
    pub family: FamilyId,
    /// Osoba, u které příbuzný sňatek vyplnil (pro zobrazení).
    pub person: PersonId,
    pub partner_name: String,
    pub changes: BTreeMap<String, Change>,
}

/// Ke komu nová osoba patří: osoba z rodokmenu, nebo jiná nově přidaná (její klíč).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Anchor {
    Person(PersonId),
    New(String),
}

impl Default for Anchor {
    fn default() -> Self {
        Anchor::Person(0)
    }
}

/// Osoba, kterou příbuzný do dotazníku přidal.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NewPerson {
    pub key: String,
    /// `child`, `parent` nebo `partner` osoby `of`.
    pub relation: String,
    pub of: Anchor,
    /// U dítěte: svazek osoby `of`, ve kterém se narodilo (jinak jen s osobou `of`).
    pub family: Option<FamilyId>,
    /// Kód pohlaví (M, F, U).
    pub sex: String,
    pub given: String,
    pub surname: String,
    pub birth_surname: String,
    pub birth_date: String,
    pub birth_place: String,
    pub death_date: String,
    pub death_place: String,
    pub occupation: String,
    pub note: String,
}

/// Odpovědi z jednoho dotazníku.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Answers {
    pub format: String,
    pub v: u32,
    pub token: String,
    pub tree: String,
    pub respondent: String,
    pub persons: Vec<PersonAnswer>,
    pub unions: Vec<UnionAnswer>,
    pub added: Vec<NewPerson>,
    /// Poznámka k celému dotazníku.
    pub note: String,
}

pub(crate) fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut buf, mut bits) = (0u32, 0u32);
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => continue,
        };
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Přečte odpovědi z textu e-mailu nebo souboru (blok mezi značkami, případně čistý JSON).
pub fn parse(text: &str) -> Result<Answers, StoreError> {
    let bad = || StoreError::Invalid(tr!("quest.bad_answers"));
    let json = match (text.find(BEGIN), text.find(END)) {
        (Some(b), Some(e)) if e > b => {
            let block: String = text[b + BEGIN.len()..e]
                .lines()
                // citace v odpovědi e-mailem („> “) a mezery na krajích
                .map(|l| l.trim().trim_start_matches('>').trim())
                .collect();
            String::from_utf8(base64_decode(&block).ok_or_else(bad)?).map_err(|_| bad())?
        }
        _ if text.trim_start().starts_with('{') => text.trim().to_string(),
        _ => return Err(bad()),
    };
    let answers: Answers = serde_json::from_str(&json).map_err(|_| bad())?;
    if answers.format != FORMAT {
        return Err(bad());
    }
    Ok(answers)
}

/// Jedna navržená změna v přehledu odpovědí.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReviewItem {
    /// Klíč změny pro [`Store::apply_answers`]: `p<id>.<údaj>`, `p<id>.note`,
    /// `u<rodina>.<údaj>`, `n.<klíč>` (nová osoba).
    pub key: String,
    pub person: Option<PersonId>,
    /// Jméno osoby (u nové osoby jméno, ke komu patří).
    pub person_name: String,
    /// Údaj (`given`, `birth_date` …, `note`, `marriage_date` …, `new_person`).
    pub field: String,
    /// U nové osoby vztah (`child`, `parent`, `partner`).
    pub relation: String,
    /// Hodnota teď v rodokmenu.
    pub current: String,
    /// Hodnota, kterou dotazník ukázal.
    pub was: String,
    pub new: String,
    /// Údaj se v rodokmenu od vytvoření dotazníku změnil.
    pub conflict: bool,
    /// Změnu nejde zapsat (osoba už v rodokmenu není nebo je uzamčená).
    pub blocked: bool,
}

/// Přehled odpovědí před zapsáním.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Review {
    pub respondent: String,
    /// Název rodokmenu, ze kterého dotazník vznikl.
    pub tree: String,
    pub tree_matches: bool,
    pub items: Vec<ReviewItem>,
    pub note: String,
}

fn event<'a>(card: &'a PersonCard, kind: &str) -> Option<&'a CardEvent> {
    card.events.iter().find(|e| e.kind == kind)
}

/// Současná hodnota údaje osoby.
fn person_value(card: &PersonCard, field: &str) -> String {
    let primary = card
        .names
        .iter()
        .find(|n| n.kind == NameKind::Primary)
        .or(card.names.first());
    let birth_name = card.names.iter().find(|n| n.kind == NameKind::Birth);
    let ev = |kind: &str, place: bool| {
        event(card, kind)
            .map(|e| {
                if place {
                    e.place.clone()
                } else {
                    e.date.clone()
                }
            })
            .unwrap_or_default()
    };
    match field {
        "given" => primary.map(|n| n.given.clone()).unwrap_or_default(),
        "surname" => primary.map(|n| n.surname.clone()).unwrap_or_default(),
        "birth_surname" => birth_name.map(|n| n.surname.clone()).unwrap_or_default(),
        "birth_date" => ev("birth", false),
        "birth_place" => ev("birth", true),
        "death_date" => ev("death", false),
        "death_place" => ev("death", true),
        "occupation" => event(card, "occupation")
            .map(|e| crate::event_note::first_line(&e.description).to_string())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

fn union_events(store: &Store, family: FamilyId) -> Result<Option<Vec<CardEvent>>, StoreError> {
    let (p1, p2): (Option<PersonId>, Option<PersonId>) = match store.conn.query_row(
        "SELECT partner1, partner2 FROM family WHERE id = ?1",
        [family],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ) {
        Ok(v) => v,
        Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let Some(card) = p1
        .or(p2)
        .map(|p| store.person_card(p))
        .transpose()?
        .flatten()
    else {
        return Ok(None);
    };
    Ok(card
        .unions
        .into_iter()
        .find(|u| u.family_id == family)
        .map(|u| u.events))
}

fn union_value(events: &[CardEvent], field: &str) -> String {
    events
        .iter()
        .find(|e| e.kind == "marriage")
        .map(|e| match field {
            "marriage_place" => e.place.clone(),
            _ => e.date.clone(),
        })
        .unwrap_or_default()
}

fn same(a: &str, b: &str) -> bool {
    a.split_whitespace().eq(b.split_whitespace())
}

/// Jméno a data nové osoby v jednom řádku (pro přehled).
fn new_person_summary(n: &NewPerson) -> String {
    let mut s = format!("{} {}", n.given.trim(), n.surname.trim())
        .trim()
        .to_string();
    if !n.birth_surname.trim().is_empty() {
        s.push_str(&format!(" ({})", n.birth_surname.trim()));
    }
    let birth = format!("{} {}", n.birth_date.trim(), n.birth_place.trim());
    if !birth.trim().is_empty() {
        s.push_str(&format!(", * {}", birth.trim()));
    }
    let death = format!("{} {}", n.death_date.trim(), n.death_place.trim());
    if !death.trim().is_empty() {
        s.push_str(&format!(", † {}", death.trim()));
    }
    if !n.occupation.trim().is_empty() {
        s.push_str(&format!(", {}", n.occupation.trim()));
    }
    s
}

impl Store {
    /// Přehled navržených změn z odpovědí (nic nezapisuje).
    pub fn answers_review(&self, answers: &Answers) -> Result<Review, StoreError> {
        let mut items = Vec::new();
        for p in &answers.persons {
            let card = self.person_card(p.id)?;
            let locked = card.is_some() && self.is_locked(p.id)?;
            let person_name = card
                .as_ref()
                .map(|c| c.person.name.clone())
                .unwrap_or_else(|| p.name.clone());
            for (field, change) in &p.changes {
                if !PERSON_FIELDS.contains(&field.as_str()) || same(&change.was, &change.new) {
                    continue;
                }
                let current = card
                    .as_ref()
                    .map(|c| person_value(c, field))
                    .unwrap_or_default();
                // příbuzný napsal to, co už v rodokmenu je
                if card.is_some() && same(&current, &change.new) {
                    continue;
                }
                items.push(ReviewItem {
                    key: format!("p{}.{field}", p.id),
                    person: Some(p.id),
                    person_name: person_name.clone(),
                    field: field.clone(),
                    relation: String::new(),
                    conflict: !same(&current, &change.was),
                    current,
                    was: change.was.clone(),
                    new: change.new.trim().to_string(),
                    blocked: card.is_none() || locked,
                });
            }
            if !p.note.trim().is_empty() {
                items.push(ReviewItem {
                    key: format!("p{}.note", p.id),
                    person: Some(p.id),
                    person_name: person_name.clone(),
                    field: "note".into(),
                    relation: String::new(),
                    current: String::new(),
                    was: String::new(),
                    new: p.note.trim().to_string(),
                    conflict: false,
                    blocked: card.is_none() || locked,
                });
            }
        }
        for u in &answers.unions {
            let events = union_events(self, u.family)?;
            let person_name = self
                .person_ref(u.person)?
                .map(|r| r.name)
                .unwrap_or_default();
            let locked = match events {
                Some(_) => {
                    let (p1, p2): (Option<PersonId>, Option<PersonId>) = self.conn.query_row(
                        "SELECT partner1, partner2 FROM family WHERE id = ?1",
                        [u.family],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )?;
                    p1.map(|p| self.is_locked(p)).transpose()?.unwrap_or(false)
                        || p2.map(|p| self.is_locked(p)).transpose()?.unwrap_or(false)
                }
                None => false,
            };
            for (field, change) in &u.changes {
                if !UNION_FIELDS.contains(&field.as_str()) || same(&change.was, &change.new) {
                    continue;
                }
                let current = events
                    .as_deref()
                    .map(|e| union_value(e, field))
                    .unwrap_or_default();
                if events.is_some() && same(&current, &change.new) {
                    continue;
                }
                items.push(ReviewItem {
                    key: format!("u{}.{field}", u.family),
                    person: Some(u.person),
                    person_name: format!("{person_name} + {}", u.partner_name),
                    field: field.clone(),
                    relation: String::new(),
                    conflict: !same(&current, &change.was),
                    current,
                    was: change.was.clone(),
                    new: change.new.trim().to_string(),
                    blocked: events.is_none() || locked,
                });
            }
        }
        let new_names: HashMap<&str, String> = answers
            .added
            .iter()
            .map(|n| (n.key.as_str(), new_person_summary(n)))
            .collect();
        for n in &answers.added {
            let (person, person_name, blocked) = match &n.of {
                Anchor::Person(id) => match self.person_ref(*id)? {
                    Some(r) => (Some(*id), r.name, false),
                    None => (Some(*id), String::new(), true),
                },
                Anchor::New(key) => (
                    None,
                    new_names.get(key.as_str()).cloned().unwrap_or_default(),
                    !new_names.contains_key(key.as_str()),
                ),
            };
            items.push(ReviewItem {
                key: format!("n.{}", n.key),
                person,
                person_name,
                field: "new_person".into(),
                relation: n.relation.clone(),
                current: String::new(),
                was: String::new(),
                new: new_person_summary(n),
                conflict: false,
                blocked: blocked || !matches!(n.relation.as_str(), "child" | "parent" | "partner"),
            });
        }
        Ok(Review {
            respondent: answers.respondent.clone(),
            tree: answers.tree.clone(),
            tree_matches: same(&answers.tree, &self.tree_info()?.name),
            items,
            note: answers.note.trim().to_string(),
        })
    }

    /// Zapíše vybrané změny (`accepted` = klíče z přehledu) jedním krokem, který jde
    /// vrátit. Ke každé změněné nebo přidané osobě připojí pramen „Dotazník – příbuzný“.
    /// Vrací počet zapsaných změn.
    pub fn apply_answers(
        &mut self,
        answers: &Answers,
        accepted: &[String],
        date: &str,
    ) -> Result<usize, StoreError> {
        let review = self.answers_review(answers)?;
        let chosen: Vec<&ReviewItem> = review
            .items
            .iter()
            .filter(|i| !i.blocked && accepted.contains(&i.key))
            .collect();
        if chosen.is_empty() {
            return Ok(0);
        }
        // změny údajů seskupené po osobách, aby se každá osoba zapsala jednou
        let mut by_person: BTreeMap<PersonId, Vec<&ReviewItem>> = BTreeMap::new();
        let mut by_union: BTreeMap<FamilyId, Vec<&ReviewItem>> = BTreeMap::new();
        for item in &chosen {
            if let Some(rest) = item.key.strip_prefix('u') {
                if let Some(id) = rest.split('.').next().and_then(|s| s.parse().ok()) {
                    by_union.entry(id).or_default().push(item);
                }
            } else if let (Some(id), true) = (item.person, item.key.starts_with('p')) {
                by_person.entry(id).or_default().push(item);
            }
        }
        let mut person_data = Vec::new();
        for (id, items) in &by_person {
            let Some(card) = self.person_card(*id)? else {
                continue;
            };
            let mut data = card_to_data(&card);
            let mut notes = Vec::new();
            for item in items {
                if item.field == "note" {
                    notes.push(item.new.clone());
                } else {
                    set_field(&mut data, &item.field, &item.new);
                }
            }
            person_data.push((*id, data, notes));
        }
        let mut union_data = Vec::new();
        for (family, items) in &by_union {
            let Some(events) = union_events(self, *family)? else {
                continue;
            };
            let mut events: Vec<EventData> = events.iter().map(event_data).collect();
            for item in items {
                set_event(
                    &mut events,
                    "marriage",
                    &item.field == "marriage_place",
                    &item.new,
                );
            }
            union_data.push((*family, events));
        }
        let added: Vec<&NewPerson> = answers
            .added
            .iter()
            .filter(|n| chosen.iter().any(|i| i.key == format!("n.{}", n.key)))
            .collect();
        let respondent = answers.respondent.trim().to_string();
        let source = SourceData {
            title: tr!("quest.source_title", name = respondent),
            note: tr!("quest.source_note", date = date),
            ..Default::default()
        };
        let label = tr!("history.questionnaire", name = respondent);
        let count = chosen.len();
        self.edit(&label, |c| {
            let source = crate::sources::insert_source(c, &source)?;
            let cite = |c: &Connection, id: PersonId| {
                crate::sources::add_citation(
                    c,
                    "person_id",
                    id,
                    &Citation {
                        source,
                        ..Default::default()
                    },
                )
            };
            for (id, data, notes) in &person_data {
                crate::edit::write_person(c, *id, data)?;
                for note in notes {
                    add_note(
                        c,
                        *id,
                        &tr!("quest.note_from", name = respondent, text = note),
                    )?;
                }
                cite(c, *id)?;
            }
            for (family, events) in &union_data {
                crate::edit::write_events(c, "family_id", *family, events)?;
                let (p1, p2): (Option<PersonId>, Option<PersonId>) = c.query_row(
                    "SELECT partner1, partner2 FROM family WHERE id = ?1",
                    [family],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                for p in p1.into_iter().chain(p2) {
                    cite(c, p)?;
                }
            }
            let mut keys: HashMap<&str, PersonId> = HashMap::new();
            for n in &added {
                let anchor = match &n.of {
                    Anchor::Person(id) => *id,
                    Anchor::New(key) => match keys.get(key.as_str()) {
                        Some(id) => *id,
                        // osoba, ke které patří, se nepřidává
                        None => continue,
                    },
                };
                let id = crate::edit::insert_person(c, &new_person_data(n))?;
                keys.insert(n.key.as_str(), id);
                match n.relation.as_str() {
                    "parent" => crate::edit::add_parent(c, anchor, id)?,
                    "partner" => {
                        crate::edit::create_family(c, Some(anchor), Some(id), UnionKind::Married)?;
                    }
                    _ => {
                        let family = match n.family {
                            Some(f) if family_has(c, f, anchor)? => f,
                            _ => crate::edit::single_parent_family(c, anchor)?,
                        };
                        crate::edit::add_child(c, family, id, ChildRelation::Birth)?;
                    }
                }
                crate::edit::ensure_no_cycle(c, &[anchor, id])?;
                if !n.note.trim().is_empty() {
                    add_note(
                        c,
                        id,
                        &tr!("quest.note_from", name = respondent, text = n.note.trim()),
                    )?;
                }
                cite(c, id)?;
            }
            crate::edit::clear_known_fathers(c)?;
            crate::edit::prune_places(c)
        })?;
        Ok(count)
    }
}

fn family_has(c: &Connection, family: FamilyId, person: PersonId) -> Result<bool, StoreError> {
    Ok(c.query_row(
        "SELECT EXISTS (SELECT 1 FROM family WHERE id = ?1 AND (partner1 = ?2 OR partner2 = ?2))",
        params![family, person],
        |r| r.get(0),
    )?)
}

fn add_note(c: &Connection, id: PersonId, text: &str) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO note (person_id, kind, text) VALUES (?1, 'note', ?2)",
        params![id, text],
    )?;
    Ok(())
}

fn event_data(e: &CardEvent) -> EventData {
    EventData {
        id: Some(e.id),
        kind: e.kind.clone(),
        date: e.date.clone(),
        place: e.place.clone(),
        description: e.description.clone(),
        details: e.details.clone(),
        primary: e.primary,
        unverified: e.unverified,
        verify_note: e.verify_note.clone(),
        citations: None,
    }
}

/// Údaje osoby z karty beze změny (prameny, skupiny a portrét zůstanou).
fn card_to_data(card: &PersonCard) -> PersonData {
    PersonData {
        sex: Some(card.person.sex),
        living: card.person.living,
        locked: card.locked,
        names: card.names.clone(),
        events: card.events.iter().map(event_data).collect(),
        attributes: card
            .attributes
            .iter()
            .map(|a| AttributeData {
                kind: a.kind.clone(),
                value: a.value.clone(),
            })
            .collect(),
        notes: card.notes.clone(),
        ..Default::default()
    }
}

/// Nastaví datum (`place` = false) nebo místo první události daného druhu, případně ji přidá.
fn set_event(events: &mut Vec<EventData>, kind: &str, place: bool, value: &str) {
    let i = match events.iter().position(|e| e.kind == kind) {
        Some(i) => i,
        None => {
            events.push(EventData {
                kind: kind.into(),
                ..Default::default()
            });
            events.len() - 1
        }
    };
    let e = &mut events[i];
    if place {
        e.place = value.into();
    } else {
        e.date = value.into();
    }
}

fn set_field(data: &mut PersonData, field: &str, value: &str) {
    let primary = || Name {
        kind: NameKind::Primary,
        ..Default::default()
    };
    match field {
        "given" | "surname" => {
            let i = match data.names.iter().position(|n| n.kind == NameKind::Primary) {
                Some(i) => i,
                None if !data.names.is_empty() => 0,
                None => {
                    data.names.push(primary());
                    0
                }
            };
            if field == "given" {
                data.names[i].given = value.into();
            } else {
                data.names[i].surname = value.into();
            }
        }
        "birth_surname" => match data.names.iter().position(|n| n.kind == NameKind::Birth) {
            Some(i) => data.names[i].surname = value.into(),
            None => {
                let given = data
                    .names
                    .iter()
                    .find(|n| n.kind == NameKind::Primary)
                    .map(|n| n.given.clone())
                    .unwrap_or_default();
                data.names.push(Name {
                    given,
                    surname: value.into(),
                    kind: NameKind::Birth,
                    ..Default::default()
                });
            }
        },
        "birth_date" => set_event(&mut data.events, "birth", false, value),
        "birth_place" => set_event(&mut data.events, "birth", true, value),
        "death_date" => set_event(&mut data.events, "death", false, value),
        "death_place" => set_event(&mut data.events, "death", true, value),
        "occupation" => match data.events.iter_mut().find(|e| e.kind == "occupation") {
            // poznámka pod povoláním zůstane
            Some(e) => {
                let (_, note) = crate::event_note::split("occupation", &e.description);
                e.description = format!("{value}\n{note}").trim_end().to_string();
            }
            None => data.events.push(EventData {
                kind: "occupation".into(),
                description: value.into(),
                ..Default::default()
            }),
        },
        _ => {}
    }
}

/// První rok (tři nebo čtyři číslice) v textu data.
fn year_in(text: &str) -> Option<i32> {
    text.split(|c: char| !c.is_ascii_digit())
        .find(|s| matches!(s.len(), 3 | 4))
        .and_then(|s| s.parse().ok())
}

fn new_person_data(n: &NewPerson) -> PersonData {
    // narozený před víc než 100 lety bez data úmrtí se bere jako zemřelý
    let this_year = year_in(&crate::edit::now_iso()).unwrap_or(2000);
    // u „194x“ rozhoduje nejpozdější možný rok
    let born = match crate::date::unclear::read(&n.birth_date).and_then(|d| d.ends()) {
        Some((_, latest)) => Some(latest.year),
        None => year_in(&n.birth_date),
    };
    let old = born.is_some_and(|y| y < this_year - 100);
    let mut data = PersonData {
        sex: Some(Sex::from_code(&n.sex)),
        living: !old,
        names: vec![Name {
            given: n.given.trim().into(),
            surname: n.surname.trim().into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    };
    for (field, value) in [
        ("birth_surname", &n.birth_surname),
        ("birth_date", &n.birth_date),
        ("birth_place", &n.birth_place),
        ("death_date", &n.death_date),
        ("death_place", &n.death_place),
        ("occupation", &n.occupation),
    ] {
        if !value.trim().is_empty() {
            set_field(&mut data, field, value.trim());
        }
    }
    data
}
