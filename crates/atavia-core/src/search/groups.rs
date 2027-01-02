//! Skupiny osob: správce (vytvořit, zkopírovat, přejmenovat, smazat, vyprázdnit),
//! naplnění podle pohlaví, příjmení a příbuzenství, hromadné vyplnění údaje
//! a uzamčení nebo odemčení všech členů. Každá změna je jeden krok Zpět/Znovu.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::model::PersonId;
use crate::numbers::NEW_EVENT;
use crate::store::{Store, StoreError};

use super::fold;
use super::selection::{Expand, expand};

pub type GroupId = i64;

/// Skupina pro seznam skupin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupInfo {
    pub id: GroupId,
    pub name: String,
    pub members: i64,
    /// Kolik členů je uzamčených.
    pub locked: i64,
}

/// Jak naplnit skupinu. Členové se přidávají k dosavadním (kromě `Invert`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupFill {
    Men,
    Women,
    /// Příjmení nebo rodné příjmení začíná na zadaný text.
    SurnameStarts(String),
    /// Přidat příbuzné dosavadních členů.
    Relatives(Expand),
    /// Obrátit: členy se stanou všichni, kdo dosud členy nebyli.
    Invert,
}

/// Údaj, který jde hromadně vyplnit celé skupině (jako v Ancestry 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FillField {
    BirthPlace,
    DeathPlace,
    BurialPlace,
    Residence,
    Education,
    Occupation,
    Religion,
    Nationality,
    Citizenship,
}

impl FillField {
    fn label(self) -> String {
        match self {
            FillField::BirthPlace => tr!("fill.birth_place"),
            FillField::DeathPlace => tr!("fill.death_place"),
            FillField::BurialPlace => tr!("fill.burial_place"),
            FillField::Residence => tr!("fill.residence"),
            FillField::Education => tr!("fill.education"),
            FillField::Occupation => tr!("fill.occupation"),
            FillField::Religion => tr!("fill.religion"),
            FillField::Nationality => tr!("fill.nationality"),
            FillField::Citizenship => tr!("fill.citizenship"),
        }
    }
}

/// Výsledek hromadného vyplnění.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FillReport {
    pub changed: usize,
    /// Uzamčené osoby se nemění.
    pub skipped_locked: usize,
    /// Místo úmrtí a pohřbení se nevyplní žijícím osobám.
    pub skipped_living: usize,
    /// Osoby, které už údaj mají (jen při vyplnění prázdných).
    #[serde(default)]
    pub skipped_filled: usize,
}

/// Co má osoba v údaji, který jde hromadně vyplnit (sloupec Dnes v Hromadných úpravách).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldValue {
    pub person: PersonId,
    /// U bydliště, vzdělání a povolání všechny záznamy, jinak nejvýš jeden.
    pub values: Vec<String>,
    pub locked: bool,
}

fn invalid(msg: impl Into<String>) -> StoreError {
    StoreError::Invalid(msg.into())
}

fn group_name(conn: &Connection, id: GroupId) -> Result<String, StoreError> {
    conn.query_row("SELECT name FROM person_group WHERE id = ?1", [id], |r| {
        r.get(0)
    })
    .optional()?
    .ok_or_else(|| invalid("Skupina neexistuje."))
}

