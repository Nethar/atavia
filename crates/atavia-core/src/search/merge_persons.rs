//! Sloučení dvou osob jednoho rodokmenu (duplicity po importu nebo spojení).
//!
//! Osoba `keep` zůstane, osoba `remove` se do ní sloučí a zmizí. Údaje se spojí
//! stejně jako při spojení rodokmenů (`media::merge`): chybějící se doplní, u rozdílných
//! vybere uživatel. Všechny odkazy na slučovanou osobu (rodiny, kmotři a svědci,
//! citace, fotky, skupiny, zobrazení) se převedou na ponechanou osobu; shodné
//! svazky se stejným partnerem se spojí. Celé sloučení je jeden krok Zpět.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::card::{MediaId, PersonRef};
use crate::media::merge::{
    Decider, EventRow, FamilyRow, MergeChoices, MergeConflict, PersonRow, SINGLE_EVENTS, TreeData,
    merge_events, merge_person, read_tree, union_label, write_events, write_person_data,
};
use crate::model::{FamilyId, PersonId};
use crate::store::{Store, StoreError};

/// Údaj osoby v porovnání vedle sebe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MergeFact {
    pub label: String,
    pub value: String,
}

/// Jedna ze slučovaných osob.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MergeSide {
    pub person: PersonRef,
    pub facts: Vec<MergeFact>,
}

/// Náhled sloučení: obě osoby a údaje, které se liší.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonMergePreview {
    pub keep: MergeSide,
    pub remove: MergeSide,
    /// Rozdílné údaje; volba `true` = převzít hodnotu slučované osoby.
    pub conflicts: Vec<MergeConflict>,
}

const PARENTS_KEY: &str = "parents";
const PORTRAIT_KEY: &str = "portrait";
const IDENT_KEY: &str = "ident";

fn err(msg: String) -> StoreError {
    StoreError::Invalid(msg)
}

fn names(data: &TreeData, ids: &[PersonId]) -> String {
    let mut v: Vec<String> = ids
        .iter()
        .filter_map(|p| data.persons.get(p))
        .map(|p| {
            let n = p.display();
            if n.is_empty() {
                tr!("common.no_name")
            } else {
                n
            }
        })
        .collect();
    v.dedup();
    v.join(", ")
}

/// Vlastní (biologická) rodina osoby: rodina, kde je dítětem jako `birth`.
fn birth_family(data: &TreeData, p: PersonId) -> Option<&FamilyRow> {
    data.families
        .values()
        .find(|f| f.children.iter().any(|c| c.0 == p && c.1 == "birth"))
}

fn event_text(e: &EventRow) -> String {
    let mut parts = Vec::new();
    if !e.date_text.trim().is_empty() {
        parts.push(e.date_text.trim().to_string());
    }
    if !e.place.trim().is_empty() {
        parts.push(e.place.trim().to_string());
    }
    parts.join(", ")
}

fn side(store: &Store, data: &TreeData, id: PersonId) -> Result<MergeSide, StoreError> {
    let person = store
        .person_ref(id)?
        .ok_or_else(|| err(tr!("edit.no_person")))?;
    let p = &data.persons[&id];
    let mut facts = vec![MergeFact {
        label: tr!("duplicates.field.id"),
        value: p.ident.clone(),
    }];
    for kind in ["birth", "baptism", "death", "burial"] {
        if let Some(e) = p.event(kind) {
            let value = event_text(e);
            if !value.is_empty() {
                facts.push(MergeFact {
                    label: crate::i18n::event_label(kind),
                    value,
                });
            }
        }
    }
    let parents = data.parents_of(id);
    if !parents.is_empty() {
        facts.push(MergeFact {
            label: tr!("duplicates.field.parents"),
            value: names(data, &parents),
        });
    }
    let partners = data.partners_of(id);
    if !partners.is_empty() {
        facts.push(MergeFact {
            label: tr!("duplicates.field.partners"),
            value: names(data, &partners),
        });
    }
    let children = data.children_of(id);
    if !children.is_empty() {
        facts.push(MergeFact {
            label: tr!("duplicates.field.children"),
            value: names(data, &children),
        });
    }
    Ok(MergeSide { person, facts })
}

