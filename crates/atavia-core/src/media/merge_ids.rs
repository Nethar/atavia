//! Načtení změn z GEDCOM: oprava knihy podle jejího čísla a výslovné zrušení vazby nebo
//! události (`_REMOVE`). Co v souboru jen chybí, zůstává.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::merge::{Decider, EventRow, TreeData, fold};
use super::merge_notes::merge_text;
use crate::gedcom::uid::{self, UidKind};
use crate::model::{FamilyId, PersonId};
use crate::sources::{SourceData, SourceId};
use crate::store::StoreError;

/// Doplní událostem souboru číslo téže události v tomto rodokmenu.
pub(super) fn mark_known_events(
    this: &Connection,
    other: &Connection,
    data: &mut TreeData,
) -> Result<(), StoreError> {
    let known = uid::known(this, other, UidKind::Event)?;
    if known.is_empty() {
        return Ok(());
    }
    let persons = data.persons.values_mut().flat_map(|p| &mut p.events);
    let families = data.families.values_mut().flat_map(|f| &mut f.events);
    for e in persons.chain(families) {
        e.known = known.get(&e.id).copied();
    }
    Ok(())
}

/// Knihy, které soubor opravuje: číslo v tomto rodokmenu a nové údaje podle voleb.
pub(super) fn plan_sources(
    d: &mut Decider,
    this: &Connection,
    other: &Connection,
) -> Result<Vec<(SourceId, SourceData)>, StoreError> {
    let mut known: Vec<(SourceId, SourceId)> = crate::sources::known_sources(this, other)?
        .into_iter()
        .collect();
    known.sort();
    let mut out: Vec<(SourceId, SourceData)> = Vec::new();
    for (theirs, ours) in known {
        // knihu může soubor uvádět dvakrát, druhá oprava navazuje na první
        let earlier = out.iter().position(|x| x.0 == ours).map(|i| out.remove(i));
        let corrected = earlier.is_some();
        let own = match earlier {
            Some((_, source)) => source,
            None => crate::sources::read_source(this, ours)?,
        };
        let new = crate::sources::read_source(other, theirs)?;
        let mut merged = own.clone();
        d.subject = own.title.clone();
        d.person = None;
        let fields = [
            ("title", &mut merged.title, &new.title),
            ("author", &mut merged.author, &new.author),
            ("repository", &mut merged.repository, &new.repository),
            ("call_number", &mut merged.call_number, &new.call_number),
            ("volume", &mut merged.scope.volume, &new.scope.volume),
            ("url", &mut merged.url, &new.url),
            ("note", &mut merged.note, &new.note),
        ];
        for (field, value, new) in fields {
            let label = crate::i18n::text(&format!("merge.source.{field}"));
            if d.pick(format!("b{ours}:{field}"), label, value, new) {
                *value = new.trim().to_string();
            }
        }
        if corrected || merged != own {
            out.push((ours, merged));
        }
    }
    Ok(out)
}

/// Poznámky míst, které soubor uvádí jinak: číslo místa v tomto rodokmenu a nové znění podle
/// voleb. Místu bez poznámky ji doplní [`crate::places::merge::copy_details`].
pub(super) fn plan_places(
    d: &mut Decider,
    this: &Connection,
    other: &Connection,
) -> Result<Vec<(i64, String)>, StoreError> {
    let mut out = Vec::new();
    if d.notes.is_none() {
        return Ok(out);
    }
    let noted = |conn: &Connection| -> Result<Vec<(i64, String, String)>, StoreError> {
        Ok(conn
            .prepare(
                "SELECT id, name, note FROM place WHERE trim(coalesce(note, '')) <> '' ORDER BY name",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<_, _>>()?)
    };
    let own: HashMap<String, (i64, String)> = noted(this)?
        .into_iter()
        .map(|(id, name, note)| (name, (id, note)))
        .collect();
    for (_, name, text) in noted(other)? {
        let Some((id, note)) = own.get(&name) else {
            continue;
        };
        d.person = None;
        let key = format!("l{id}:note");
        let label = tr!("merge.place_note");
        d.subject = name;
        if let Some(note) = merge_text(d, &key, label, note, &text) {
            out.push((*id, note));
        }
    }
    Ok(out)
}

/// Osoba v záznamu `_REMOVE`: ID (`REFN`) a pro kontrolu jméno.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Mentioned {
    pub(crate) ident: String,
    pub(crate) given: String,
    pub(crate) surname: String,
}

/// Co má spojení podle souboru zrušit (záznam `0 _REMOVE`, který jiné programy přeskočí).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Removal {
    /// Odpojit osobu od dítěte nebo partnera.
    Link { person: Mentioned, from: Mentioned },
    /// Smazat událost podle jejího čísla.
    Event { uid: String },
    /// Smazat jednorázovou událost osoby (narození, pohřeb …).
    Single { person: Mentioned, kind: String },
}

const REMOVALS: &str = "merge_removals";

pub(crate) fn remember_removals(conn: &Connection, list: &[Removal]) -> Result<(), StoreError> {
    if !list.is_empty() {
        conn.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            [
                REMOVALS,
                &serde_json::to_string(list).expect("seznam jde serializovat"),
            ],
        )?;
    }
    Ok(())
}

/// Vazba nebo událost tohoto rodokmenu, kterou uživatel nechal zrušit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Removed {
    Parent {
        family: FamilyId,
        child: PersonId,
        parent: PersonId,
    },
    Partner {
        family: FamilyId,
        person: PersonId,
    },
    Event(i64),
}

