//! Poznámky při načtení změn z GEDCOM: jiné znění poznámky osoby nebo události se nepřidá samo,
//! uživatel vybere, jestli novou nahradit starou, nechat starou, nebo nechat obě.
//!
//! Poznámku rodiny ukládá program k oběma partnerům. Mají-li ji oba stejnou, ptá se jednou.
//! Odmítnuté znění si rodokmen pamatuje (`meta`), takže se na ně tentýž soubor podruhé neptá.

use std::collections::HashSet;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::merge::{Decider, EventRow, MergeConflict, event_field_label};
use crate::model::PersonId;
use crate::store::StoreError;

/// Co udělat s jinak znějící poznámkou.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoteChoice {
    /// Nechat poznámku rodokmenu, novou nepřevzít.
    Keep,
    /// Nechat obě.
    Both,
    /// Nahradit poznámku rodokmenu (pořadí v [`MergeConflict::notes`]) novou.
    Replace(usize),
}

/// Volba u jednoho rozdílu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MergeChoice {
    /// `true` = převzít hodnotu z druhého rodokmenu.
    Take(bool),
    Note(NoteChoice),
}

impl From<bool> for MergeChoice {
    fn from(take: bool) -> Self {
        MergeChoice::Take(take)
    }
}

const KEPT: &str = "merge_kept:";

/// Znění poznámek, která uživatel při dřívějším načtení odmítl.
#[derive(Debug, Default)]
pub(crate) struct KeptNotes {
    known: HashSet<String>,
    new: Vec<String>,
    /// Partneři právě spojované osoby (poznámka rodiny je u obou).
    pub(crate) partners: HashSet<PersonId>,
}

impl KeptNotes {
    pub(crate) fn read(conn: &Connection) -> Result<Self, StoreError> {
        let known = conn
            .prepare("SELECT key FROM meta WHERE substr(key, 1, ?1) = ?2")?
            .query_map(params![KEPT.len() as i64, KEPT], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(Self {
            known,
            ..Self::default()
        })
    }

    pub(crate) fn write(&self, conn: &Connection) -> Result<(), StoreError> {
        for key in &self.new {
            conn.execute(
                "INSERT OR IGNORE INTO meta (key, value) VALUES (?1, '1')",
                [key],
            )?;
        }
        Ok(())
    }
}

/// Zeptá se na poznámku `text`, místo které má rodokmen poznámky `own`. `owner` je osoba nebo
/// událost, které poznámka patří.
fn ask(
    d: &mut Decider,
    key: &str,
    owner: &str,
    label: String,
    own: &[&str],
    text: &str,
) -> NoteChoice {
    let mark = format!(
        "{KEPT}{owner}:{}",
        crate::safety::sha256_hex(text.as_bytes())
    );
    let person = d.person;
    let Some(kept) = d.notes.as_mut() else {
        return NoteChoice::Both;
    };
    if kept.known.contains(&mark) {
        return NoteChoice::Keep;
    }
    // stejná otázka už padla u partnera
    let shared = d.conflicts.iter_mut().find(|c| {
        c.person.is_some_and(|p| kept.partners.contains(&p))
            && c.label == label
            && c.other_value == text
            && c.notes == own
    });
    let key = match shared {
        Some(c) => {
            if person != c.person && !c.shared {
                c.subject = crate::i18n::join_and(vec![c.subject.clone(), d.subject.clone()]);
                c.shared = true;
            }
            c.key.clone()
        }
        None => {
            d.conflicts.push(MergeConflict {
                key: key.to_string(),
                subject: d.subject.clone(),
                person,
                label,
                this_value: own.join("\n"),
                other_value: text.to_string(),
                this_media: None,
                other_media: None,
                notes: own.iter().map(|s| s.to_string()).collect(),
                shared: false,
            });
            key.to_string()
        }
    };
    let choice = match d.choices.get(&key) {
        Some(MergeChoice::Note(NoteChoice::Replace(i))) if *i >= own.len() => NoteChoice::Both,
        Some(MergeChoice::Note(c)) => *c,
        Some(MergeChoice::Take(true)) => NoteChoice::Replace(0),
        Some(MergeChoice::Take(false)) => NoteChoice::Keep,
        None => NoteChoice::Both,
    };
    if choice == NoteChoice::Keep {
        kept.new.push(mark);
    }
    choice
}

/// Spojí poznámky osoby (`notes`: druh, text) s poznámkami ze souboru.
pub(crate) fn merge_person_notes(
    d: &mut Decider,
    key: &str,
    notes: &mut Vec<(String, String)>,
    other: &[(String, String)],
) {
    for kind in ["note", "registry"] {
        let own: Vec<(usize, String)> = notes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.0 == kind && !n.1.trim().is_empty())
            .map(|(i, n)| (i, n.1.trim().to_string()))
            .collect();
        let mut texts: Vec<String> = other
            .iter()
            .filter(|n| n.0 == kind && !n.1.trim().is_empty())
            .map(|n| n.1.trim().to_string())
            .collect();
        // jedna poznámka se porovná s celým zněním ze souboru, i když je tam po částech
        if own.len() == 1 && texts.len() > 1 {
            texts = vec![texts.join("\n")];
        }
        let label = tr_label(kind);
        let mut replaced: HashSet<usize> = HashSet::new();
        for (n, text) in texts.iter().enumerate() {
            let own_all = own.iter().map(|o| o.1.as_str()).collect::<Vec<_>>();
            if own_all.join("\n").contains(text.as_str())
                || notes
                    .iter()
                    .any(|x| x.0 == kind && x.1.contains(text.as_str()))
            {
                continue;
            }
            // pokračování poznámky, kterou osoba má
            let longer = own
                .iter()
                .filter(|(i, o)| !replaced.contains(i) && text.contains(o.as_str()))
                .max_by_key(|(_, o)| o.len());
            if let Some((i, _)) = longer {
                notes[*i].1 = text.clone();
                replaced.insert(*i);
                continue;
            }
            // poznámky, které soubor uvádí také, nová nenahrazuje
            let open: Vec<&(usize, String)> = own
                .iter()
                .filter(|(_, o)| {
                    !texts
                        .iter()
                        .any(|t| t.contains(o.as_str()) || o.contains(t.as_str()))
                })
                .collect();
            let choice = if open.is_empty() {
                NoteChoice::Both
            } else {
                let values: Vec<&str> = open.iter().map(|o| o.1.as_str()).collect();
                let owner = format!("{key}:{kind}");
                ask(
                    d,
                    &format!("{owner}:{n}"),
                    &owner,
                    label.clone(),
                    &values,
                    text,
                )
            };
            match choice {
                NoteChoice::Keep => {}
                NoteChoice::Both => notes.push((kind.to_string(), text.clone())),
                NoteChoice::Replace(i) => {
                    let i = open[i].0;
                    // dvě nové poznámky místo jedné staré
                    if replaced.insert(i) {
                        notes[i].1 = text.clone();
                    } else {
                        notes[i].1 = format!("{}\n{text}", notes[i].1);
                    }
                }
            }
        }
    }
}