/// Svazky slučované osoby se stejným partnerem jako některý svazek ponechané osoby:
/// (svazek ponechané osoby, svazek slučované osoby).
fn family_pairs(data: &TreeData, keep: PersonId, remove: PersonId) -> Vec<(FamilyId, FamilyId)> {
    let partner_of = |f: &FamilyRow, me: PersonId| f.partners().find(|&x| x != me);
    let wedding = |f: &FamilyRow| f.events.iter().find(|e| e.kind == "marriage").cloned();
    let same_wedding = |a: &FamilyRow, b: &FamilyRow| match (wedding(a), wedding(b)) {
        (Some(a), Some(b)) => !a.date_text.trim().is_empty() && a.same_date(&b),
        _ => false,
    };
    let mut out: Vec<(FamilyId, FamilyId)> = Vec::new();
    // titíž dva mohli mít svazků víc: nejdřív se spojí ty se stejným datem svatby
    for by_date in [true, false] {
        for fb in data
            .families
            .values()
            .filter(|f| f.partners().any(|x| x == remove))
        {
            let Some(other) = partner_of(fb, remove) else {
                continue;
            };
            if other == keep || out.iter().any(|x| x.1 == fb.id) {
                continue;
            }
            if let Some(fa) = data.families.values().find(|f| {
                f.id != fb.id
                    && !out.iter().any(|x| x.0 == f.id)
                    && f.partners().any(|x| x == keep)
                    && partner_of(f, keep) == Some(other)
                    && (!by_date || same_wedding(f, fb))
            }) {
                out.push((fa.id, fb.id));
            }
        }
    }
    out
}

/// Rozdíly a spojené podoby osoby a svazků podle voleb.
struct Plan {
    person: PersonRow,
    families: Vec<(FamilyId, FamilyId, String, Vec<EventRow>)>,
    take_parents: bool,
    portrait: Option<MediaId>,
    ident: Option<String>,
    conflicts: Vec<MergeConflict>,
}

fn plan(
    data: &TreeData,
    keep: PersonId,
    remove: PersonId,
    choices: &MergeChoices,
) -> Result<Plan, StoreError> {
    let (Some(a), Some(b)) = (data.persons.get(&keep), data.persons.get(&remove)) else {
        return Err(err(tr!("edit.no_person")));
    };
    if keep == remove {
        return Err(err(tr!("duplicates.same_person")));
    }
    let mut d = Decider::new(choices);
    d.subject = a.display();
    d.person = Some(keep);
    let person = merge_person(&mut d, "p", a, b);

    // ID: ponechá se ID ponechané osoby, pokud uživatel nevybere jinak
    // (automaticky přidělené ID = číslo záznamu se nenabízí)
    let ident = (b.ident.trim() != remove.to_string()
        && d.pick(
            IDENT_KEY.into(),
            &tr!("duplicates.field.id"),
            &a.ident,
            &b.ident,
        ))
    .then(|| b.ident.clone());

    // rodiče: jen jedna vlastní rodina
    let mut take_parents = false;
    if let (Some(fa), Some(fb)) = (birth_family(data, keep), birth_family(data, remove))
        && fa.id != fb.id
    {
        let pa: Vec<PersonId> = fa.partners().collect();
        let pb: Vec<PersonId> = fb.partners().collect();
        take_parents = d.pick(
            PARENTS_KEY.into(),
            &tr!("duplicates.field.parents"),
            &names(data, &pa),
            &names(data, &pb),
        );
    }

    // portrét
    let portrait = match (a.portrait, b.portrait) {
        (Some(x), Some(y)) if x != y => {
            let take = d.takes(PORTRAIT_KEY);
            d.conflicts.push(MergeConflict {
                key: PORTRAIT_KEY.into(),
                subject: a.display(),
                person: Some(keep),
                label: tr!("merge.portrait"),
                this_value: String::new(),
                other_value: String::new(),
                this_media: Some(x),
                other_media: Some(y),
                notes: Vec::new(),
                shared: false,
                frames: None,
                finer: false,
                verifies: None,
            });
            if take { Some(y) } else { Some(x) }
        }
        (x, y) => x.or(y),
    };

    // svazky se stejným partnerem
    let mut families = Vec::new();
    for (fa_id, fb_id) in family_pairs(data, keep, remove) {
        let (fa, fb) = (&data.families[&fa_id], &data.families[&fb_id]);
        let partner = fa
            .partners()
            .find(|&x| x != keep)
            .and_then(|x| data.persons.get(&x))
            .map(|p| p.display())
            .unwrap_or_default();
        d.subject = tr!("duplicates.union_with", name = partner);
        let key = format!("f{fb_id}");
        let kind = if d.pick(
            format!("{key}:kind"),
            &tr!("merge.union_kind"),
            union_label(&fa.kind),
            union_label(&fb.kind),
        ) {
            fb.kind.clone()
        } else {
            fa.kind.clone()
        };
        let mut events = fa.events.clone();
        merge_events(&mut d, &key, &mut events, &fb.events);
        reuse_event_ids(&mut events, &fb.events);
        families.push((fa_id, fb_id, kind, events));
    }
    let mut person = person;
    reuse_event_ids(&mut person.events, &b.events);
    Ok(Plan {
        person,
        families,
        take_parents,
        portrait,
        ident,
        conflicts: d.conflicts,
    })
}

