//! Úpravy rodokmenu s historií Zpět/Znovu.
//!
//! Každá úprava proběhne jako jeden celek (savepoint) a SQLite session z ní
//! zaznamená sadu změn. Zpět použije obrácenou sadu, Znovu původní. Rodokmen
//! uložený v souboru se tím průběžně ukládá; historie platí jen do zavření.

use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::session::{ConflictAction, ConflictType, Session, invert_strm};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::card::{CardNote, EventDetail};
use crate::date::GenDate;
use crate::loops;
use crate::model::{ChildRelation, FamilyId, Name, PersonId, Sex, UnionKind};
use crate::numbers::{NEW_EVENT, NEW_PERSON};
use crate::relation;
use crate::store::{Store, StoreError, insert_names};

/// Kolik kroků zpět si program pamatuje.
const HISTORY_LIMIT: usize = 500;

#[derive(Default)]
pub(crate) struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
}

struct Step {
    label: String,
    /// Čas úpravy (UTC, ISO 8601).
    at: String,
    changes: Vec<u8>,
    /// Záznam v deníku změn uloženém v souboru.
    logged: Option<crate::changelog::Logged>,
}

/// Krok v historii úprav.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub label: String,
    pub at: String,
    /// Číslo záznamu v deníku změn.
    #[serde(default)]
    pub id: Option<i64>,
    /// Osoba, které se úprava týkala, pokud v rodokmenu je.
    #[serde(default)]
    pub person: Option<PersonId>,
    /// Co se změnilo.
    #[serde(default)]
    pub detail: Option<crate::changelog::ChangeDetail>,
}

/// Celá historie úprav: provedené kroky od nejstaršího, vrácené od nejbližšího.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryList {
    pub done: Vec<HistoryEntry>,
    pub undone: Vec<HistoryEntry>,
    /// Dřívější změny z deníku v souboru (už nejdou vrátit), od nejnovější.
    #[serde(default)]
    pub earlier: Vec<crate::changelog::LogEntry>,
}

/// Jméno z formuláře pro popis kroku v historii.
fn data_name(data: &PersonData) -> String {
    crate::model::Name::display(&data.names)
}

pub(crate) fn with_name(label: &str, name: &str) -> String {
    if name.is_empty() {
        label.to_string()
    } else {
        format!("{label} {name}")
    }
}

/// Stav historie pro tlačítka Zpět a Znovu (popisy kroků).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryState {
    pub undo: Option<String>,
    pub redo: Option<String>,
}

/// Údaje osoby z formuláře úprav.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PersonData {
    pub sex: Option<Sex>,
    pub living: bool,
    pub locked: bool,
    pub names: Vec<Name>,
    pub events: Vec<EventData>,
    pub attributes: Vec<AttributeData>,
    pub notes: Vec<CardNote>,
    /// Skupiny, do kterých osoba patří; `None` je ponechá beze změny.
    #[serde(default)]
    pub groups: Option<Vec<i64>>,
    /// Změna portrétu (chybí-li, portrét zůstává).
    #[serde(default)]
    pub portrait: Option<crate::media::PortraitChange>,
    /// Prameny k osobě obecně; `None` je ponechá beze změny.
    #[serde(default)]
    pub citations: Option<Vec<crate::sources::Citation>>,
    /// „Kde už jsem hledal“; `None` ponechá beze změny.
    #[serde(default)]
    pub searches: Option<Vec<crate::sources::SourceSearch>>,
}

/// Událost z formuláře. `id` je `None` u nové události.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EventData {
    pub id: Option<i64>,
    pub kind: String,
    pub date: String,
    pub place: String,
    pub description: String,
    pub details: Vec<EventDetail>,
    /// Hlavní položka svého druhu (např. hlavní bydliště). Není-li u druhu
    /// označena žádná, je hlavní první v pořadí.
    #[serde(default)]
    pub primary: bool,
    /// Údaj čeká na ověření v prameni.
    #[serde(default)]
    pub unverified: bool,
    /// Co a proč ověřit („datum je jen podle tety“); jen u události k ověření.
    #[serde(default)]
    pub verify_note: String,
    /// Prameny události; `None` ponechá dosavadní beze změny.
    #[serde(default)]
    pub citations: Option<Vec<crate::sources::Citation>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AttributeData {
    pub kind: String,
    pub value: String,
}

/// Vztah nově připojované osoby k osobě, ze které se přidává.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relative {
    Parent,
    /// Rodič do dané rodiny rodičů (osoba jich může mít víc, třeba vlastní a adoptivní).
    ParentIn {
        family: FamilyId,
    },
    /// První z dalších rodičů: vznikne nová rodina. Má-li osoba vlastní rodiče, je
    /// adoptivní, jinak vlastní.
    OtherParents,
    Partner,
    /// Dítě v dané rodině; bez rodiny vznikne rodina jen s touto osobou.
    Child {
        family: Option<FamilyId>,
    },
    Sibling,
    /// Nevlastní sourozenec: společný jen tento rodič.
    HalfSibling {
        parent: PersonId,
    },
}

/// Koho připojit: existující osobu, nebo novou.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
// hodnota žije jen po dobu jednoho příkazu, velikost nevadí
#[allow(clippy::large_enum_variant)]
pub enum RelativeSource {
    Existing(PersonId),
    New(PersonData),
}

pub(crate) fn err(msg: String) -> StoreError {
    StoreError::Invalid(msg)
}

/// Aktuální čas UTC ve tvaru ISO 8601 (bez knihovny pro datum a čas).
pub(crate) fn now_iso() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Převod počtu dnů na kalendářní datum (algoritmus H. Hinnanta).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

pub(crate) fn place_id(conn: &Connection, name: &str) -> Result<Option<i64>, StoreError> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(None);
    }
    if let Some(id) = conn
        .query_row("SELECT id FROM place WHERE name = ?1", [name], |r| r.get(0))
        .optional()?
    {
        return Ok(Some(id));
    }
    conn.execute("INSERT INTO place (name) VALUES (?1)", [name])?;
    Ok(Some(conn.last_insert_rowid()))
}