fn tr_label(kind: &str) -> String {
    match kind {
        "registry" => tr!("merge.note_registry"),
        _ => tr!("merge.note"),
    }
}

/// U povolání, vzdělání a obecné události je první řádek popisu její hodnota, zbytek poznámka.
fn split(kind: &str, description: &str) -> (String, String) {
    let text = description.trim();
    if !matches!(kind, "occupation" | "education" | "event") {
        return (String::new(), text.to_string());
    }
    match text.split_once('\n') {
        Some((head, rest)) => (head.trim().to_string(), rest.trim().to_string()),
        None => (text.to_string(), String::new()),
    }
}

/// Je to táž událost, i když má jinou poznámku? (Druhy, kterých může být víc.)
pub(crate) fn same_but_note(a: &EventRow, b: &EventRow) -> bool {
    let (head, other) = (
        split(&a.kind, &a.description).0,
        split(&b.kind, &b.description).0,
    );
    a.kind == b.kind
        && a.same_date(b)
        && a.place.trim() == b.place.trim()
        && head == other
        && !(a.date_text.trim().is_empty() && a.place.trim().is_empty() && head.is_empty())
}

/// Spojí poznámku události; vrací, zda se z druhé něco převzalo.
pub(crate) fn merge_description(
    d: &mut Decider,
    key: &str,
    this: &mut EventRow,
    other: &EventRow,
) -> bool {
    let whole = |e: &EventRow| (String::new(), e.description.trim().to_string());
    let (mut own, mut new) = (
        split(&this.kind, &this.description),
        split(&other.kind, &other.description),
    );
    if own.0 != new.0 {
        (own, new) = (whole(this), whole(other));
    }
    let (head, own) = own;
    let text = new.1;
    if own.contains(&text) {
        return false;
    }
    let result = if text.contains(&own) {
        text
    } else {
        let owner = format!("e{}", this.id);
        let label = event_field_label("description", &this.kind);
        match ask(
            d,
            &format!("{key}:description"),
            &owner,
            label,
            &[&own],
            &text,
        ) {
            NoteChoice::Keep => return false,
            NoteChoice::Both => format!("{own}\n{text}"),
            NoteChoice::Replace(_) => text,
        }
    };
    this.description = [head, result]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    true
}