/// Události převzaté ze slučované osoby mají v plánu id 0 (jako z cizího rodokmenu);
/// tady zůstávají tytéž záznamy, aby se s nimi přesunuly i citace.
fn reuse_event_ids(events: &mut [EventRow], from: &[EventRow]) {
    let mut used = BTreeSet::new();
    for e in events.iter_mut().filter(|e| e.id == 0) {
        if let Some(src) = from.iter().find(|o| {
            !used.contains(&o.id)
                && o.kind == e.kind
                && o.date_text == e.date_text
                && o.place == e.place
                && o.description == e.description
        }) {
            used.insert(src.id);
            e.id = src.id;
        }
    }
}

/// Tabulky a sloupce, které odkazují na tabulku `target` (podle cizích klíčů).
fn references(conn: &Connection, target: &str) -> Result<Vec<(String, String)>, StoreError> {
    let tables: Vec<String> = conn
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut out = Vec::new();
    for t in tables {
        let mut stmt = conn.prepare(&format!("PRAGMA foreign_key_list(\"{t}\")"))?;
        let cols: Vec<(String, String)> = stmt
            .query_map([], |r| Ok((r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?
            .collect::<Result<_, _>>()?;
        for (table, col) in cols {
            if table == target {
                out.push((t.clone(), col));
            }
        }
    }
    Ok(out)
}

/// Odkazy osob u událostí (kmotr, svědek …): (událost, druh, jméno) → osoba.
type DetailLinks = Vec<(i64, String, String, PersonId)>;

fn detail_links(conn: &Connection, event_ids: &[i64]) -> Result<DetailLinks, StoreError> {
    let mut stmt = conn.prepare_cached(
        "SELECT event_id, kind, value, person_id FROM event_detail
         WHERE event_id = ?1 AND person_id IS NOT NULL ORDER BY id",
    )?;
    let mut out = Vec::new();
    for id in event_ids {
        let rows: DetailLinks = stmt
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<Result<_, _>>()?;
        out.extend(rows);
    }
    Ok(out)
}

/// Obnoví odkazy na osoby u údajů událostí (zápis událostí je přepisuje jako text).
fn restore_links(
    conn: &Connection,
    links: &DetailLinks,
    remap: &BTreeMap<i64, i64>,
) -> Result<(), StoreError> {
    for (event, kind, value, person) in links {
        let event = remap.get(event).unwrap_or(event);
        conn.execute(
            "UPDATE event_detail SET person_id = ?4 WHERE id = (
                 SELECT id FROM event_detail WHERE event_id = ?1 AND kind = ?2 AND value = ?3
                   AND person_id IS NULL ORDER BY id LIMIT 1)",
            params![event, kind, value, person],
        )?;
    }
    Ok(())
}

/// Události, které při spojení zanikly (jednorázové jako narození se spojily
/// s událostí ponechané osoby): staré id → id události, do které se spojila.
fn dropped_events(kept: &[EventRow], old: &[EventRow]) -> BTreeMap<i64, i64> {
    let ids: BTreeSet<i64> = kept.iter().map(|e| e.id).collect();
    old.iter()
        .filter(|e| !ids.contains(&e.id) && SINGLE_EVENTS.contains(&e.kind.as_str()))
        .filter_map(|e| {
            kept.iter()
                .filter(|k| k.kind == e.kind)
                .max_by_key(|k| k.primary)
                .map(|k| (e.id, k.id))
        })
        .collect()
}

/// Převede odkazy na události (citace) ze zaniklých událostí na spojené.
fn move_event_refs(conn: &Connection, remap: &BTreeMap<i64, i64>) -> Result<(), StoreError> {
    if remap.is_empty() {
        return Ok(());
    }
    for (table, col) in references(conn, "event")? {
        if table == "event_detail" {
            continue;
        }
        for (old, new) in remap {
            conn.execute(
                &format!("UPDATE OR IGNORE \"{table}\" SET \"{col}\" = ?2 WHERE \"{col}\" = ?1"),
                [old, new],
            )?;
        }
    }
    Ok(())
}

/// Smaže citace ponechané osoby a jejích událostí, které jsou po sloučení dvakrát
/// (stejný pramen a strana u téže osoby nebo události).
fn dedupe_citations(conn: &Connection, keep: PersonId) -> Result<(), StoreError> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'citation')",
        [],
        |r| r.get(0),
    )?;
    if exists {
        conn.execute(
            "DELETE FROM citation WHERE id IN (
                 SELECT c.id FROM citation c
                 WHERE (c.person_id = ?1 OR c.event_id IN (
                         SELECT e.id FROM event e
                         WHERE e.person_id = ?1 OR e.family_id IN (
                             SELECT id FROM family WHERE partner1 = ?1 OR partner2 = ?1)))
                   AND EXISTS (
                       SELECT 1 FROM citation d
                       WHERE d.id < c.id AND d.source_id = c.source_id AND d.page = c.page
                         AND (d.note = c.note
                              OR NOT EXISTS (SELECT 1 FROM source s WHERE s.id = c.source_id AND s.unsorted <> 0))
                         AND d.event_id IS c.event_id AND d.person_id IS c.person_id))",
            [keep],
        )?;
    }
    Ok(())
}