/// Nahradí události osoby nebo rodiny (`owner` je `person_id` nebo `family_id`).
pub(crate) fn write_events(
    conn: &Connection,
    owner: &str,
    owner_id: i64,
    events: &[EventData],
) -> Result<(), StoreError> {
    let mut stmt = conn.prepare(&format!("SELECT id FROM event WHERE {owner} = ?1"))?;
    let existing: Vec<i64> = stmt
        .query_map([owner_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let kept: Vec<i64> = events
        .iter()
        .filter_map(|e| e.id)
        .filter(|id| existing.contains(id))
        .collect();
    for id in existing.iter().filter(|id| !kept.contains(id)) {
        conn.execute("DELETE FROM event WHERE id = ?1", [id])?;
    }
    let mut seen_kinds: Vec<&str> = Vec::new();
    // druhy, u kterých uživatel výslovně označil hlavní položku
    let marked: Vec<&str> = events
        .iter()
        .filter(|e| e.primary && !is_blank(e))
        .map(|e| e.kind.trim())
        .collect();
    for (position, e) in events.iter().enumerate() {
        let kind = e.kind.trim();
        if kind.is_empty() {
            continue;
        }
        if is_blank(e) {
            if let Some(id) = e.id.filter(|id| kept.contains(id)) {
                conn.execute("DELETE FROM event WHERE id = ?1", [id])?;
            }
            continue;
        }
        let primary = if marked.contains(&kind) {
            e.primary && !seen_kinds.contains(&kind)
        } else {
            !seen_kinds.contains(&kind)
        };
        if primary {
            seen_kinds.push(kind);
        }
        let position = position as i64;
        let date = GenDate::parse_legacy(&e.date);
        let json = date
            .as_ref()
            .map(|d| serde_json::to_string(d).expect("datum jde serializovat"));
        let sort_key = date.as_ref().and_then(GenDate::sort_key);
        let place = place_id(conn, &e.place)?;
        // ověřený údaj už poznámku k ověření nemá
        let verify_note = if e.unverified {
            e.verify_note.trim()
        } else {
            ""
        };
        let id = match e.id.filter(|id| kept.contains(id)) {
            Some(id) => {
                conn.execute(
                    "UPDATE event SET kind = ?2, date_text = ?3, date_json = ?4, sort_key = ?5,
                        place_id = ?6, description = ?7, is_primary = ?8, position = ?9, unverified = ?10,
                        verify_note = ?11 WHERE id = ?1",
                    params![
                        id,
                        kind,
                        e.date.trim(),
                        json,
                        sort_key,
                        place,
                        e.description.trim(),
                        primary,
                        position,
                        e.unverified,
                        verify_note
                    ],
                )?;
                conn.execute("DELETE FROM event_detail WHERE event_id = ?1", [id])?;
                id
            }
            None => {
                conn.execute(
                    &format!(
                        "INSERT INTO event (id, kind, {owner}, date_text, date_json, sort_key, place_id, description, is_primary, position, unverified, verify_note)
                         VALUES ({NEW_EVENT}, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)"
                    ),
                    params![
                        kind,
                        owner_id,
                        e.date.trim(),
                        json,
                        sort_key,
                        place,
                        e.description.trim(),
                        primary,
                        position,
                        e.unverified,
                        verify_note
                    ],
                )?;
                conn.last_insert_rowid()
            }
        };
        for d in e.details.iter().filter(|d| !d.value.trim().is_empty()) {
            // propojená osoba musí existovat (mohla být mezitím smazána)
            let person = match d.person {
                Some(p) => conn
                    .query_row("SELECT id FROM person WHERE id = ?1", [p], |r| {
                        r.get::<_, i64>(0)
                    })
                    .optional()?,
                None => None,
            };
            conn.execute(
                "INSERT INTO event_detail (event_id, kind, value, person_id) VALUES (?1, ?2, ?3, ?4)",
                params![id, d.kind, d.value.trim(), person],
            )?;
        }
        if let Some(citations) = &e.citations {
            crate::sources::write_citations(conn, "event_id", id, citations)?;
        }
    }
    Ok(())
}

/// Událost bez jakéhokoli údaje se neukládá.
fn is_blank(e: &EventData) -> bool {
    e.date.trim().is_empty()
        && e.place.trim().is_empty()
        && e.description.trim().is_empty()
        && (!e.unverified || e.verify_note.trim().is_empty())
        && e.details.iter().all(|d| d.value.trim().is_empty())
        && e.citations.as_ref().is_none_or(|c| c.is_empty())
}

pub(crate) fn write_person(
    conn: &Connection,
    id: PersonId,
    data: &PersonData,
) -> Result<(), StoreError> {
    // Osoba s vyplněným úmrtím nebo pohřbem nežije, i kdyby bylo zaškrtnuté „žijící“.
    let dead = data
        .events
        .iter()
        .any(|e| matches!(e.kind.as_str(), "death" | "burial") && !is_blank(e));
    conn.execute(
        "UPDATE person SET sex = ?2, living = ?3, locked = ?4, changed_at = ?5 WHERE id = ?1",
        params![
            id,
            data.sex.unwrap_or(Sex::Unknown).code(),
            data.living && !dead,
            data.locked,
            now_iso()
        ],
    )?;
    conn.execute("DELETE FROM person_name WHERE person_id = ?1", [id])?;
    let names: Vec<Name> = data
        .names
        .iter()
        .filter(|n| {
            !(n.given.trim().is_empty()
                && n.surname.trim().is_empty()
                && n.prefix_title.trim().is_empty()
                && n.suffix_title.trim().is_empty())
        })
        .map(|n| Name {
            given: n.given.trim().to_string(),
            surname: n.surname.trim().to_string(),
            prefix_title: n.prefix_title.trim().to_string(),
            suffix_title: n.suffix_title.trim().to_string(),
            kind: n.kind,
        })
        .collect();
    insert_names(conn, id, &names)?;

    conn.execute("DELETE FROM person_attribute WHERE person_id = ?1", [id])?;
    for (pos, a) in data.attributes.iter().enumerate() {
        if !a.kind.trim().is_empty() && !a.value.trim().is_empty() {
            conn.execute(
                "INSERT INTO person_attribute (person_id, kind, position, value) VALUES (?1, ?2, ?3, ?4)",
                params![id, a.kind.trim(), pos as i64, a.value.trim()],
            )?;
        }
    }
    conn.execute("DELETE FROM note WHERE person_id = ?1", [id])?;
    for n in data.notes.iter().filter(|n| !n.text.trim().is_empty()) {
        conn.execute(
            "INSERT INTO note (person_id, kind, text) VALUES (?1, ?2, ?3)",
            params![id, n.kind, n.text.trim_end()],
        )?;
    }
    let birth = birth_key(conn, id)?;
    write_events(conn, "person_id", id, &data.events)?;
    reorder_after_birth(conn, id, birth)?;
    if let Some(groups) = &data.groups {
        crate::search::groups::set_person_groups(conn, id, groups)?;
    }
    if let Some(change) = &data.portrait {
        crate::media::apply_portrait(conn, id, change)?;
    }
    if let Some(citations) = &data.citations {
        crate::sources::write_citations(conn, "person_id", id, citations)?;
    }
    if let Some(searches) = &data.searches {
        crate::sources::searches::write_searches(conn, id, searches)?;
    }
    prune_places(conn)
}

pub(crate) fn insert_person(conn: &Connection, data: &PersonData) -> Result<PersonId, StoreError> {
    let now = now_iso();
    conn.execute(
        &format!("INSERT INTO person (id, sex, living, created_at, changed_at) VALUES ({NEW_PERSON}, 'U', 1, ?1, ?1)"),
        [&now],
    )?;
    let id = conn.last_insert_rowid();
    // Nový identifikátor: číslo osoby, nebo první volné číslo, pokud ho už
    // jako identifikátor používá jiná (převedená) osoba.
    conn.execute(
        "UPDATE person SET legacy_id = CASE
             WHEN NOT EXISTS (SELECT 1 FROM person WHERE trim(legacy_id) = CAST(?1 AS TEXT))
               THEN CAST(?1 AS TEXT)
             ELSE CAST((SELECT max(max(CAST(legacy_id AS INTEGER)), max(id)) + 1 FROM person) AS TEXT)
           END
         WHERE id = ?1",
        [id],
    )?;
    write_person(conn, id, data)?;
    Ok(id)
}

pub(crate) fn prune_places(conn: &Connection) -> Result<(), StoreError> {
    conn.execute(
        "DELETE FROM place WHERE id NOT IN (SELECT place_id FROM event WHERE place_id IS NOT NULL)
           AND id NOT IN (SELECT parent FROM place WHERE parent IS NOT NULL)
           -- místo s doplněnými údaji (Správa míst) zůstává, i když už není u události
           AND kind IS NULL AND lat IS NULL AND coalesce(note, '') = ''
           AND id NOT IN (SELECT place_id FROM place_name)",
        [],
    )?;
    Ok(())
}

/// Odstraní rodiny, které už nic nespojují (nejvýš jeden partner a žádné děti).
/// Kdo dostal vlastního otce, už nemá „otec neznámý“.
pub(crate) fn clear_known_fathers(conn: &Connection) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE person SET father_unknown = 0 WHERE father_unknown = 1 AND EXISTS (
           SELECT 1 FROM family_child fc JOIN family f ON f.id = fc.family_id
             JOIN person p ON p.id IN (f.partner1, f.partner2)
           WHERE fc.person_id = person.id AND p.sex = 'M'
             AND CASE WHEN fc.other_parent = p.id THEN fc.other_relation ELSE fc.relation END = 'birth')",
        [],
    )?;
    Ok(())
}

pub(crate) fn prune_families(conn: &Connection) -> Result<(), StoreError> {
    clear_known_fathers(conn)?;
    // Svazek s neznámým partnerem, který má události (sňatek z Ancestry 1 nebo
    // GEDCOM), zůstane: nesmí zmizet při úpravě jiné osoby.
    conn.execute(
        "DELETE FROM family WHERE (partner1 IS NULL OR partner2 IS NULL)
           AND NOT EXISTS (SELECT 1 FROM family_child WHERE family_id = family.id)
           AND NOT ((partner1 IS NOT NULL OR partner2 IS NOT NULL)
                    AND EXISTS (SELECT 1 FROM event WHERE family_id = family.id))",
        [],
    )?;
    prune_places(conn)
}

/// Bezdětné svazky osoby, která z nich odchází (smazání, odpojení partnera),
/// zaniknou i s událostmi; `family` omezí úklid na jeden svazek.
pub(crate) fn drop_childless_unions(
    conn: &Connection,
    person: PersonId,
    family: Option<FamilyId>,
) -> Result<(), StoreError> {
    conn.execute(
        "DELETE FROM family WHERE (partner1 = ?1 OR partner2 = ?1) AND (?2 IS NULL OR id = ?2)
           AND NOT EXISTS (SELECT 1 FROM family_child WHERE family_id = family.id)",
        params![person, family],
    )?;
    Ok(())
}

