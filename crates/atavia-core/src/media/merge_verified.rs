//! Zrušení „k ověření“ podle souboru GEDCOM: `_VERIFIED Y` u události a `_VERIFIED HUSB`,
//! `WIFE` nebo `BOTH` u vazby na rodiče. Chybějící značka nic neruší.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::merge::{Decider, EventRow, MergeConflict, MergePairs, TreeData};
use crate::model::PersonId;
use crate::store::StoreError;

/// Co soubor říká o ověření události.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Verified {
    #[default]
    No,
    Yes,
    /// Událost je v souboru jen kvůli značce, jako nová se proto nepřidá.
    Only,
}

/// Značky `_VERIFIED` ze souboru načteného kvůli spojení.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct VerifiedMarks {
    pub(crate) events: Vec<(i64, Verified)>,
    /// Dítě a rodič.
    pub(crate) parents: Vec<(PersonId, PersonId)>,
}

const KEY: &str = "merge_verified";

pub(crate) fn remember(conn: &Connection, marks: &VerifiedMarks) -> Result<(), StoreError> {
    if !marks.events.is_empty() || !marks.parents.is_empty() {
        conn.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            [
                KEY,
                &serde_json::to_string(marks).expect("značky jdou serializovat"),
            ],
        )?;
    }
    Ok(())
}

fn read(other: &Connection) -> Result<VerifiedMarks, StoreError> {
    let text: Option<String> = other
        .query_row("SELECT value FROM meta WHERE key = ?1", [KEY], |r| r.get(0))
        .optional()?;
    Ok(text
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default())
}

/// Doplní událostem souboru, že je potvrzuje.
pub(super) fn mark_events(other: &Connection, data: &mut TreeData) -> Result<(), StoreError> {
    let marks: HashMap<i64, Verified> = read(other)?.events.into_iter().collect();
    if marks.is_empty() {
        return Ok(());
    }
    let persons = data.persons.values_mut().flat_map(|p| &mut p.events);
    let families = data.families.values_mut().flat_map(|f| &mut f.events);
    for e in persons.chain(families) {
        e.verified = marks.get(&e.id).copied().unwrap_or_default();
    }
    Ok(())
}

/// Nabídne zrušení; `values` jsou klíče rozdílů, na jejichž volbě závisí, co soubor potvrzuje.
fn ask(d: &mut Decider, key: String, label: String, note: String, values: Vec<String>) -> bool {
    let take = d.takes(&key);
    // tutéž událost nebo vazbu může soubor potvrzovat dvakrát, ptá se jednou
    if let Some(c) = d.conflicts.iter_mut().find(|c| c.key == key) {
        c.verifies.get_or_insert_default().extend(values);
        return take;
    }
    d.conflicts.push(MergeConflict {
        key,
        subject: d.subject.clone(),
        person: d.person,
        label,
        this_value: note,
        other_value: String::new(),
        this_media: None,
        other_media: None,
        notes: Vec::new(),
        shared: false,
        frames: None,
        finer: false,
        verifies: Some(values),
    });
    take
}

/// Zeptá se na zrušení značky u události `this`, kterou soubor potvrzuje (`other`). `None`, když
/// není co rušit. Ptá se až po rozdílech v datu a místě, `asked` je jejich počet předtím.
pub(super) fn ask_event(
    d: &mut Decider,
    key: &str,
    this: &EventRow,
    other: &EventRow,
    asked: usize,
) -> Option<bool> {
    if other.verified == Verified::No || !this.unverified {
        return None;
    }
    let values = d.conflicts[asked..]
        .iter()
        .filter(|c| {
            // další hodnota téhož údaje má za klíčem ještě „#hodnota“ (viz `Decider::question`)
            c.key.strip_prefix(key).is_some_and(|rest| {
                [":date", ":place"].contains(&rest.split('#').next().unwrap_or_default())
            })
        })
        .map(|c| c.key.clone())
        .collect();
    let mut event = crate::i18n::event_label(&this.kind).to_string();
    let text = this.short_text();
    if !text.is_empty() {
        event = format!("{event} ({text})");
    }
    let note = match this.verify_note.trim() {
        "" => String::new(),
        note => tr!("gedcom.verify_note", text = note),
    };
    let label = tr!("merge.verified.event", event = event);
    Some(ask(d, format!("{key}:verified"), label, note, values))
}

/// Totéž u události, která se jinak nemění.
pub(super) fn confirm_event(d: &mut Decider, key: &str, this: &mut EventRow, other: &EventRow) {
    let asked = d.conflicts.len();
    if ask_event(d, key, this, other, asked) == Some(true) {
        this.unverified = false;
        this.verify_note.clear();
    }
}

/// Neověření rodiče, které soubor potvrzuje a uživatel s tím souhlasí (dítě a rodič). Jiného
/// rodiče, než kterého dítě v tomto rodokmenu má, se značka netýká.
pub(super) fn plan_parents(
    d: &mut Decider,
    conn: &Connection,
    other: &Connection,
    this: &TreeData,
    pairs: &MergePairs,
) -> Result<Vec<(PersonId, PersonId)>, StoreError> {
    let confirmed = read(other)?.parents;
    if confirmed.is_empty() {
        return Ok(Vec::new());
    }
    let unverified = crate::relation::unverified::all(conn)?;
    let mut out = Vec::new();
    for (child, parent) in confirmed {
        let (Some(&child), Some(&parent)) = (pairs.get(&child), pairs.get(&parent)) else {
            continue;
        };
        if !unverified.contains(&(child, parent)) {
            continue;
        }
        let (c, p) = (&this.persons[&child], &this.persons[&parent]);
        d.subject = c.display();
        d.person = Some(child);
        let label = trs!(
            "merge.verified.parent",
            Some(crate::model::Sex::from_code(&p.sex)),
            name = p.display()
        );
        let key = format!("p{child}:verified:{parent}");
        if ask(d, key, label, String::new(), Vec::new()) {
            out.push((child, parent));
        }
    }
    Ok(out)
}