/// Osoby v uložených zobrazeních: slučovaná osoba se nahradí ponechanou.
fn update_views(conn: &Connection, keep: PersonId, remove: PersonId) -> Result<(), StoreError> {
    let rows: Vec<(i64, String)> = conn
        .prepare("SELECT id, data FROM tree_view")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (id, raw) in rows {
        let Ok(mut data) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let people = crate::views::people_in(&data);
        if !people.contains(&remove) {
            continue;
        }
        let has_keep = people.contains(&keep);
        if let Some(boxes) = data.get_mut("boxes").and_then(|b| b.as_array_mut()) {
            if has_keep {
                boxes.retain(|b| b.get("person").and_then(|p| p.as_i64()) != Some(remove));
            } else {
                for b in boxes.iter_mut() {
                    if b.get("person").and_then(|p| p.as_i64()) == Some(remove) {
                        b["person"] = serde_json::json!(keep);
                    }
                }
            }
        }
        conn.execute(
            "UPDATE tree_view SET data = ?2 WHERE id = ?1",
            params![id, data.to_string()],
        )?;
    }
    Ok(())
}

fn apply(
    conn: &Connection,
    data: &TreeData,
    keep: PersonId,
    remove: PersonId,
    plan: &Plan,
) -> Result<(), StoreError> {
    let a = &data.persons[&keep];
    let b = &data.persons[&remove];
    crate::relation::unverified::before_merge(conn, keep, remove)?;

    // ── osoba ──
    let birth = crate::edit::birth_key(conn, keep)?;
    let all_events: Vec<i64> = a.events.iter().chain(&b.events).map(|e| e.id).collect();
    let mut links = detail_links(conn, &all_events)?;
    let moved: Vec<i64> = plan
        .person
        .events
        .iter()
        .filter(|e| b.events.iter().any(|o| o.id == e.id))
        .map(|e| e.id)
        .collect();
    for id in &moved {
        conn.execute("UPDATE event SET person_id = ?2 WHERE id = ?1", [*id, keep])?;
    }
    write_person_data(conn, &plan.person)?;
    let mut remap = dropped_events(&plan.person.events, &b.events);

    // ── svazky se stejným partnerem ──
    for (fa, fb, kind, events) in &plan.families {
        let (fa_row, fb_row) = (&data.families[fa], &data.families[fb]);
        let ids: Vec<i64> = fa_row
            .events
            .iter()
            .chain(&fb_row.events)
            .map(|e| e.id)
            .collect();
        links.extend(detail_links(conn, &ids)?);
        for e in events
            .iter()
            .filter(|e| fb_row.events.iter().any(|o| o.id == e.id))
        {
            conn.execute("UPDATE event SET family_id = ?2 WHERE id = ?1", [e.id, *fa])?;
        }
        write_events(conn, "family_id", *fa, events)?;
        remap.extend(dropped_events(events, &fb_row.events));
        conn.execute(
            "UPDATE family SET kind = ?2 WHERE id = ?1",
            params![fa, kind],
        )?;
        // děti: nejdřív ty, které ve svazku ještě nejsou
        let next: i64 = conn.query_row(
            "SELECT coalesce(max(position) + 1, 0) FROM family_child WHERE family_id = ?1",
            [fa],
            |r| r.get(0),
        )?;
        let added = conn.execute(
            "INSERT OR IGNORE INTO family_child (family_id, person_id, relation, position, other_parent, other_relation)
             SELECT ?1, person_id, relation, position + ?3, other_parent, other_relation FROM family_child WHERE family_id = ?2",
            [*fa, *fb, next],
        )?;
        if added > 0 {
            crate::edit::reorder_children(conn, *fa)?;
        }
        for (table, col) in references(conn, "family")? {
            if table == "family_child" || table == "event" {
                continue;
            }
            conn.execute(
                &format!("UPDATE OR IGNORE \"{table}\" SET \"{col}\" = ?2 WHERE \"{col}\" = ?1"),
                [*fb, *fa],
            )?;
        }
        conn.execute("DELETE FROM family WHERE id = ?1", [fb])?;
    }
    restore_links(conn, &links, &remap)?;
    move_event_refs(conn, &remap)?;

    // ── rodiče ──
    let keep_birth = birth_family(data, keep).map(|f| f.id);
    if plan.take_parents
        && let Some(fid) = keep_birth
    {
        conn.execute(
            "DELETE FROM family_child WHERE family_id = ?1 AND person_id = ?2",
            [fid, keep],
        )?;
    }
    let child_links: Vec<(FamilyId, String)> = conn
        .prepare("SELECT family_id, relation FROM family_child WHERE person_id = ?1")?
        .query_map([remove], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (fam, relation) in child_links {
        let already: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM family_child WHERE family_id = ?1 AND person_id = ?2)",
            [fam, keep],
            |r| r.get(0),
        )?;
        let second_birth = relation == "birth" && keep_birth.is_some() && !plan.take_parents;
        if !already && !second_birth {
            conn.execute(
                "UPDATE family_child SET person_id = ?3 WHERE family_id = ?1 AND person_id = ?2",
                [fam, remove, keep],
            )?;
        }
    }

    crate::edit::reorder_after_birth(conn, keep, birth)?;

    // ── partnerství ──
    for col in ["partner1", "partner2"] {
        conn.execute(
            &format!("UPDATE family SET {col} = ?2 WHERE {col} = ?1"),
            [remove, keep],
        )?;
    }
    conn.execute(
        "UPDATE family_child SET other_parent = ?2 WHERE other_parent = ?1",
        [remove, keep],
    )?;
    conn.execute(
        "UPDATE family SET partner2 = NULL WHERE partner1 = ?1 AND partner2 = ?1",
        [keep],
    )?;

    // ── portrét, ID, fotky ──
    conn.execute(
        "UPDATE person SET portrait_media_id = ?2 WHERE id = ?1",
        params![keep, plan.portrait],
    )?;
    if let Some(ident) = &plan.ident {
        conn.execute("UPDATE person SET legacy_id = NULL WHERE id = ?1", [remove])?;
        conn.execute(
            "UPDATE person SET legacy_id = ?2 WHERE id = ?1",
            params![keep, ident],
        )?;
    }
    let next: i64 = conn.query_row(
        "SELECT coalesce(max(position) + 1, 0) FROM media_link WHERE person_id = ?1",
        [keep],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO media_link (media_id, person_id, position, face_x, face_y, face_w, face_h)
         SELECT media_id, ?2, position + ?3, face_x, face_y, face_w, face_h FROM media_link WHERE person_id = ?1",
        [remove, keep, next],
    )?;
    // obličej odstraněné osoby se převezme tam, kde ponechaná žádný označený nemá
    conn.execute(
        "UPDATE media_link AS k SET (face_x, face_y, face_w, face_h) =
             (SELECT r.face_x, r.face_y, r.face_w, r.face_h FROM media_link r
              WHERE r.media_id = k.media_id AND r.person_id = ?1)
         WHERE k.person_id = ?2 AND k.face_x IS NULL
           AND EXISTS (SELECT 1 FROM media_link r WHERE r.media_id = k.media_id
                       AND r.person_id = ?1 AND r.face_x IS NOT NULL)",
        [remove, keep],
    )?;

    // ── ostatní odkazy (kmotr, svědek, citace, další tabulky) ──
    let handled = [
        "person_name",
        "person_attribute",
        "note",
        "event",
        "media_link",
        "family",
        "family_child",
    ];
    for (table, col) in references(conn, "person")? {
        if handled.contains(&table.as_str()) {
            continue;
        }
        conn.execute(
            &format!("UPDATE OR IGNORE \"{table}\" SET \"{col}\" = ?2 WHERE \"{col}\" = ?1"),
            [remove, keep],
        )?;
    }
    dedupe_citations(conn, keep)?;
    crate::sources::searches::dedupe_searches(conn)?;
    update_views(conn, keep, remove)?;

    // dvojice „nejsou totožné“ se slučovanou osobou už nemají smysl
    let ignored = super::duplicates::ignored_pairs(conn)?;
    if ignored.iter().any(|(x, y)| *x == remove || *y == remove) {
        let rest: Vec<_> = ignored
            .into_iter()
            .filter(|(x, y)| *x != remove && *y != remove)
            .collect();
        conn.execute(
            "UPDATE meta SET value = ?1 WHERE key = 'duplicates_ignored'",
            [serde_json::to_string(&rest).unwrap_or_else(|_| "[]".into())],
        )?;
    }

    conn.execute("DELETE FROM person WHERE id = ?1", [remove])?;
    crate::edit::prune_families(conn)?;
    Ok(())
}