/// Ověří nový název skupiny (neprázdný a jedinečný).
fn check_name(
    conn: &Connection,
    name: &str,
    except: Option<GroupId>,
) -> Result<String, StoreError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(invalid(tr!("groups.empty_name")));
    }
    let mut stmt = conn.prepare("SELECT id, name FROM person_group")?;
    let taken = stmt
        .query_map([], |r| {
            Ok((r.get::<_, GroupId>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .any(|(id, n)| Some(id) != except && fold(n.trim()) == fold(name));
    if taken {
        return Err(invalid(tr!("groups.exists", name = name)));
    }
    Ok(name.to_string())
}

pub(crate) fn members(conn: &Connection, id: GroupId) -> Result<BTreeSet<PersonId>, StoreError> {
    let mut stmt = conn.prepare("SELECT person_id FROM group_member WHERE group_id = ?1")?;
    let ids = stmt
        .query_map([id], |r| r.get(0))?
        .collect::<Result<BTreeSet<_>, _>>()?;
    Ok(ids)
}

fn ids(
    conn: &Connection,
    sql: &str,
    p: impl rusqlite::Params,
) -> Result<Vec<PersonId>, StoreError> {
    let mut stmt = conn.prepare(sql)?;
    let ids = stmt
        .query_map(p, |r| r.get(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ids)
}

fn add_members(
    conn: &Connection,
    group: GroupId,
    people: impl IntoIterator<Item = PersonId>,
) -> Result<(), StoreError> {
    let mut stmt =
        conn.prepare("INSERT OR IGNORE INTO group_member (group_id, person_id) VALUES (?1, ?2)")?;
    for p in people {
        stmt.execute(params![group, p])?;
    }
    Ok(())
}

/// Nastaví skupiny osoby (z formuláře osoby).
pub(crate) fn set_person_groups(
    conn: &Connection,
    person: PersonId,
    groups: &[GroupId],
) -> Result<(), StoreError> {
    let current = ids(
        conn,
        "SELECT group_id FROM group_member WHERE person_id = ?1",
        [person],
    )?;
    for g in current.iter().filter(|g| !groups.contains(g)) {
        conn.execute(
            "DELETE FROM group_member WHERE group_id = ?1 AND person_id = ?2",
            params![g, person],
        )?;
    }
    for g in groups.iter().filter(|g| !current.contains(g)) {
        conn.execute(
            "INSERT OR IGNORE INTO group_member (group_id, person_id)
             SELECT id, ?2 FROM person_group WHERE id = ?1",
            params![g, person],
        )?;
    }
    Ok(())
}

impl Store {
    /// Všechny skupiny podle abecedy s počty členů.
    pub fn groups(&self) -> Result<Vec<GroupInfo>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT g.id, g.name, count(m.person_id), coalesce(sum(p.locked), 0)
             FROM person_group g
             LEFT JOIN group_member m ON m.group_id = g.id
             LEFT JOIN person p ON p.id = m.person_id
             GROUP BY g.id",
        )?;
        let mut groups = stmt
            .query_map([], |r| {
                Ok(GroupInfo {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    members: r.get(2)?,
                    locked: r.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        groups.sort_by(|a, b| {
            crate::web::data::cmp_cs(&a.name, &b.name).then_with(|| a.id.cmp(&b.id))
        });
        Ok(groups)
    }

    /// Členové skupiny.
    pub fn group_members(&self, id: GroupId) -> Result<Vec<PersonId>, StoreError> {
        Ok(members(&self.conn, id)?.into_iter().collect())
    }

    /// Skupiny, do kterých osoba patří.
    pub fn person_groups(&self, person: PersonId) -> Result<Vec<GroupId>, StoreError> {
        ids(
            &self.conn,
            "SELECT group_id FROM group_member WHERE person_id = ?1 ORDER BY group_id",
            [person],
        )
    }

    pub fn create_group(&mut self, name: &str) -> Result<GroupId, StoreError> {
        let name = check_name(&self.conn, name, None)?;
        self.edit(&tr!("history.group_create", name = name), |c| {
            c.execute("INSERT INTO person_group (name) VALUES (?1)", [&name])?;
            Ok(c.last_insert_rowid())
        })
    }

    /// Nová skupina rovnou s vybranými osobami.
    pub fn create_group_with(
        &mut self,
        name: &str,
        persons: &[PersonId],
    ) -> Result<GroupId, StoreError> {
        let name = check_name(&self.conn, name, None)?;
        self.edit(&tr!("history.group_create", name = name), |c| {
            c.execute("INSERT INTO person_group (name) VALUES (?1)", [&name])?;
            let id = c.last_insert_rowid();
            let mut add = c.prepare(
                "INSERT OR IGNORE INTO group_member (group_id, person_id)
                 SELECT ?1, id FROM person WHERE id = ?2",
            )?;
            for p in persons {
                add.execute([id, *p])?;
            }
            Ok(id)
        })
    }

    /// Nová skupina se stejnými členy.
    pub fn copy_group(&mut self, id: GroupId, name: &str) -> Result<GroupId, StoreError> {
        let name = check_name(&self.conn, name, None)?;
        let original = group_name(&self.conn, id)?;
        self.edit(
            &tr!("history.group_copy", original = original, name = name),
            |c| {
                c.execute("INSERT INTO person_group (name) VALUES (?1)", [&name])?;
                let new = c.last_insert_rowid();
                c.execute(
                    "INSERT INTO group_member (group_id, person_id)
                 SELECT ?1, person_id FROM group_member WHERE group_id = ?2",
                    params![new, id],
                )?;
                Ok(new)
            },
        )
    }

    pub fn rename_group(&mut self, id: GroupId, name: &str) -> Result<(), StoreError> {
        let name = check_name(&self.conn, name, Some(id))?;
        let old = group_name(&self.conn, id)?;
        self.edit(&tr!("history.group_rename", old = old, name = name), |c| {
            c.execute(
                "UPDATE person_group SET name = ?2 WHERE id = ?1",
                params![id, name],
            )?;
            Ok(())
        })
    }

    pub fn delete_group(&mut self, id: GroupId) -> Result<(), StoreError> {
        let name = group_name(&self.conn, id)?;
        self.edit(&tr!("history.group_delete", name = name), |c| {
            c.execute("DELETE FROM person_group WHERE id = ?1", [id])?;
            Ok(())
        })
    }

    pub fn clear_group(&mut self, id: GroupId) -> Result<(), StoreError> {
        let name = group_name(&self.conn, id)?;
        self.edit(&tr!("history.group_clear", name = name), |c| {
            c.execute("DELETE FROM group_member WHERE group_id = ?1", [id])?;
            Ok(())
        })
    }

    /// Přidá osobu do skupiny, nebo ji z ní odebere.
    pub fn set_group_member(
        &mut self,
        id: GroupId,
        person: PersonId,
        member: bool,
    ) -> Result<(), StoreError> {
        let name = group_name(&self.conn, id)?;
        let who = self
            .person(person)?
            .map(|p| p.display_name())
            .unwrap_or_default();
        let label = if member {
            tr!("history.group_add", who = who, name = name)
        } else {
            tr!("history.group_remove", who = who, name = name)
        };
        self.edit(&label, |c| {
            if member {
                add_members(c, id, [person])
            } else {
                c.execute(
                    "DELETE FROM group_member WHERE group_id = ?1 AND person_id = ?2",
                    params![id, person],
                )?;
                Ok(())
            }
        })
    }

    /// Naplní skupinu. Vrací nový počet členů.
    pub fn fill_group(&mut self, id: GroupId, how: &GroupFill) -> Result<usize, StoreError> {
        let name = group_name(&self.conn, id)?;
        let what = match how {
            GroupFill::Men => tr!("groups.fill_men"),
            GroupFill::Women => tr!("groups.fill_women"),
            GroupFill::SurnameStarts(s) => {
                if s.trim().is_empty() {
                    return Err(invalid(tr!("groups.enter_surname")));
                }
                tr!("groups.fill_surname", start = s.trim())
            }
            GroupFill::Relatives(e) => e.label(),
            GroupFill::Invert => tr!("groups.fill_invert"),
        };
        self.edit(&tr!("history.group_fill", name = name, what = what), |c| {
            match how {
                GroupFill::Men => {
                    add_members(c, id, ids(c, "SELECT id FROM person WHERE sex = 'M'", [])?)?
                }
                GroupFill::Women => {
                    add_members(c, id, ids(c, "SELECT id FROM person WHERE sex = 'F'", [])?)?
                }
                GroupFill::SurnameStarts(start) => {
                    let start = fold(start.trim());
                    let mut stmt = c.prepare("SELECT person_id, surname FROM person_name")?;
                    let found: BTreeSet<PersonId> = stmt
                        .query_map([], |r| {
                            Ok((r.get::<_, PersonId>(0)?, r.get::<_, String>(1)?))
                        })?
                        .collect::<Result<Vec<_>, _>>()?
                        .into_iter()
                        .filter(|(_, s)| fold(s.trim()).starts_with(&start))
                        .map(|(id, _)| id)
                        .collect();
                    add_members(c, id, found)?;
                }
                GroupFill::Relatives(e) => {
                    let mut set = members(c, id)?;
                    expand(c, &mut set, *e)?;
                    add_members(c, id, set)?;
                }
                GroupFill::Invert => {
                    let old = members(c, id)?;
                    c.execute("DELETE FROM group_member WHERE group_id = ?1", [id])?;
                    let all = ids(c, "SELECT id FROM person", [])?;
                    add_members(c, id, all.into_iter().filter(|p| !old.contains(p)))?;
                }
            }
            Ok(members(c, id)?.len())
        })
    }

    /// Uzamkne nebo odemkne všechny členy skupiny. Vrací počet změněných osob.
    pub fn set_group_locked(&mut self, id: GroupId, locked: bool) -> Result<usize, StoreError> {
        let name = group_name(&self.conn, id)?;
        let label = if locked {
            tr!("history.group_lock", name = name)
        } else {
            tr!("history.group_unlock", name = name)
        };
        self.edit(&label, |c| {
            Ok(c.execute(
                "UPDATE person SET locked = ?2
                 WHERE locked <> ?2 AND id IN (SELECT person_id FROM group_member WHERE group_id = ?1)",
                params![id, locked],
            )?)
        })
    }

    /// Vyplní zadaný text do zvoleného údaje všem členům skupiny (`None` = všem osobám).
    /// Uzamčené osoby se nemění; bydliště, vzdělání a povolání se přidávají jako nové období.
    pub fn fill_field(
        &mut self,
        group: Option<GroupId>,
        field: FillField,
        value: &str,
    ) -> Result<FillReport, StoreError> {
        let target = match group {
            Some(g) => tr!("fill.to_group", name = group_name(&self.conn, g)?),
            None => tr!("fill.to_all"),
        };
        self.fill_people(FillWho::Group(group), target, field, value, false)
    }

    /// Dosavadní hodnoty údaje. Osoby, které ho nemají a nejsou uzamčené, v seznamu nejsou.
    pub fn field_values(&self, field: FillField) -> Result<Vec<FieldValue>, StoreError> {
        let mut out: BTreeMap<PersonId, FieldValue> = BTreeMap::new();
        for person in ids(&self.conn, "SELECT id FROM person WHERE locked", [])? {
            out.insert(
                person,
                FieldValue {
                    person,
                    values: Vec::new(),
                    locked: true,
                },
            );
        }
        for (person, values) in current_values(&self.conn, field)? {
            let row = out.entry(person).or_insert(FieldValue {
                person,
                values: Vec::new(),
                locked: false,
            });
            row.values = values;
        }
        Ok(out.into_values().collect())
    }

    /// Vyplní zadaný text do zvoleného údaje vybraným osobám (Hromadné úpravy).
    /// S `only_empty` se osoby, které už údaj mají, nezmění.
    pub fn fill_field_persons(
        &mut self,
        persons: &[PersonId],
        field: FillField,
        value: &str,
        only_empty: bool,
    ) -> Result<FillReport, StoreError> {
        let target = trn!("fill.to_persons", persons.len());
        self.fill_people(FillWho::Persons(persons), target, field, value, only_empty)
    }

    fn fill_people(
        &mut self,
        who: FillWho,
        target: String,
        field: FillField,
        value: &str,
        only_empty: bool,
    ) -> Result<FillReport, StoreError> {
        let value = value.trim().to_string();
        if value.is_empty() {
            return Err(invalid(tr!("fill.enter_text")));
        }
        let label = tr!(
            "history.bulk_fill",
            field = field.label(),
            value = value,
            target = target
        );
        self.edit(&label, |c| {
            let people: Vec<(PersonId, bool, bool)> = match who {
                FillWho::Group(group) => {
                    let mut stmt = c.prepare(
                        "SELECT id, locked, living FROM person
                         WHERE ?1 IS NULL OR id IN (SELECT person_id FROM group_member WHERE group_id = ?1)",
                    )?;
                    stmt.query_map([group], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                        .collect::<Result<_, _>>()?
                }
                FillWho::Persons(ids) => {
                    let mut stmt =
                        c.prepare("SELECT id, locked, living FROM person WHERE id = ?1")?;
                    let mut out = Vec::new();
                    for id in ids {
                        if let Some(row) = stmt
                            .query_row([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                            .optional()?
                        {
                            out.push(row);
                        }
                    }
                    out
                }
            };
            let filled = if only_empty {
                current_values(c, field)?
            } else {
                BTreeMap::new()
            };
            let mut report = FillReport::default();
            for (id, locked, living) in people {
                if locked {
                    report.skipped_locked += 1;
                    continue;
                }
                if living && matches!(field, FillField::DeathPlace | FillField::BurialPlace) {
                    report.skipped_living += 1;
                    continue;
                }
                if filled.contains_key(&id) {
                    report.skipped_filled += 1;
                    continue;
                }
                if fill_one(c, id, field, &value)? {
                    c.execute(
                        "UPDATE person SET changed_at = ?2 WHERE id = ?1",
                        params![id, crate::edit::now_iso()],
                    )?;
                    report.changed += 1;
                }
            }
            crate::edit::prune_places(c)?;
            Ok(report)
        })
    }
}

/// Komu se údaj vyplní: členům skupiny (`None` = všem), nebo vybraným osobám.
#[derive(Clone, Copy)]
enum FillWho<'a> {
    Group(Option<GroupId>),
    Persons(&'a [PersonId]),
}

/// Neprázdné hodnoty údaje podle osob. U místa a údaje s jednou hodnotou se bere týž záznam,
/// který by změnilo `fill_one`.
fn current_values(
    c: &Connection,
    field: FillField,
) -> Result<BTreeMap<PersonId, Vec<String>>, StoreError> {
    // jeden záznam na osobu (první v pořadí), nebo všechny
    let (sql, kind, single) = match field {
        FillField::BirthPlace => (EVENT_PLACES, "birth", true),
        FillField::DeathPlace => (EVENT_PLACES, "death", true),
        FillField::BurialPlace => (EVENT_PLACES, "burial", true),
        FillField::Residence => (RESIDENCES, "residence", false),
        FillField::Education => (PERIODS, "education", false),
        FillField::Occupation => (PERIODS, "occupation", false),
        FillField::Religion => (ATTRIBUTES, "religion", true),
        FillField::Nationality => (ATTRIBUTES, "nationality", true),
        FillField::Citizenship => (ATTRIBUTES, "citizenship", true),
    };
    let mut out: BTreeMap<PersonId, Vec<String>> = BTreeMap::new();
    let mut stmt = c.prepare(sql)?;
    let mut rows = stmt.query([kind])?;
    while let Some(r) = rows.next()? {
        let (person, text, place): (PersonId, String, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
        let value = [text.trim(), place.trim()]
            .into_iter()
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let values = out.entry(person).or_default();
        if !single || values.is_empty() {
            values.push(value);
        }
    }
    out.retain(|_, values| {
        values.retain(|v| !v.is_empty());
        !values.is_empty()
    });
    Ok(out)
}

const EVENT_PLACES: &str = "SELECT e.person_id, '', coalesce(p.name, '') FROM event e
     LEFT JOIN place p ON p.id = e.place_id
     WHERE e.kind = ?1 AND e.person_id IS NOT NULL ORDER BY e.person_id, e.is_primary DESC, e.id";
/// Bydliště je hlavně místo, popis až za ním.
const RESIDENCES: &str = "SELECT e.person_id, coalesce(p.name, ''), e.description FROM event e
     LEFT JOIN place p ON p.id = e.place_id
     WHERE e.kind = ?1 AND e.person_id IS NOT NULL ORDER BY e.person_id, e.is_primary DESC, e.id";
const PERIODS: &str = "SELECT e.person_id, e.description, coalesce(p.name, '') FROM event e
     LEFT JOIN place p ON p.id = e.place_id
     WHERE e.kind = ?1 AND e.person_id IS NOT NULL ORDER BY e.person_id, e.is_primary DESC, e.id";
const ATTRIBUTES: &str = "SELECT person_id, value, '' FROM person_attribute
     WHERE kind = ?1 ORDER BY person_id, position, id";

/// Vyplní údaj jedné osobě. Vrací, zda se něco změnilo.
fn fill_one(
    c: &Connection,
    id: PersonId,
    field: FillField,
    value: &str,
) -> Result<bool, StoreError> {
    let event_place = |kind: &str| -> Result<bool, StoreError> {
        let place = crate::edit::place_id(c, value)?;
        let existing: Option<(i64, Option<i64>)> = c
            .query_row(
                "SELECT id, place_id FROM event WHERE person_id = ?1 AND kind = ?2
                 ORDER BY is_primary DESC, id LIMIT 1",
                params![id, kind],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match existing {
            Some((_, p)) if p == place => Ok(false),
            Some((ev, _)) => {
                c.execute(
                    "UPDATE event SET place_id = ?2 WHERE id = ?1",
                    params![ev, place],
                )?;
                Ok(true)
            }
            None => {
                c.execute(
                    &format!("INSERT INTO event (id, kind, person_id, place_id, is_primary) VALUES ({NEW_EVENT}, ?1, ?2, ?3, 1)"),
                    params![kind, id, place],
                )?;
                Ok(true)
            }
        }
    };
    let period = |kind: &str| -> Result<bool, StoreError> {
        let (place, description) = if kind == "residence" {
            (crate::edit::place_id(c, value)?, "")
        } else {
            (None, value)
        };
        let same: bool = c.query_row(
            "SELECT EXISTS (SELECT 1 FROM event WHERE person_id = ?1 AND kind = ?2
                 AND place_id IS ?3 AND description = ?4)",
            params![id, kind, place, description],
            |r| r.get(0),
        )?;
        if same {
            return Ok(false);
        }
        c.execute(
            &format!("INSERT INTO event (id, kind, person_id, place_id, description, is_primary)
             VALUES ({NEW_EVENT}, ?1, ?2, ?3, ?4, NOT EXISTS (SELECT 1 FROM event WHERE person_id = ?2 AND kind = ?1))"),
            params![kind, id, place, description],
        )?;
        Ok(true)
    };
    let attribute = |kind: &str| -> Result<bool, StoreError> {
        let existing: Option<(i64, String)> = c
            .query_row(
                "SELECT id, value FROM person_attribute WHERE person_id = ?1 AND kind = ?2
                 ORDER BY position, id LIMIT 1",
                params![id, kind],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match existing {
            Some((_, v)) if v == value => Ok(false),
            Some((a, _)) => {
                c.execute(
                    "UPDATE person_attribute SET value = ?2 WHERE id = ?1",
                    params![a, value],
                )?;
                Ok(true)
            }
            None => {
                c.execute(
                    "INSERT INTO person_attribute (person_id, kind, position, value)
                     VALUES (?1, ?2, (SELECT coalesce(max(position) + 1, 0) FROM person_attribute WHERE person_id = ?1), ?3)",
                    params![id, kind, value],
                )?;
                Ok(true)
            }
        }
    };
    match field {
        FillField::BirthPlace => event_place("birth"),
        FillField::DeathPlace => event_place("death"),
        FillField::BurialPlace => event_place("burial"),
        FillField::Residence => period("residence"),
        FillField::Education => period("education"),
        FillField::Occupation => period("occupation"),
        FillField::Religion => attribute("religion"),
        FillField::Nationality => attribute("nationality"),
        FillField::Citizenship => attribute("citizenship"),
    }
}
