//! Zápis z pramene: jeden zápis může dokládat víc údajů (narození, křest, povolání otce).
//! V databázi je to sdílená citace u každého z nich (`citation.share_id`); tady se zjišťuje,
//! co všechno může zápis dokládat, a připojuje se k údajům nebo se od nich odpojuje.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::main_event::main_of;
use super::{Citation, RecordContent, read_citations, share_of, write_citations};
use crate::card::{EVENT_ORDER, PersonRef};
use crate::gedcom::uid::{self, UidKind};
use crate::model::{FamilyId, PersonId, Sex};
use crate::store::{Store, StoreError};

/// Údaj, který zápis dokládá: událost, nebo osoba obecně.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordTarget {
    pub event: Option<i64>,
    pub person: Option<PersonId>,
}

impl RecordTarget {
    /// Sloupec a číslo vlastníka citace, pokud údaj v rodokmenu je.
    fn owner(self, conn: &Connection) -> Result<Option<(&'static str, i64)>, StoreError> {
        let (column, table, id) = match (self.event, self.person) {
            (Some(e), _) => ("event_id", "event", e),
            (None, Some(p)) => ("person_id", "person", p),
            (None, None) => return Ok(None),
        };
        let exists: bool = conn.query_row(
            &format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE id = ?1)"),
            [id],
            |r| r.get(0),
        )?;
        Ok(exists.then_some((column, id)))
    }
}

/// Podmínka „citace u osoby obecně“ (u citace události je `person_id` prázdné).
fn general(column: &str) -> &'static str {
    if column == "person_id" {
        " AND event_id IS NULL"
    } else {
        ""
    }
}

/// Údaje osoby v okně zápisu („Zápis dokládá“).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordGroup {
    pub person: PersonRef,
    /// `self` (osoba, u které se zápis zadává), `father`, `mother`, `parent`, `other`.
    pub relation: String,
    /// Uzamčená osoba: údaje jen k prohlížení.
    pub locked: bool,
    pub items: Vec<RecordItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordItem {
    /// `None` = osoba obecně.
    pub event: Option<i64>,
    pub kind: Option<String>,
    pub date: String,
    pub place: String,
    /// Povolání, škola a podobně.
    pub description: String,
    /// Zápis u údaje už je.
    pub checked: bool,
    /// Hlavní událost zápisu: ta, o které zápis je.
    #[serde(default)]
    pub main: bool,
}

/// Připojí zápis (obsah citace `origin` ve sdílené skupině `share`) k dalším údajům.
/// Kde už je, nic se nezmění; stejnou samostatnou citaci jen přidá do skupiny.
pub(super) fn link(
    conn: &Connection,
    origin: i64,
    share: i64,
    targets: &[RecordTarget],
) -> Result<(), StoreError> {
    let content = RecordContent::read(conn, origin)?;
    for t in targets {
        let Some((column, id)) = t.owner(conn)? else {
            continue;
        };
        let extra = general(column);
        let mut same = None;
        let mut present = false;
        for c in read_citations(conn, column, id)? {
            if c.share == Some(share) {
                present = true;
            } else if c.share.is_none() && RecordContent::of(&c) == content {
                same = c.id;
            }
        }
        if present {
            continue;
        }
        if let Some(same) = same {
            conn.execute(
                "UPDATE citation SET share_id = ?2 WHERE id = ?1",
                params![same, share],
            )?;
            continue;
        }
        conn.execute(
            &format!(
                "INSERT INTO citation (source_id, {column}, position, share_id)
                 VALUES (?1, ?2, (SELECT coalesce(max(position) + 1, 0) FROM citation
                                  WHERE {column} = ?2{extra}), ?3)"
            ),
            params![content.source, id, share],
        )?;
        content.write(conn, conn.last_insert_rowid())?;
    }
    Ok(())
}