fn leave_union(conn: &Connection, family: FamilyId, person: PersonId) -> Result<(), StoreError> {
    for column in ["partner1", "partner2"] {
        conn.execute(
            &format!("UPDATE family SET {column} = NULL WHERE id = ?1 AND {column} = ?2"),
            [family, person],
        )?;
    }
    prune_families(conn)
}

/// Odebere dítěti jednoho rodiče, sourozencům ne. Vrátí rodinu, ve které dítě zůstalo.
pub(crate) fn unlink_parent(
    conn: &Connection,
    child: PersonId,
    family: FamilyId,
    parent: PersonId,
) -> Result<FamilyId, StoreError> {
    let own = detach_child(conn, family, child)?;
    leave_union(conn, own, parent)?;
    Ok(own)
}

/// Odebere osobu ze svazku; děti zůstanou druhému partnerovi.
pub(crate) fn unlink_partner(
    conn: &Connection,
    family: FamilyId,
    person: PersonId,
) -> Result<(), StoreError> {
    drop_childless_unions(conn, person, Some(family))?;
    leave_union(conn, family, person)
}

fn sex_of(conn: &Connection, id: PersonId) -> Result<Sex, StoreError> {
    let code: Option<String> = conn
        .query_row("SELECT sex FROM person WHERE id = ?1", [id], |r| r.get(0))
        .optional()?;
    code.map(|c| Sex::from_code(&c))
        .ok_or_else(|| err(tr!("edit.no_person")))
}

fn next_union_position(conn: &Connection, person: PersonId) -> Result<i64, StoreError> {
    Ok(conn.query_row(
        "SELECT coalesce(max(CASE WHEN partner1 = ?1 THEN position1 ELSE position2 END) + 1, 0)
         FROM family WHERE partner1 = ?1 OR partner2 = ?1",
        [person],
        |r| r.get(0),
    )?)
}

/// Nová rodina. Muž je partner1, žena partner2 (u stejného pohlaví v zadaném pořadí).
pub(crate) fn create_family(
    conn: &Connection,
    a: Option<PersonId>,
    b: Option<PersonId>,
    kind: UnionKind,
) -> Result<FamilyId, StoreError> {
    let (mut p1, mut p2) = (a, b);
    let female_first = match (a, b) {
        (Some(a), Some(b)) => sex_of(conn, a)? == Sex::Female && sex_of(conn, b)? != Sex::Female,
        (Some(a), None) => sex_of(conn, a)? == Sex::Female,
        _ => false,
    };
    if female_first {
        std::mem::swap(&mut p1, &mut p2);
    }
    let pos1 = p1.map(|p| next_union_position(conn, p)).transpose()?;
    let pos2 = p2.map(|p| next_union_position(conn, p)).transpose()?;
    conn.execute(
        "INSERT INTO family (kind, partner1, partner2, position1, position2) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![kind.code(), p1, p2, pos1.unwrap_or(0), pos2.unwrap_or(0)],
    )?;
    Ok(conn.last_insert_rowid())
}