impl Store {
    /// Náhled sloučení osoby `remove` do osoby `keep`.
    pub fn person_merge_preview(
        &self,
        keep: PersonId,
        remove: PersonId,
    ) -> Result<PersonMergePreview, StoreError> {
        let data = read_tree(&self.conn)?;
        let plan = plan(&data, keep, remove, &MergeChoices::new())?;
        self.ensure_mergeable(keep, remove)?;
        Ok(PersonMergePreview {
            keep: side(self, &data, keep)?,
            remove: side(self, &data, remove)?,
            conflicts: plan.conflicts,
        })
    }

    /// Sloučí osobu `remove` do osoby `keep` jako jeden krok historie.
    pub fn merge_persons(
        &mut self,
        keep: PersonId,
        remove: PersonId,
        choices: &MergeChoices,
    ) -> Result<(), StoreError> {
        for id in [keep, remove] {
            if self.is_locked(id)? {
                let name = self.person_ref(id)?.map(|p| p.name).unwrap_or_default();
                return Err(StoreError::Invalid(crate::tr!("edit.locked", name = name)));
            }
        }
        let data = read_tree(&self.conn)?;
        let plan = plan(&data, keep, remove, choices)?;
        self.ensure_mergeable(keep, remove)?;
        let name = |id: PersonId| {
            data.persons
                .get(&id)
                .map(|p| p.display())
                .unwrap_or_default()
        };
        let label = tr!(
            "history.merge_persons",
            keep = name(keep),
            remove = name(remove)
        );
        self.edit(&label, |conn| apply(conn, &data, keep, remove, &plan))
    }