/// Osoba podle ID; jméno nebo příjmení musí souhlasit, aby soubor k jinému rodokmenu nic nezrušil.
fn find(this: &TreeData, m: &Mentioned) -> Option<PersonId> {
    let p = this.persons.values().find(|p| p.ident.trim() == m.ident)?;
    let same = |a: &str, b: &str| !b.trim().is_empty() && fold(a) == fold(b);
    p.names
        .iter()
        .any(|n| same(&n.given, &m.given) || same(&n.surname, &m.surname))
        .then_some(p.id)
}

/// Zeptá se na vše, co se podle souboru má zrušit a v tomto rodokmenu opravdu je.
pub(super) fn plan_removals(
    d: &mut Decider,
    conn: &Connection,
    other: &Connection,
    this: &TreeData,
) -> Result<Vec<Removed>, StoreError> {
    let text: Option<String> = other
        .query_row("SELECT value FROM meta WHERE key = ?1", [REMOVALS], |r| {
            r.get(0)
        })
        .optional()?;
    let list: Vec<Removal> = text
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let name = |id: PersonId| {
        this.persons
            .get(&id)
            .map_or_else(String::new, |p| p.display())
    };
    let tree = uid::tree_number(conn)?;
    let mut out: Vec<Removed> = Vec::new();
    for removal in &list {
        match removal {
            Removal::Link { person, from } => {
                let (Some(p), Some(from)) = (find(this, person), find(this, from)) else {
                    continue;
                };
                for f in this.families.values() {
                    let has = |x: PersonId| f.partners().any(|y| y == x);
                    if !has(p) {
                        continue;
                    }
                    let (key, label, removed) = if f.children.iter().any(|c| c.0 == from) {
                        (
                            format!("u{}:c{from}:{p}", f.id),
                            tr!("merge.remove.parent"),
                            Removed::Parent {
                                family: f.id,
                                child: from,
                                parent: p,
                            },
                        )
                    } else if from != p && has(from) {
                        (
                            format!("u{}:p{p}", f.id),
                            tr!("merge.remove.partner"),
                            Removed::Partner {
                                family: f.id,
                                person: p,
                            },
                        )
                    } else {
                        continue;
                    };
                    d.subject = name(from);
                    d.person = Some(from);
                    if d.pick(key, &label, &name(p), &tr!("merge.remove.unlink"))
                        && !out.contains(&removed)
                    {
                        out.push(removed);
                    }
                }
            }
            Removal::Event { uid } => {
                let Some(id) = tree.and_then(|t| uid::parse(t, UidKind::Event, uid)) else {
                    continue;
                };
                let person = this
                    .persons
                    .values()
                    .find_map(|p| Some((p.id, p.display(), p.events.iter().find(|e| e.id == id)?)));
                let family = || {
                    this.families.values().find_map(|f| {
                        // svatbu a rozvod soubor jen opravuje, mažou se v programu
                        let e = f.events.iter().find(|e| {
                            e.id == id && !matches!(e.kind.as_str(), "marriage" | "divorce")
                        })?;
                        let names = crate::i18n::join_and(f.partners().map(name).collect());
                        Some((f.partners().next()?, names, e))
                    })
                };
                if let Some((person, subject, e)) = person.or_else(family) {
                    ask_event(d, &mut out, person, subject, e);
                }
            }
            Removal::Single { person, kind } => {
                let Some(p) = find(this, person).map(|id| &this.persons[&id]) else {
                    continue;
                };
                if let Some(e) = p.event(kind) {
                    ask_event(d, &mut out, p.id, p.display(), e);
                }
            }
        }
    }
    Ok(out)
}

fn ask_event(
    d: &mut Decider,
    out: &mut Vec<Removed>,
    person: PersonId,
    subject: String,
    e: &EventRow,
) {
    let label = crate::i18n::event_label(&e.kind);
    let text = [&e.description, &e.date_text, &e.place]
        .into_iter()
        .map(|s| s.trim().replace('\n', " "))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let text = if text.is_empty() {
        label.to_string()
    } else {
        text
    };
    d.subject = subject;
    d.person = Some(person);
    let take = d.pick(
        format!("x{}", e.id),
        &label,
        &text,
        &tr!("merge.remove.delete"),
    );
    if take && !out.contains(&Removed::Event(e.id)) {
        out.push(Removed::Event(e.id));
    }
}

pub(super) fn apply_removals(conn: &Connection, list: &[Removed]) -> Result<(), StoreError> {
    // odpojením jednoho dítěte se rodina rozdělí; druhý rodič se hledá v té nové
    let mut moved: HashMap<(FamilyId, PersonId), FamilyId> = HashMap::new();
    for &removed in list {
        match removed {
            Removed::Parent {
                family,
                child,
                parent,
            } => {
                let family = moved.get(&(family, child)).copied().unwrap_or(family);
                let own = crate::edit::unlink_parent(conn, child, family, parent)?;
                moved.insert((family, child), own);
                // bez obou rodičů nezbývá ani rodina, ve které by dítě bylo samo
                conn.execute(
                    "DELETE FROM family WHERE id = ?1 AND partner1 IS NULL AND partner2 IS NULL
                       AND (SELECT count(*) FROM family_child WHERE family_id = ?1) < 2",
                    [own],
                )?;
            }
            Removed::Partner { family, person } => {
                crate::edit::unlink_partner(conn, family, person)?
            }
            Removed::Event(id) => {
                conn.execute("DELETE FROM event WHERE id = ?1", [id])?;
            }
        }
    }
    Ok(())
}