/// Citace `citation` a všechny ostatní, které jsou s ní jedním zápisem.
pub(super) fn same_record(conn: &Connection, citation: i64) -> Result<Vec<i64>, StoreError> {
    Ok(conn
        .prepare_cached(
            "SELECT id FROM citation
             WHERE id = ?1 OR share_id = (SELECT share_id FROM citation WHERE id = ?1) ORDER BY id",
        )?
        .query_map([citation], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

/// Zápis jako jedno číslo: první z citací, které ho tvoří.
pub(crate) fn first_of(conn: &Connection, citation: i64) -> Result<i64, StoreError> {
    Ok(same_record(conn, citation)?
        .first()
        .copied()
        .unwrap_or(citation))
}

/// Zápisy načteného souboru GEDCOM, které podle čísla (`_UID`) už rodokmen `this` má.
pub(super) fn known(
    this: &Connection,
    other: &Connection,
) -> Result<HashMap<i64, i64>, StoreError> {
    let mut out = HashMap::new();
    for (kind, column) in [(UidKind::SharedRecord, "share_id"), (UidKind::Record, "id")] {
        let mut find = this.prepare(&format!(
            "SELECT id FROM citation WHERE {column} = ?1 ORDER BY id LIMIT 1"
        ))?;
        for (theirs, ours) in uid::known(this, other, kind)? {
            if let Some(id) = find.query_row([ours], |r| r.get(0)).optional()? {
                out.insert(theirs, id);
            }
        }
    }
    Ok(out)
}

/// Udělá z citací jeden zápis. `own` už u údajů byly, `new` právě přibyly, `anchor` je zápis,
/// ke kterému mají patřit. Chybějící obsah se doplní; `own` s jiným zněním zůstane samostatná,
/// `new` převezme znění toho, co už tu je. Jiná kniha nebo strana se nespojí nikdy.
pub(crate) fn join(
    conn: &Connection,
    own: &[i64],
    new: &[i64],
    anchor: Option<i64>,
) -> Result<(), StoreError> {
    let content = |id: i64| RecordContent::read(conn, id);
    let fits = |a: &RecordContent, b: &RecordContent| {
        a.source == b.source && (a.page == b.page || a.page.is_empty() || b.page.is_empty())
    };
    // zápis podle čísla platí, jen když souhlasí i kniha a strana
    let first = own.first().or(new.first()).copied();
    let mut base = match (anchor, first) {
        (Some(a), Some(f)) if fits(&content(a)?, &content(f)?) => Some(a),
        _ => None,
    };
    if base.is_none() {
        let mut best = 0;
        for &id in if own.is_empty() { new } else { own } {
            let c = content(id)?;
            let size = 1
                + usize::from(!c.note.is_empty())
                + usize::from(!c.url.is_empty())
                + c.images.len();
            if size > best {
                (best, base) = (size, Some(id));
            }
        }
    }
    let Some(base) = base else {
        return Ok(());
    };
    let share = |id: i64| -> Result<Option<i64>, StoreError> {
        Ok(
            conn.query_row("SELECT share_id FROM citation WHERE id = ?1", [id], |r| {
                r.get(0)
            })?,
        )
    };
    let current = share(base)?;
    let mut whole = content(base)?;
    let mut members = Vec::new();
    for (&id, is_new) in own
        .iter()
        .map(|id| (id, false))
        .chain(new.iter().map(|id| (id, true)))
    {
        let c = content(id)?;
        let theirs = share(id)?;
        let clash = |a: &str, b: &str| !a.is_empty() && !b.is_empty() && a != b;
        if id == base || members.contains(&id) || !fits(&whole, &c) {
            continue;
        }
        if !is_new
            && (theirs.is_some() && theirs != current
                || clash(&whole.note, &c.note)
                || clash(&whole.url, &c.url))
        {
            continue;
        }
        for (to, from) in [
            (&mut whole.page, c.page),
            (&mut whole.note, c.note),
            (&mut whole.url, c.url),
        ] {
            if to.is_empty() {
                *to = from;
            }
        }
        for m in c.images {
            if !whole.images.contains(&m) {
                whole.images.push(m);
            }
        }
        for f in c.frames {
            if !whole.frames.iter().any(|x| x.media == f.media) {
                whole.frames.push(f);
            }
        }
        members.push(id);
    }
    if members.is_empty() {
        return Ok(());
    }
    let Some(joined) = share_of(conn, base)? else {
        return Ok(());
    };
    for id in members {
        if share(id)? != Some(joined) {
            conn.execute(
                "UPDATE citation SET share_id = ?2 WHERE id = ?1",
                params![id, joined],
            )?;
        }
    }
    for id in same_record(conn, base)? {
        if content(id)? != whole {
            whole.write(conn, id)?;
        }
    }
    Ok(())
}

/// Odpojí zápis od údajů.
pub(super) fn unlink(
    conn: &Connection,
    share: i64,
    targets: &[RecordTarget],
) -> Result<(), StoreError> {
    for t in targets {
        let Some((column, id)) = t.owner(conn)? else {
            continue;
        };
        conn.execute(
            &format!(
                "DELETE FROM citation WHERE share_id = ?1 AND {column} = ?2{}",
                general(column)
            ),
            params![share, id],
        )?;
    }
    Ok(())
}

impl Store {
    /// Co všechno může zápis dokládat: údaje osob `people` (nebo partnerů svazku), jejich
    /// rodičů, osob `others` a všech, u kterých už zápis (`citation` nebo skupina `share`) je.
    pub fn record_targets(
        &self,
        people: &[PersonId],
        family: Option<FamilyId>,
        others: &[PersonId],
        citation: Option<i64>,
        share: Option<i64>,
    ) -> Result<Vec<RecordGroup>, StoreError> {
        let mut own: Vec<PersonId> = Vec::new();
        if let Some(f) = family {
            let partners: Option<(Option<PersonId>, Option<PersonId>)> = self
                .conn
                .query_row(
                    "SELECT partner1, partner2 FROM family WHERE id = ?1",
                    [f],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let (a, b) = partners.unwrap_or_default();
            own.extend(a.into_iter().chain(b));
        }
        for &p in people {
            if !own.contains(&p) {
                own.push(p);
            }
        }
        // zápis vybraný z rodokmenu může být sám sdílený
        let share = match (share, citation) {
            (Some(s), _) => Some(s),
            (None, Some(c)) => self
                .conn
                .query_row("SELECT share_id FROM citation WHERE id = ?1", [c], |r| {
                    r.get::<_, Option<i64>>(0)
                })
                .optional()?
                .flatten(),
            (None, None) => None,
        };
        let mut found: Vec<(PersonId, &str)> = own.iter().map(|&p| (p, "self")).collect();
        let mut parents = self.conn.prepare_cached(
            "SELECT p.id, p.sex FROM family_child fc JOIN family f ON f.id = fc.family_id
             JOIN person p ON p.id IN (f.partner1, f.partner2)
             WHERE fc.person_id = ?1 ORDER BY p.id = f.partner2",
        )?;
        for &p in &own {
            let rows: Vec<(PersonId, String)> = parents
                .query_map([p], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?;
            for (id, sex) in rows {
                let relation = match Sex::from_code(&sex) {
                    Sex::Male => "father",
                    Sex::Female => "mother",
                    Sex::Unknown => "parent",
                };
                found.push((id, relation));
            }
        }
        found.extend(others.iter().map(|&p| (p, "other")));
        // u koho zápis už je; u svazku stačí jeden z partnerů
        let cited: Vec<(Option<PersonId>, Option<PersonId>)> = self
            .conn
            .prepare_cached(
                "SELECT coalesce(c.person_id, e.person_id, f.partner1), f.partner2
                 FROM citation c LEFT JOIN event e ON e.id = c.event_id
                 LEFT JOIN family f ON f.id = e.family_id
                 WHERE c.id = ?1 OR c.share_id = ?2 ORDER BY c.id",
            )?
            .query_map(params![citation, share], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for (a, b) in cited {
            let owners = || a.into_iter().chain(b);
            if !owners().any(|p| found.iter().any(|(f, _)| *f == p)) {
                found.extend(owners().take(1).map(|p| (p, "other")));
            }
        }
        let main = match share {
            Some(s) => main_of(&self.conn, s)?,
            None => citation,
        };
        let mut out: Vec<RecordGroup> = Vec::new();
        for (id, relation) in found {
            if out.iter().any(|g| g.person.id == id) {
                continue;
            }
            let Some(person) = self.person_ref(id)? else {
                continue;
            };
            let locked =
                self.conn
                    .query_row("SELECT locked FROM person WHERE id = ?1", [id], |r| {
                        r.get(0)
                    })?;
            out.push(RecordGroup {
                person,
                relation: relation.to_string(),
                locked,
                items: self.record_items(id, citation, share, main)?,
            });
        }
        // společnou událost svazku nabídne jen první z partnerů
        let mut seen = std::collections::HashSet::new();
        for g in &mut out {
            g.items.retain(|i| i.event.is_none_or(|e| seen.insert(e)));
        }
        Ok(out)
    }

    fn record_items(
        &self,
        person: PersonId,
        citation: Option<i64>,
        share: Option<i64>,
        main: Option<i64>,
    ) -> Result<Vec<RecordItem>, StoreError> {
        let mut stmt = self.conn.prepare_cached(&format!(
            "SELECT e.id, e.kind, coalesce(e.date_text, ''), coalesce(p.name, ''),
                    coalesce(e.description, ''),
                    EXISTS (SELECT 1 FROM citation c WHERE c.event_id = e.id
                            AND (c.id = ?2 OR c.share_id = ?3)),
                    EXISTS (SELECT 1 FROM citation c WHERE c.event_id = e.id AND c.id = ?4)
             FROM event e LEFT JOIN place p ON p.id = e.place_id
             WHERE e.person_id = ?1 OR e.family_id IN (
                 SELECT id FROM family WHERE partner1 = ?1 OR partner2 = ?1)
             ORDER BY {EVENT_ORDER}, e.sort_key IS NULL, e.sort_key, e.position, e.id"
        ))?;
        let mut items: Vec<RecordItem> = stmt
            .query_map(params![person, citation, share, main], |r| {
                Ok(RecordItem {
                    event: Some(r.get(0)?),
                    kind: Some(r.get(1)?),
                    date: r.get(2)?,
                    place: r.get(3)?,
                    description: r.get(4)?,
                    checked: r.get(5)?,
                    main: r.get(6)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        let checked = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM citation WHERE person_id = ?1 AND event_id IS NULL
                            AND (id = ?2 OR share_id = ?3))",
            params![person, citation, share],
            |r| r.get(0),
        )?;
        items.push(RecordItem {
            event: None,
            kind: None,
            date: String::new(),
            place: String::new(),
            description: String::new(),
            checked,
            main: false,
        });
        Ok(items)
    }

    /// Uloží zápis zadaný mimo kartu osoby (Prameny, Fotky a soubory). Nový zápis se připojí
    /// k údajům `record.link`; u uloženého se změní obsah všude, kde je, a připojí se nebo
    /// odpojí údaje `link` a `unlink`.
    pub fn save_record(&mut self, record: &Citation) -> Result<(), StoreError> {
        let mut names: Vec<String> = Vec::new();
        for t in record.link.iter().chain(&record.unlink) {
            let people = match (t.event, t.person) {
                (Some(e), _) => super::event_people(self, e)?,
                (None, Some(p)) => self.person_ref(p)?.into_iter().collect(),
                (None, None) => Vec::new(),
            };
            for p in people {
                if !names.contains(&p.name) {
                    names.push(p.name);
                }
            }
        }
        if names.is_empty() {
            let title = self
                .conn
                .query_row(
                    "SELECT title FROM source WHERE id = ?1",
                    [record.source],
                    |r| r.get(0),
                )
                .optional()?;
            names.extend(title);
        }
        let label = tr!("history.record_save", name = names.join(", "));
        self.edit(&label, |c| {
            let owner: Option<(Option<i64>, Option<i64>)> = match record.id {
                Some(id) => c
                    .query_row(
                        "SELECT event_id, person_id FROM citation WHERE id = ?1",
                        [id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?,
                None => None,
            };
            let mut record = record.clone();
            let (column, id) = match owner {
                Some((Some(e), _)) => ("event_id", e),
                Some((None, Some(p))) => ("person_id", p),
                _ => {
                    record.id = None;
                    let mut first = None;
                    for t in &record.link {
                        first = first.or(t.owner(c)?);
                    }
                    first.ok_or_else(|| StoreError::Invalid(tr!("sources.no_event")))?
                }
            };
            let mut list = read_citations(c, column, id)?;
            let joined = match record.share_with {
                Some(with) => share_of(c, with)?,
                None => record.share,
            };
            // zápis už u údaje může být (vybraný z rodokmenu)
            let at = list.iter().position(|x| {
                (record.id.is_some() && x.id == record.id)
                    || (joined.is_some() && x.share == joined)
            });
            match at {
                Some(i) => {
                    record.id = list[i].id;
                    list[i] = record;
                }
                None => list.push(record),
            }
            write_citations(c, column, id, &list)
        })
    }
}