    /// Je osoba v rodokmenu? (Pro kontrolu výběru před sloučením.)
    pub fn person_exists(&self, id: PersonId) -> Result<bool, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT 1 FROM person WHERE id = ?1", [id], |_| Ok(()))
            .optional()?
            .is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EventData, Name, NameKind, PersonData, Sex};

    fn person(given: &str, birth: &str) -> PersonData {
        PersonData {
            sex: Some(Sex::Male),
            names: vec![Name {
                given: given.into(),
                surname: "Dvořák".into(),
                kind: NameKind::Primary,
                ..Default::default()
            }],
            events: vec![EventData {
                kind: "birth".into(),
                date: birth.into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn count(s: &Store, sql: &str) -> i64 {
        s.conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    /// Odkazy jinde v rodokmenu: kmotr u cizí události, citace u osoby a u narození,
    /// skupina, fotka, zobrazení a „nejsou totožné“.
    #[test]
    fn references_follow_the_kept_person() {
        let mut s = Store::in_memory().unwrap();
        let keep = s.create_person(&person("Jan", "1.1.1800")).unwrap();
        let remove = s.create_person(&person("Johann", "1.1.1800")).unwrap();
        let other = s.create_person(&person("Karel", "1830")).unwrap();
        let birth = |s: &Store, p: PersonId| -> i64 {
            s.conn
                .query_row(
                    "SELECT id FROM event WHERE person_id = ?1 AND kind = 'birth'",
                    [p],
                    |r| r.get(0),
                )
                .unwrap()
        };
        let (kb, rb, ob) = (birth(&s, keep), birth(&s, remove), birth(&s, other));
        s.conn
            .execute_batch(&format!(
                "INSERT INTO event_detail (event_id, kind, value, person_id)
                     VALUES ({ob}, 'godparents', 'Johann Dvořák', {remove});
                 INSERT INTO event_detail (event_id, kind, value, person_id)
                     VALUES ({rb}, 'godparents', 'Karel Dvořák', {other});
                 INSERT INTO source (id, title) VALUES (1, 'Matrika N 1790–1820');
                 INSERT INTO citation (source_id, person_id, page) VALUES (1, {keep}, 'fol. 3');
                 INSERT INTO citation (source_id, person_id, page) VALUES (1, {remove}, 'fol. 3');
                 INSERT INTO citation (source_id, person_id, page) VALUES (1, {remove}, 'fol. 9');
                 INSERT INTO citation (source_id, event_id, page) VALUES (1, {kb}, 'fol. 3');
                 INSERT INTO citation (source_id, event_id, page) VALUES (1, {rb}, 'fol. 3');
                 INSERT INTO citation (source_id, event_id, page) VALUES (1, {rb}, 'fol. 4');
                 INSERT INTO person_group (id, name) VALUES (1, 'Kováři');
                 INSERT INTO group_member (group_id, person_id) VALUES (1, {remove});
                 INSERT INTO tree_view (name, data) VALUES ('V', '{{\"boxes\":[{{\"person\":{remove},\"x\":1,\"y\":2}}]}}');"
            ))
            .unwrap();
        s.mark_not_duplicate(remove, other).unwrap();

        s.merge_persons(keep, remove, &MergeChoices::new()).unwrap();

        let q = |sql: &str| count(&s, sql);
        // kmotr u cizí události ukazuje na ponechanou osobu
        assert_eq!(
            q(&format!(
                "SELECT person_id FROM event_detail WHERE event_id = {ob}"
            )),
            keep
        );
        // kmotr u spojeného narození zůstal propojený
        assert_eq!(
            q(&format!(
                "SELECT count(*) FROM event_detail WHERE event_id = {kb} AND person_id = {other}"
            )),
            1
        );
        // citace osoby: fol. 3 jen jednou, fol. 9 přešla
        assert_eq!(
            q(&format!(
                "SELECT count(*) FROM citation WHERE person_id = {keep}"
            )),
            2
        );
        // citace narození: přešly na spojenou událost, bez dvojí fol. 3
        assert_eq!(
            q(&format!(
                "SELECT count(*) FROM citation WHERE event_id = {kb}"
            )),
            2
        );
        assert_eq!(q("SELECT count(*) FROM citation"), 4);
        assert_eq!(
            q(&format!(
                "SELECT count(*) FROM group_member WHERE person_id = {keep}"
            )),
            1
        );
        let view: String = s
            .conn
            .query_row("SELECT data FROM tree_view", [], |r| r.get(0))
            .unwrap();
        assert!(view.contains(&format!("\"person\":{keep}")), "{view}");
        assert!(
            super::super::duplicates::ignored_pairs(&s.conn)
                .unwrap()
                .is_empty()
        );

        // celé sloučení je jeden krok Zpět
        s.undo().unwrap();
        let q = |sql: &str| count(&s, sql);
        assert_eq!(q("SELECT count(*) FROM citation"), 6);
        assert_eq!(
            q(&format!(
                "SELECT person_id FROM event_detail WHERE event_id = {ob}"
            )),
            remove
        );
        assert_eq!(
            super::super::duplicates::ignored_pairs(&s.conn)
                .unwrap()
                .len(),
            1
        );
    }
}