fn partners(conn: &Connection, family: FamilyId) -> Result<(Option<i64>, Option<i64>), StoreError> {
    conn.query_row(
        "SELECT partner1, partner2 FROM family WHERE id = ?1",
        [family],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()?
    .ok_or_else(|| err(tr!("edit.no_family")))
}

pub(crate) fn find_union(
    conn: &Connection,
    a: PersonId,
    b: PersonId,
) -> Result<Option<FamilyId>, StoreError> {
    Ok(conn
        .query_row(
            "SELECT id FROM family WHERE (partner1 = ?1 AND partner2 = ?2) OR (partner1 = ?2 AND partner2 = ?1)
             ORDER BY id LIMIT 1",
            [a, b],
            |r| r.get(0),
        )
        .optional()?)
}

/// Rodina vlastních rodičů osoby (ne adoptivní, nevlastní ani pěstounská).
fn own_family(conn: &Connection, child: PersonId) -> Result<Option<FamilyId>, StoreError> {
    Ok(conn
        .query_row(
            "SELECT family_id FROM family_child WHERE person_id = ?1 AND relation = 'birth'
             ORDER BY family_id LIMIT 1",
            [child],
            |r| r.get(0),
        )
        .optional()?)
}

/// Rodina, ze které se připojované dítě přeřadí k rodiči `parent`: rodina vlastních rodičů,
/// nebo ta, ve které už `parent` rodičem je. Jen adoptivní rodiče dítěti zůstanou.
fn family_to_leave(
    conn: &Connection,
    child: PersonId,
    parent: PersonId,
) -> Result<Option<FamilyId>, StoreError> {
    if let Some(own) = own_family(conn, child)? {
        return Ok(Some(own));
    }
    Ok(conn
        .query_row(
            "SELECT fc.family_id FROM family_child fc JOIN family f ON f.id = fc.family_id
             WHERE fc.person_id = ?1 AND (f.partner1 = ?2 OR f.partner2 = ?2)
             ORDER BY fc.family_id LIMIT 1",
            [child, parent],
            |r| r.get(0),
        )
        .optional()?)
}

/// Rodina, ve které je osoba dítětem; přednost má rodina vlastních rodičů.
fn birth_family(conn: &Connection, child: PersonId) -> Result<Option<FamilyId>, StoreError> {
    Ok(conn
        .query_row(
            "SELECT family_id FROM family_child WHERE person_id = ?1
             ORDER BY relation <> 'birth', family_id LIMIT 1",
            [child],
            |r| r.get(0),
        )
        .optional()?)
}

pub(crate) fn add_child(
    conn: &Connection,
    family: FamilyId,
    child: PersonId,
    relation: ChildRelation,
) -> Result<(), StoreError> {
    let (p1, p2) = partners(conn, family)?;
    if p1 == Some(child) || p2 == Some(child) {
        return Err(err(tr!("edit.own_child")));
    }
    conn.execute(
        "INSERT OR IGNORE INTO family_child (family_id, person_id, relation, position)
         VALUES (?1, ?2, ?3, (SELECT coalesce(max(position) + 1, 0) FROM family_child WHERE family_id = ?1))",
        params![family, child, relation.code()],
    )?;
    reorder_children(conn, family)
}

/// Seřadí děti v rodině podle data narození (děti bez data zůstanou na konci).
pub(crate) fn reorder_children(conn: &Connection, family: FamilyId) -> Result<(), StoreError> {
    let mut stmt = conn.prepare(
        "SELECT fc.person_id FROM family_child fc
         WHERE fc.family_id = ?1
         ORDER BY coalesce((SELECT min(sort_key) FROM event e WHERE e.person_id = fc.person_id AND e.kind = 'birth'), 99999999),
                  fc.position, fc.person_id",
    )?;
    let ids: Vec<PersonId> = stmt
        .query_map([family], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for (pos, id) in ids.iter().enumerate() {
        conn.execute(
            "UPDATE family_child SET position = ?3 WHERE family_id = ?1 AND person_id = ?2 AND position <> ?3",
            params![family, id, pos as i64],
        )?;
    }
    Ok(())
}

/// Datum narození, podle kterého se osoba řadí mezi sourozence.
pub(crate) fn birth_key(conn: &Connection, person: PersonId) -> Result<Option<i64>, StoreError> {
    Ok(conn.query_row(
        "SELECT min(sort_key) FROM event WHERE person_id = ?1 AND kind = 'birth'",
        [person],
        |r| r.get(0),
    )?)
}

/// Změnilo-li se datum narození (`before` je `birth_key` před úpravou), zařadí osobu znovu
/// mezi sourozence. Jiné úpravy pořadí dětí nemění.
pub(crate) fn reorder_after_birth(
    conn: &Connection,
    person: PersonId,
    before: Option<i64>,
) -> Result<(), StoreError> {
    if birth_key(conn, person)? == before {
        return Ok(());
    }
    let families: Vec<FamilyId> = conn
        .prepare("SELECT family_id FROM family_child WHERE person_id = ?1")?
        .query_map([person], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for family in families {
        reorder_children(conn, family)?;
    }
    Ok(())
}

/// Rodina, ve které je osoba jediným rodičem; když žádná není, vznikne.
pub(crate) fn single_parent_family(
    conn: &Connection,
    person: PersonId,
) -> Result<FamilyId, StoreError> {
    let found: Option<FamilyId> = conn
        .query_row(
            "SELECT id FROM family WHERE (partner1 = ?1 AND partner2 IS NULL)
                OR (partner2 = ?1 AND partner1 IS NULL) ORDER BY id LIMIT 1",
            [person],
            |r| r.get(0),
        )
        .optional()?;
    match found {
        Some(f) => Ok(f),
        None => create_family(conn, Some(person), None, UnionKind::Partners),
    }
}

/// Rodič z rodiny `family`, který zůstane, když se dítě přeřadí k osobě `parent`:
/// ten opačného pohlaví (u neznámého pohlaví žádný).
fn other_parent(
    conn: &Connection,
    family: FamilyId,
    parent: PersonId,
) -> Result<Option<PersonId>, StoreError> {
    let sex = sex_of(conn, parent)?;
    if sex == Sex::Unknown {
        return Ok(None);
    }
    let (p1, p2) = partners(conn, family)?;
    for p in [p1, p2].into_iter().flatten() {
        if p != parent && sex_of(conn, p)? != sex {
            return Ok(Some(p));
        }
    }
    Ok(None)
}

/// Oddělí dítě od sourozenců: dostane vlastní rodinu se stejnými rodiči (bez událostí
/// svazku, ty zůstanou původní rodině). Změna rodičů pak platí jen pro něj.
/// Nemá-li rodina jiné děti, vrátí ji beze změny.
fn detach_child(
    conn: &Connection,
    family: FamilyId,
    child: PersonId,
) -> Result<FamilyId, StoreError> {
    let others: i64 = conn.query_row(
        "SELECT count(*) FROM family_child WHERE family_id = ?1 AND person_id <> ?2",
        [family, child],
        |r| r.get(0),
    )?;
    if others == 0 {
        return Ok(family);
    }
    let (kind, p1, p2): (String, Option<PersonId>, Option<PersonId>) = conn.query_row(
        "SELECT kind, partner1, partner2 FROM family WHERE id = ?1",
        [family],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let pos1 = p1.map(|p| next_union_position(conn, p)).transpose()?;
    let pos2 = p2.map(|p| next_union_position(conn, p)).transpose()?;
    conn.execute(
        "INSERT INTO family (kind, partner1, partner2, position1, position2) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![kind, p1, p2, pos1.unwrap_or(0), pos2.unwrap_or(0)],
    )?;
    let new = conn.last_insert_rowid();
    relink_child(conn, family, new, child)?;
    reorder_children(conn, family)?;
    Ok(new)
}

/// Přepíše dítě z rodiny do rodiny i se vztahem k rodičům (na konec, pořadí se doplní).
fn relink_child(
    conn: &Connection,
    from: FamilyId,
    to: FamilyId,
    child: PersonId,
) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE OR IGNORE family_child SET family_id = ?2, position = 9999
         WHERE family_id = ?1 AND person_id = ?3",
        [from, to, child],
    )?;
    conn.execute(
        "DELETE FROM family_child WHERE family_id = ?1 AND person_id = ?2",
        [from, child],
    )?;
    Ok(())
}

/// Doplní k právě určenému vlastnímu rodiči druhého vlastního rodiče, který je zatím
/// zapsaný jen v jiné rodině (vedle otčíma), aby předci vedli přes oba.
fn join_own_parents(
    conn: &Connection,
    child: PersonId,
    family: FamilyId,
    parent: PersonId,
) -> Result<(), StoreError> {
    let all = relation::links(conn, child)?;
    if all
        .iter()
        .any(|l| l.family == family && l.partners().count() > 1)
    {
        return Ok(());
    }
    let sex = sex_of(conn, parent)?;
    for l in all.iter().filter(|l| l.family != family) {
        for p in l.partners().filter(|&p| p != parent && l.is_own(p)) {
            let other = sex_of(conn, p)?;
            if sex != Sex::Unknown && other != Sex::Unknown && other != sex {
                return add_parent_to(conn, family, child, p);
            }
        }
    }
    Ok(())
}

/// Vlastní rodiče dítěte jsou jen v jedné rodině: v té, kde jich je víc, při shodě v té
/// s rodičem `parent`. Ostatní rodiny ztratí přednost, vlastní rodič v nich vlastním zůstane.
fn settle_own_family(
    conn: &Connection,
    child: PersonId,
    parent: PersonId,
) -> Result<(), StoreError> {
    let all = relation::links(conn, child)?;
    let Some(best) = all
        .iter()
        .filter(|l| l.own_count() > 0)
        .max_by_key(|l| (l.own_count(), l.partners().any(|p| p == parent)))
    else {
        return Ok(());
    };
    best.save(conn, child, true)?;
    for l in all.iter().filter(|l| l.family != best.family) {
        if l.own_count() > 0 && l.partners().all(|p| best.partners().any(|b| b == p)) {
            // tatáž rodina jen s jedním z rodičů už nic neříká
            conn.execute(
                "DELETE FROM family_child WHERE family_id = ?1 AND person_id = ?2",
                [l.family, child],
            )?;
        } else {
            l.save(conn, child, false)?;
        }
    }
    prune_families(conn)
}

/// Přesune dítě z rodiny `from` do rodiny `to` (se stejným vztahem k rodině).
fn move_child(
    conn: &Connection,
    from: FamilyId,
    to: FamilyId,
    child: PersonId,
) -> Result<(), StoreError> {
    let (p1, p2) = partners(conn, to)?;
    if p1 == Some(child) || p2 == Some(child) {
        return Err(err(tr!("edit.own_child")));
    }
    relink_child(conn, from, to, child)?;
    reorder_children(conn, to)?;
    prune_families(conn)
}

/// Rodiče osoby (partneři rodin, ve kterých je dítětem).
fn parents_of(conn: &Connection, id: PersonId) -> Result<Vec<PersonId>, StoreError> {
    let mut stmt = conn.prepare_cached(
        "SELECT f.partner1, f.partner2 FROM family f JOIN family_child fc ON fc.family_id = f.id
         WHERE fc.person_id = ?1",
    )?;
    let rows = stmt.query_map([id], |r| {
        Ok([r.get::<_, Option<i64>>(0)?, r.get::<_, Option<i64>>(1)?])
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.extend(row?.into_iter().flatten());
    }
    Ok(out)
}

/// Je `ancestor` předkem osoby `of` (rodič, prarodič …)?
pub(crate) fn is_ancestor(
    conn: &Connection,
    ancestor: PersonId,
    of: PersonId,
) -> Result<bool, StoreError> {
    let mut seen = std::collections::HashSet::new();
    let mut queue = parents_of(conn, of)?;
    while let Some(p) = queue.pop() {
        if p == ancestor {
            return Ok(true);
        }
        if seen.insert(p) {
            queue.extend(parents_of(conn, p)?);
        }
    }
    Ok(false)
}

pub(crate) fn add_parent(
    conn: &Connection,
    child: PersonId,
    parent: PersonId,
) -> Result<(), StoreError> {
    if child == parent {
        return Err(err(tr!("edit.own_parent")));
    }
    let Some(family) = birth_family(conn, child)? else {
        let family = create_family(conn, Some(parent), None, UnionKind::Partners)?;
        return add_child(conn, family, child, ChildRelation::Birth);
    };
    add_parent_to(conn, family, child, parent)
}

/// Doplní rodiče do rodiny, ve které osoba je dítětem.
fn add_parent_to(
    conn: &Connection,
    family: FamilyId,
    child: PersonId,
    parent: PersonId,
) -> Result<(), StoreError> {
    if child == parent {
        return Err(err(tr!("edit.own_parent")));
    }
    let (p1, p2) = partners(conn, family)?;
    if p1 == Some(parent) || p2 == Some(parent) {
        return Ok(());
    }
    let other = match (p1, p2) {
        (Some(_), Some(_)) => return Err(err(tr!("edit.both_parents"))),
        (Some(o), None) | (None, Some(o)) => Some(o),
        (None, None) => None,
    };
    // Mají-li oba rodiče už společnou rodinu, přesune se dítě do ní.
    if let Some(other) = other
        && let Some(union) = find_union(conn, other, parent)?
    {
        relink_child(conn, family, union, child)?;
        reorder_children(conn, union)?;
        return prune_families(conn);
    }
    let parent_female = sex_of(conn, parent)? == Sex::Female;
    // Muž patří do partner1, žena do partner2, pokud je místo volné.
    let into_first = match (p1, p2) {
        (None, None) => !parent_female,
        (None, Some(_)) => true,
        _ => false,
    };
    let pos = next_union_position(conn, parent)?;
    if into_first {
        conn.execute(
            "UPDATE family SET partner1 = ?2, position1 = ?3 WHERE id = ?1",
            params![family, parent, pos],
        )?;
    } else {
        conn.execute(
            "UPDATE family SET partner2 = ?2, position2 = ?3 WHERE id = ?1",
            params![family, parent, pos],
        )?;
    }
    Ok(())
}

impl Store {
    /// Značka posledního kroku historie; liší se, právě když mezitím přibyl další krok.
    pub(crate) fn last_step(&self) -> Option<*const u8> {
        self.history.undo.last().map(|s| s.changes.as_ptr())
    }

    /// Provede úpravu jako jeden krok historie.
    pub(crate) fn edit<T>(
        &mut self,
        label: &str,
        f: impl FnOnce(&Connection) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        self.ensure_writable()?;
        self.notice_outside();
        let conn = &self.conn;
        let writes_before = conn.total_changes();
        crate::sources::reset_share_propagation();
        #[cfg(debug_assertions)]
        let broken_before = crate::links::broken(conn)?;
        let savepoint = crate::savepoint::Savepoint::begin(conn, "edit")?;
        let mut changes = Vec::new();
        let result = (|| {
            crate::numbers::remember(conn)?;
            let mut session = Session::new(conn)?;
            session.attach(None::<&str>)?;
            let cited = crate::sources::uploads::cited(conn)?;
            let value = f(conn)?;
            relation::unverified::drop_unlinked(conn)?;
            crate::sources::uploads::drop_abandoned(conn, &cited)?;
            if !session.is_empty() {
                session.changeset_strm(&mut changes)?;
                crate::numbers::remember(conn)?;
            }
            #[cfg(debug_assertions)]
            crate::links::assert_kept(conn, &broken_before, label)?;
            Ok(value)
        })();
        // Záznam do deníku až po uzavření sady změn, aby ho Zpět nevracel spolu s úpravou;
        // je ale ve stejném celku, takže se uloží jen s ní.
        let at = now_iso();
        let logged = match &result {
            Ok(_) if !changes.is_empty() => self.log_change(&at, label, &changes),
            _ => None,
        };
        match result {
            Ok(value) => {
                if conn.total_changes() != writes_before {
                    crate::outside::stamp(conn);
                }
                savepoint.commit()?;
                self.record_changes(&changes);
                if !changes.is_empty() {
                    let history = &mut self.history;
                    history.redo.clear();
                    history.undo.push(Step {
                        label: label.to_string(),
                        at,
                        changes,
                        logged,
                    });
                    if history.undo.len() > HISTORY_LIMIT {
                        history.undo.remove(0);
                    }
                }
                Ok(value)
            }
            Err(e) => {
                savepoint.rollback();
                Err(e)
            }
        }
    }

    fn apply_changes(&self, changes: &[u8]) -> Result<(), StoreError> {
        self.notice_outside();
        // Sada změn už obsahuje i důsledky cizích klíčů (kaskádové mazání),
        // proto se při jejím použití nesmí spouštět znovu.
        self.conn.pragma_update(None, "foreign_keys", false)?;
        let result = self.apply_changes_inner(changes);
        self.conn.pragma_update(None, "foreign_keys", true)?;
        result
    }

    fn apply_changes_inner(&self, changes: &[u8]) -> Result<(), StoreError> {
        #[cfg(debug_assertions)]
        let broken_before = crate::links::broken(&self.conn)?;
        let savepoint = crate::savepoint::Savepoint::begin(&self.conn, "history")?;
        let result = self.conn.apply_strm(
            &mut &changes[..],
            None::<fn(&str) -> bool>,
            |conflict, _| match conflict {
                // Údaj mezitím změněný mimo historii (např. naposledy zobrazená osoba)
                ConflictType::SQLITE_CHANGESET_DATA | ConflictType::SQLITE_CHANGESET_CONFLICT => {
                    ConflictAction::SQLITE_CHANGESET_REPLACE
                }
                _ => ConflictAction::SQLITE_CHANGESET_ABORT,
            },
        );
        #[cfg(debug_assertions)]
        let result = result.map_err(StoreError::from).and_then(|()| {
            crate::links::assert_kept(&self.conn, &broken_before, "Zpět nebo Znovu")
        });
        match result {
            Ok(()) => {
                crate::outside::stamp(&self.conn);
                savepoint.commit()
            }
            Err(e) => {
                savepoint.rollback();
                #[allow(clippy::useless_conversion)] // v ladicím sestavení už je to StoreError
                Err(e.into())
            }
        }
    }

    /// Vrátí poslední úpravu. Vrací její popis, nebo `None`, když není co vracet.
    pub fn undo(&mut self) -> Result<Option<String>, StoreError> {
        self.ensure_writable()?;
        let Some(step) = self.history.undo.pop() else {
            return Ok(None);
        };
        let mut inverted = Vec::new();
        let result = invert_strm(&mut &step.changes[..], &mut inverted)
            .map_err(StoreError::from)
            .and_then(|()| self.apply_changes(&inverted));
        if let Err(e) = result {
            self.history.undo.push(step);
            return Err(e);
        }
        self.record_changes(&inverted);
        if let Some(l) = &step.logged {
            self.log_undone(l);
        }
        let label = step.label.clone();
        self.history.redo.push(step);
        Ok(Some(label))
    }

    /// Znovu provede vrácenou úpravu.
    pub fn redo(&mut self) -> Result<Option<String>, StoreError> {
        self.ensure_writable()?;
        let Some(step) = self.history.redo.pop() else {
            return Ok(None);
        };
        if let Err(e) = self.apply_changes(&step.changes) {
            self.history.redo.push(step);
            return Err(e);
        }
        self.record_changes(&step.changes);
        if let Some(l) = &step.logged {
            self.log_redone(l);
        }
        let label = step.label.clone();
        self.history.undo.push(step);
        Ok(Some(label))
    }

    /// Převezme historii úprav z jiného otevření téhož rodokmenu
    /// (po „Uložit jako“ se dál pracuje s nově uloženým souborem).
    pub fn take_history_from(&mut self, other: &mut Store) {
        self.history = std::mem::take(&mut other.history);
    }

    pub fn history_state(&self) -> HistoryState {
        // v zamčeném rodokmenu není co vracet; po odemčení se kroky zase nabídnou
        if self.locked {
            return HistoryState {
                undo: None,
                redo: None,
            };
        }
        HistoryState {
            undo: self.history.undo.last().map(|s| s.label.clone()),
            redo: self.history.redo.last().map(|s| s.label.clone()),
        }
    }

    /// Celá historie úprav pro panel Historie změn.
    pub fn history_list(&self) -> HistoryList {
        let entry = |s: &Step| {
            let logged = s.logged.as_ref();
            HistoryEntry {
                label: s.label.clone(),
                at: s.at.clone(),
                id: logged.map(|l| l.id),
                person: logged
                    .and_then(|l| l.person)
                    .filter(|p| sex_of(&self.conn, *p).is_ok()),
                detail: logged.and_then(|l| l.detail.clone()),
            }
        };
        HistoryList {
            done: self.history.undo.iter().map(entry).collect(),
            undone: self.history.redo.iter().rev().map(entry).collect(),
            earlier: self.earlier_changes(&self.logged_ids()),
        }
    }

    /// Záznamy deníku patřící ke krokům Zpět a Znovu od otevření.
    fn logged_ids(&self) -> Vec<i64> {
        self.history
            .undo
            .iter()
            .chain(&self.history.redo)
            .filter_map(|s| s.logged.as_ref().map(|l| l.id))
            .collect()
    }

    /// Posun v historii o `steps` kroků (záporně zpět, kladně znovu).
    /// Vrací popis posledního provedeného či vráceného kroku.
    pub fn history_go(&mut self, steps: i64) -> Result<Option<String>, StoreError> {
        let mut last = None;
        for _ in 0..steps.unsigned_abs() {
            let label = if steps < 0 {
                self.undo()?
            } else {
                self.redo()?
            };
            match label {
                Some(l) => last = Some(l),
                None => break,
            }
        }
        Ok(last)
    }

    /// Jméno uložené osoby pro popis kroku v historii.
    pub(crate) fn stored_name(&self, id: PersonId) -> String {
        self.person_ref(id)
            .ok()
            .flatten()
            .map(|p| p.name)
            .unwrap_or_default()
    }

    /// Přidá novou osobu bez vazeb.
    pub fn create_person(&mut self, data: &PersonData) -> Result<PersonId, StoreError> {
        let label = with_name(&tr!("history.add_person"), &data_name(data));
        self.edit(&label, |c| insert_person(c, data))
    }

    /// Je osoba uzamčená? Uzamčené osobě (jako v Ancestry 1) nelze měnit údaje
    /// ani vazby na rodiče a partnery, dokud se neodemkne; smazat ji lze.
    pub fn is_locked(&self, id: PersonId) -> Result<bool, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT locked FROM person WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?
            .unwrap_or(false))
    }

    /// Chyba, pokud je některá z osob uzamčená.
    pub(crate) fn ensure_unlocked(&self, ids: &[PersonId]) -> Result<(), StoreError> {
        for &id in ids {
            if self.is_locked(id)? {
                return Err(err(tr!("edit.locked", name = self.stored_name(id))));
            }
        }
        Ok(())
    }

    /// Partneři svazku (pro kontrolu zámku před úpravou svazku).
    fn union_partner_ids(&self, family: FamilyId) -> Result<Vec<PersonId>, StoreError> {
        let (p1, p2) = partners(&self.conn, family)?;
        Ok(p1.into_iter().chain(p2).collect())
    }

    /// Uzamkne nebo odemkne osobu.
    pub fn set_locked(&mut self, id: PersonId, locked: bool) -> Result<(), StoreError> {
        let step = if locked {
            tr!("history.lock_person")
        } else {
            tr!("history.unlock_person")
        };
        let label = with_name(&step, &self.stored_name(id));
        self.edit(&label, |c| {
            sex_of(c, id)?;
            c.execute(
                "UPDATE person SET locked = ?2 WHERE id = ?1",
                params![id, locked],
            )?;
            Ok(())
        })
    }

    /// Uloží údaje osoby z formuláře (jména, události, další údaje, poznámky).
    /// Uzamčenou osobu lze takto jen odemknout (s `data.locked == false`).
    pub fn update_person(&mut self, id: PersonId, data: &PersonData) -> Result<(), StoreError> {
        if data.locked {
            self.ensure_unlocked(&[id])?;
        }
        let label = with_name(&tr!("history.edit_person"), &data_name(data));
        self.edit(&label, |c| {
            sex_of(c, id)?;
            write_person(c, id, data)
        })
    }

    /// Smaže osobu i s jejími událostmi; rodiny, které tím ztratí smysl, zaniknou.
    pub fn delete_person(&mut self, id: PersonId) -> Result<(), StoreError> {
        let label = with_name(&tr!("history.delete_person"), &self.stored_name(id));
        self.edit(&label, |c| {
            sex_of(c, id)?;
            drop_childless_unions(c, id, None)?;
            c.execute("DELETE FROM person WHERE id = ?1", [id])?;
            crate::views::forget_person(c, id)?;
            prune_families(c)
        })
    }

    /// Připojí k osobě příbuzného (existujícího, nebo nově zapsaného).
    /// Vrací id připojené osoby.
    pub fn add_relative(
        &mut self,
        anchor: PersonId,
        relative: Relative,
        source: &RelativeSource,
    ) -> Result<PersonId, StoreError> {
        self.add_relative_scoped(anchor, relative, source, false)
    }

    /// Jako `add_relative`; `alone` u rodiče: rodič se zapíše jen této osobě, ne jejím
    /// sourozencům (osoba dostane vlastní rodinu rodičů, druhý rodič jí zůstane).
    pub fn add_relative_scoped(
        &mut self,
        anchor: PersonId,
        relative: Relative,
        source: &RelativeSource,
        alone: bool,
    ) -> Result<PersonId, StoreError> {
        let label = match relative {
            Relative::Parent | Relative::ParentIn { .. } | Relative::OtherParents => {
                tr!("history.add_parent")
            }
            Relative::Partner => tr!("history.add_partner"),
            Relative::Child { .. } => tr!("history.add_child"),
            Relative::Sibling | Relative::HalfSibling { .. } => tr!("history.add_sibling"),
        };
        let name = match source {
            RelativeSource::Existing(id) => self.stored_name(*id),
            RelativeSource::New(data) => data_name(data),
        };
        // uzamčené osobě nelze měnit rodiče; připojené existující osobě také ne
        let changes_parents_of_anchor = match relative {
            Relative::Parent | Relative::ParentIn { .. } | Relative::OtherParents => true,
            Relative::Sibling => birth_family(&self.conn, anchor)?.is_none(),
            _ => false,
        };
        if changes_parents_of_anchor {
            self.ensure_unlocked(&[anchor])?;
        }
        if let (RelativeSource::Existing(other), false) = (
            source,
            matches!(
                relative,
                Relative::Parent
                    | Relative::ParentIn { .. }
                    | Relative::OtherParents
                    | Relative::Partner
            ),
        ) {
            self.ensure_unlocked(&[*other])?;
        }
        let anchor_name = self.stored_name(anchor);
        let label = with_name(&label, &name);
        let label = if anchor_name.is_empty() {
            label
        } else {
            tr!("history.to_person", step = label, name = anchor_name)
        };
        let known = match source {
            RelativeSource::Existing(other) => vec![anchor, *other],
            RelativeSource::New(_) => vec![anchor],
        };
        let before = loops::links_of(&self.conn, &known)?;
        let mut found = None;
        let result = self.edit(&label, |c| {
            sex_of(c, anchor)?;
            let other = match source {
                RelativeSource::Existing(id) => {
                    sex_of(c, *id)?;
                    *id
                }
                RelativeSource::New(data) => insert_person(c, data)?,
            };
            if other == anchor {
                return Err(err(tr!("edit.link_self")));
            }
            match relative {
                Relative::Parent => {
                    if alone && let Some(family) = birth_family(c, anchor)? {
                        detach_child(c, family, anchor)?;
                    }
                    add_parent(c, anchor, other)?
                }
                Relative::ParentIn { family } => {
                    if relation::link_in(c, family, anchor)?.is_none() {
                        return Err(err(tr!("edit.not_partners_child")));
                    }
                    let family = if alone {
                        detach_child(c, family, anchor)?
                    } else {
                        family
                    };
                    add_parent_to(c, family, anchor, other)?
                }
                Relative::OtherParents => {
                    // Vedle vlastní matky je jen otčím (nebo naopak): nový rodič je ten
                    // vlastní a patří k ní.
                    let mate = match relation::own_link(c, anchor)?.filter(|l| l.is_mixed()) {
                        Some(l) => {
                            let (a, b) = l.own_parents();
                            let mate = a.or(b).filter(|&m| m != other);
                            match mate {
                                Some(m) if sex_of(c, m)? != sex_of(c, other)? => Some(m),
                                _ => None,
                            }
                        }
                        None => None,
                    };
                    let relation = if mate.is_some() || own_family(c, anchor)?.is_none() {
                        ChildRelation::Birth
                    } else {
                        ChildRelation::Adopted
                    };
                    let family = match mate.map(|m| find_union(c, other, m)).transpose()?.flatten()
                    {
                        Some(union) => union,
                        None => create_family(c, Some(other), mate, UnionKind::Partners)?,
                    };
                    add_child(c, family, anchor, relation)?;
                    if mate.is_some() {
                        settle_own_family(c, anchor, other)?;
                    }
                }
                Relative::Partner => {
                    if find_union(c, anchor, other)?.is_some() {
                        return Err(err(tr!("edit.union_exists")));
                    }
                    create_family(c, Some(anchor), Some(other), UnionKind::Married)?;
                }
                Relative::Child { family } => {
                    // Osoba z rodokmenu, která už rodiče má, se k této osobě přeřadí
                    // (v Ancestry 1 „Přeřadit dítě?“); druhý rodič jí zůstane.
                    let existing_birth = match source {
                        RelativeSource::Existing(_) => family_to_leave(c, other, anchor)?,
                        RelativeSource::New(_) => None,
                    };
                    let family = match family {
                        Some(f) => {
                            let (p1, p2) = partners(c, f)?;
                            if p1 != Some(anchor) && p2 != Some(anchor) {
                                return Err(err(tr!("edit.family_not_person")));
                            }
                            f
                        }
                        None => {
                            let keep = match existing_birth {
                                Some(b) => other_parent(c, b, anchor)?,
                                None => None,
                            };
                            match keep {
                                Some(k) => match find_union(c, anchor, k)? {
                                    Some(u) => u,
                                    None => create_family(
                                        c,
                                        Some(anchor),
                                        Some(k),
                                        UnionKind::Partners,
                                    )?,
                                },
                                None => single_parent_family(c, anchor)?,
                            }
                        }
                    };
                    match existing_birth {
                        Some(b) if b == family => return Err(err(tr!("edit.already_child"))),
                        Some(b) => move_child(c, b, family, other)?,
                        None => add_child(c, family, other, ChildRelation::Birth)?,
                    }
                }
                Relative::Sibling => {
                    let family = match birth_family(c, anchor)? {
                        Some(f) => f,
                        None => {
                            let f = create_family(c, None, None, UnionKind::Partners)?;
                            add_child(c, f, anchor, ChildRelation::Birth)?;
                            f
                        }
                    };
                    if birth_family(c, other)?.is_some()
                        && matches!(source, RelativeSource::Existing(_))
                    {
                        return Err(err(tr!("edit.has_parents")));
                    }
                    add_child(c, family, other, ChildRelation::Birth)?;
                }
                Relative::HalfSibling { parent } => {
                    let own = birth_family(c, anchor)?;
                    let (p1, p2) = match own {
                        Some(f) => partners(c, f)?,
                        None => (None, None),
                    };
                    if p1 != Some(parent) && p2 != Some(parent) {
                        return Err(err(tr!("edit.not_parent")));
                    }
                    if birth_family(c, other)?.is_some()
                        && matches!(source, RelativeSource::Existing(_))
                    {
                        return Err(err(tr!("edit.has_parents")));
                    }
                    // svazek rodiče s neznámým partnerem, případně nový
                    let family: Option<FamilyId> = c
                        .query_row(
                            "SELECT id FROM family WHERE (partner1 = ?1 AND partner2 IS NULL)
                             OR (partner2 = ?1 AND partner1 IS NULL) ORDER BY id LIMIT 1",
                            [parent],
                            |r| r.get(0),
                        )
                        .optional()?;
                    let family = match family {
                        Some(f) => f,
                        None => create_family(c, Some(parent), None, UnionKind::Partners)?,
                    };
                    add_child(c, family, other, ChildRelation::Birth)?;
                }
            }
            loops::refuse_new(c, &[anchor, other], &before, &mut found)?;
            clear_known_fathers(c)?;
            Ok(other)
        });
        result.map_err(|e| self.explain_loop(e, found))
    }

    /// Změní vztah dítěte k jednomu z rodičů (vlastní, adoptivní, nevlastní, pěstounský);
    /// druhého rodiče ani sourozenců se netýká. Vlastní otec i matka jsou jen jedni: stane-li
    /// se jím tento rodič, dosavadní vlastní rodič téhož pohlaví dostane vztah, který měl on.
    pub fn set_child_relation(
        &mut self,
        child: PersonId,
        family: FamilyId,
        parent: PersonId,
        relation: ChildRelation,
    ) -> Result<(), StoreError> {
        self.ensure_unlocked(&[child])?;
        let label = with_name(&tr!("history.child_relation"), &self.stored_name(child));
        self.edit(&label, |c| {
            let Some(mut link) = relation::link_in(c, family, child)? else {
                return Err(err(tr!("edit.not_partners_child")));
            };
            if !link.partners().any(|p| p == parent) {
                return Err(err(tr!("edit.union_not_person")));
            }
            let old = link.of(parent).to_owned();
            if old == relation.code() {
                return Ok(());
            }
            link.set(parent, relation.code());
            link.save(c, child, true)?;
            if relation == ChildRelation::Birth {
                let sex = sex_of(c, parent)?;
                for mut l in relation::links(c, child)? {
                    if l.family == family || sex == Sex::Unknown {
                        continue;
                    }
                    let was_own = l.is_primary();
                    for p in l.partners() {
                        if p != parent && l.is_own(p) && sex_of(c, p)? == sex {
                            l.set(p, &old);
                        }
                    }
                    l.save(c, child, was_own)?;
                }
                join_own_parents(c, child, family, parent)?;
            }
            settle_own_family(c, child, parent)?;
            clear_known_fathers(c)
        })
    }

    /// Zruší vazbu dítěte na rodinu (osoba zůstane v rodokmenu).
    pub fn remove_child(&mut self, family: FamilyId, child: PersonId) -> Result<(), StoreError> {
        let mut ids = self.union_partner_ids(family)?;
        ids.push(child);
        self.ensure_unlocked(&ids)?;
        self.edit(&tr!("history.remove_child"), |c| {
            c.execute(
                "DELETE FROM family_child WHERE family_id = ?1 AND person_id = ?2",
                [family, child],
            )?;
            prune_families(c)
        })
    }

    /// Doplní partnera do svazku s neznámým partnerem, nebo partnera vymění
    /// (`old`); sňatek, rozvod i děti svazku zůstanou (v Ancestry 1 „Změň partnera“).
    /// Vrací id nového partnera.
    pub fn set_partner(
        &mut self,
        family: FamilyId,
        old: Option<PersonId>,
        source: &RelativeSource,
    ) -> Result<PersonId, StoreError> {
        let mut ids = self.union_partner_ids(family)?;
        if let RelativeSource::Existing(id) = source {
            ids.push(*id);
        }
        self.ensure_unlocked(&ids)?;
        let name = match source {
            RelativeSource::Existing(id) => self.stored_name(*id),
            RelativeSource::New(data) => data_name(data),
        };
        let step = if old.is_some() {
            tr!("history.change_partner")
        } else {
            tr!("history.add_partner")
        };
        let before = match source {
            RelativeSource::Existing(id) => loops::links_of(&self.conn, &[*id])?,
            RelativeSource::New(_) => Default::default(),
        };
        let mut found = None;
        let result = self.edit(&with_name(&step, &name), |c| {
            let (p1, p2) = partners(c, family)?;
            if let Some(o) = old
                && p1 != Some(o)
                && p2 != Some(o)
            {
                return Err(err(tr!("edit.union_not_person")));
            }
            let new = match source {
                RelativeSource::Existing(id) => {
                    sex_of(c, *id)?;
                    *id
                }
                RelativeSource::New(data) => insert_person(c, data)?,
            };
            if p1 == Some(new) || p2 == Some(new) {
                return Err(err(tr!("edit.link_self")));
            }
            let staying = [p1, p2].into_iter().flatten().find(|&p| Some(p) != old);
            if let Some(st) = staying
                && find_union(c, st, new)?.is_some()
            {
                return Err(err(tr!("edit.union_exists")));
            }
            // nový partner zaujme místo starého, jinak volné místo
            let slot = if old.is_some() {
                if p1 == old { 1 } else { 2 }
            } else if p1.is_none() {
                1
            } else if p2.is_none() {
                2
            } else {
                return Err(err(tr!("edit.union_full")));
            };
            let pos = next_union_position(c, new)?;
            let sql = if slot == 1 {
                "UPDATE family SET partner1 = ?2, position1 = ?3 WHERE id = ?1"
            } else {
                "UPDATE family SET partner2 = ?2, position2 = ?3 WHERE id = ?1"
            };
            c.execute(sql, params![family, new, pos])?;
            loops::refuse_new(c, &[new], &before, &mut found)?;
            prune_families(c)?;
            Ok(new)
        });
        result.map_err(|e| self.explain_loop(e, found))
    }

    /// Přeřadí do svazku děti, které má některý z partnerů z jiného svazku nebo sám
    /// (v Ancestry 1 „Přiřadit děti podle partnera“).
    pub fn assign_children(
        &mut self,
        family: FamilyId,
        children: &[PersonId],
    ) -> Result<(), StoreError> {
        let mut ids = self.union_partner_ids(family)?;
        ids.extend_from_slice(children);
        self.ensure_unlocked(&ids)?;
        let partners_ids = self.union_partner_ids(family)?;
        let label = match partners_ids.first() {
            Some(&p) => tr!(
                "history.to_person",
                step = tr!("history.assign_children"),
                name = self.stored_name(p)
            ),
            None => tr!("history.assign_children"),
        };
        let before = loops::links_of(&self.conn, children)?;
        let mut found = None;
        let result = self.edit(&label, |c| {
            for &child in children {
                let from: Option<FamilyId> = c
                    .query_row(
                        "SELECT fc.family_id FROM family_child fc JOIN family f ON f.id = fc.family_id
                         WHERE fc.person_id = ?1 AND fc.family_id <> ?2
                           AND (f.partner1 IN (?3, ?4) OR f.partner2 IN (?3, ?4))
                         ORDER BY fc.relation <> 'birth' LIMIT 1",
                        params![
                            child,
                            family,
                            partners_ids.first().copied().unwrap_or(-1),
                            partners_ids.get(1).copied().unwrap_or(-1)
                        ],
                        |r| r.get(0),
                    )
                    .optional()?;
                let Some(from) = from else {
                    return Err(err(tr!("edit.not_partners_child")));
                };
                move_child(c, from, family, child)?;
            }
            loops::refuse_new(c, children, &before, &mut found)
        });
        result.map_err(|e| self.explain_loop(e, found))
    }

    /// Zapíše, že otec osoby je neznámý (v Ancestry 1 volba „otec neznámý“), nebo to zruší.
    /// Osobě, která otce zapsaného má, nejde nastavit.
    pub fn set_father_unknown(
        &mut self,
        person: PersonId,
        unknown: bool,
    ) -> Result<(), StoreError> {
        self.ensure_unlocked(&[person])?;
        let label = with_name(&tr!("history.father_unknown"), &self.stored_name(person));
        self.edit(&label, |c| {
            sex_of(c, person)?;
            if unknown {
                // adoptivní otec nevadí, neznámý je ten vlastní
                let has_father: bool = c.query_row(
                    "SELECT EXISTS (SELECT 1 FROM family_child fc JOIN family f ON f.id = fc.family_id
                       JOIN person p ON p.id IN (f.partner1, f.partner2)
                     WHERE fc.person_id = ?1 AND p.sex = 'M'
                       AND CASE WHEN fc.other_parent = p.id THEN fc.other_relation ELSE fc.relation END = 'birth')",
                    [person],
                    |r| r.get(0),
                )?;
                if has_father {
                    return Err(err(tr!("edit.has_father")));
                }
            }
            c.execute(
                "UPDATE person SET father_unknown = ?2 WHERE id = ?1",
                params![person, unknown],
            )?;
            Ok(())
        })
    }

    /// Odebere osobě jednoho rodiče jen jí, ne sourozencům (dostane vlastní rodinu
    /// s druhým rodičem). Nemá-li sourozence, je to totéž jako `remove_partner`.
    pub fn remove_parent_of(
        &mut self,
        child: PersonId,
        family: FamilyId,
        parent: PersonId,
    ) -> Result<(), StoreError> {
        let mut ids = self.union_partner_ids(family)?;
        ids.push(child);
        self.ensure_unlocked(&ids)?;
        let label = with_name(&tr!("history.remove_parent_of"), &self.stored_name(child));
        self.edit(&label, |c| {
            let (p1, p2) = partners(c, family)?;
            if p1 != Some(parent) && p2 != Some(parent) {
                return Err(err(tr!("edit.union_not_person")));
            }
            let in_family: bool = c
                .query_row(
                    "SELECT 1 FROM family_child WHERE family_id = ?1 AND person_id = ?2",
                    [family, child],
                    |_| Ok(true),
                )
                .optional()?
                .unwrap_or(false);
            if !in_family {
                return Err(err(tr!("edit.not_partners_child")));
            }
            unlink_parent(c, child, family, parent)?;
            Ok(())
        })
    }

    /// Odebere osobu z rodiny jako partnera či rodiče (osoba zůstane v rodokmenu).
    pub fn remove_partner(&mut self, family: FamilyId, person: PersonId) -> Result<(), StoreError> {
        let mut ids = self.union_partner_ids(family)?;
        ids.push(person);
        self.ensure_unlocked(&ids)?;
        self.edit(&tr!("history.remove_link"), |c| {
            unlink_partner(c, family, person)
        })
    }

    /// Změní identifikátor osoby (ID z Ancestry 1); musí být v rodokmenu jedinečný.
    /// Prázdný text vrátí výchozí identifikátor (číslo osoby).
    pub fn set_identifier(&mut self, person: PersonId, ident: &str) -> Result<(), StoreError> {
        self.ensure_unlocked(&[person])?;
        let ident = ident.trim();
        let label = with_name(&tr!("history.change_ident"), &self.stored_name(person));
        self.edit(&label, |c| {
            if !ident.is_empty() {
                let taken: Option<PersonId> = c
                    .query_row(
                        "SELECT id FROM person WHERE id <> ?1
                         AND coalesce(nullif(trim(legacy_id), ''), CAST(id AS TEXT)) = ?2",
                        params![person, ident],
                        |r| r.get(0),
                    )
                    .optional()?;
                if taken.is_some() {
                    return Err(err(tr!("edit.ident_taken")));
                }
            }
            let n = c.execute(
                "UPDATE person SET legacy_id = nullif(?2, '') WHERE id = ?1",
                params![person, ident],
            )?;
            if n == 0 {
                return Err(err(tr!("edit.no_person")));
            }
            Ok(())
        })
    }

    /// Posune svazek v pořadí partnerů osoby o jedno místo nahoru (`-1`) nebo dolů (`1`).
    pub fn move_union(
        &mut self,
        person: PersonId,
        family: FamilyId,
        delta: i64,
    ) -> Result<(), StoreError> {
        self.ensure_unlocked(&[person])?;
        self.edit(&tr!("history.reorder_partners"), |c| {
            let mut ids: Vec<FamilyId> = c
                .prepare(
                    "SELECT id FROM family WHERE partner1 = ?1 OR partner2 = ?1
                     ORDER BY CASE WHEN partner1 = ?1 THEN position1 ELSE position2 END, id",
                )?
                .query_map([person], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            let Some(from) = ids.iter().position(|&f| f == family) else {
                return Err(err(tr!("edit.union_not_person")));
            };
            let to = (from as i64 + delta).clamp(0, ids.len() as i64 - 1) as usize;
            let f = ids.remove(from);
            ids.insert(to, f);
            for (i, f) in ids.iter().enumerate() {
                c.execute(
                    "UPDATE family SET position1 = ?3 WHERE id = ?1 AND partner1 = ?2",
                    params![f, person, i as i64],
                )?;
                c.execute(
                    "UPDATE family SET position2 = ?3 WHERE id = ?1 AND partner2 = ?2",
                    params![f, person, i as i64],
                )?;
            }
            Ok(())
        })
    }

    /// Změní druh svazku a jeho události (sňatek, rozvod).
    pub fn update_family(
        &mut self,
        family: FamilyId,
        kind: UnionKind,
        events: &[EventData],
    ) -> Result<(), StoreError> {
        let ids = self.union_partner_ids(family)?;
        self.ensure_unlocked(&ids)?;
        self.edit(&tr!("history.edit_union"), |c| {
            partners(c, family)?;
            c.execute(
                "UPDATE family SET kind = ?2 WHERE id = ?1",
                params![family, kind.code()],
            )?;
            write_events(c, "family_id", family, events)?;
            // svazek s neznámým partnerem a bez dětí držely jen události: bez nich zanikne
            prune_families(c)
        })
    }

    /// Smaže i s událostmi svazek, který nikoho nespojuje: partner je neznámý a děti nemá.
    pub fn delete_union(&mut self, family: FamilyId) -> Result<(), StoreError> {
        let ids = self.union_partner_ids(family)?;
        self.ensure_unlocked(&ids)?;
        let name = ids
            .first()
            .map(|&p| self.stored_name(p))
            .unwrap_or_default();
        self.edit(&with_name(&tr!("history.delete_union"), &name), |c| {
            if let (Some(_), Some(_)) = partners(c, family)? {
                return Err(err(tr!("edit.union_full")));
            }
            let deleted = c.execute(
                "DELETE FROM family WHERE id = ?1
                   AND NOT EXISTS (SELECT 1 FROM family_child WHERE family_id = family.id)",
                [family],
            )?;
            if deleted == 0 {
                return Err(err(tr!("edit.union_has_children")));
            }
            prune_places(c)
        })
    }

    /// Změní název rodokmenu.
    pub fn set_tree_name(&mut self, name: &str) -> Result<(), StoreError> {
        self.edit(&tr!("history.rename_tree"), |c| {
            c.execute(
                "INSERT INTO meta (key, value) VALUES ('name', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [name.trim()],
            )?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::now_iso;

    #[test]
    fn iso_time_has_expected_shape() {
        let t = now_iso();
        assert_eq!(t.len(), 20, "{t}");
        assert!(t.starts_with("20"));
        assert!(t.ends_with('Z'));
    }
}
