//! Převod vlastního údaje (např. „Pokřtil“ z Ancestry 1) do údaje u události: kdo křtil,
//! porodní bába, popis křtu … Nejdřív náhled, pak převod všech osob jedním krokem.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::CUSTOM_FIELDS;
use crate::model::PersonId;
use crate::numbers::NEW_EVENT;
use crate::store::{Store, StoreError};

/// Údaje u událostí, do kterých jde převádět: (událost, údaj, smí jich být víc).
const DETAILS: [(&str, &str, bool); 8] = [
    ("birth", "midwife", false),
    ("baptism", "officiant", false),
    ("baptism", "godparent", true),
    ("confirmation", "officiant", false),
    ("confirmation", "godparent", true),
    ("death", "last_rites", false),
    ("death", "cause", false),
    ("burial", "officiant", false),
];

/// Události, do jejichž popisu jde převádět.
const DESCRIPTIONS: [&str; 5] = ["birth", "baptism", "confirmation", "death", "burial"];

/// Kam se vlastní údaj převede.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomTarget {
    /// Druh události (`baptism` …); osobě, která ji nemá, se založí bez data.
    pub event: String,
    /// Údaj u události (`officiant`, `midwife` …); `None` = popis události.
    pub detail: Option<String>,
}

impl CustomTarget {
    fn is_valid(&self) -> bool {
        match &self.detail {
            Some(d) => DETAILS
                .iter()
                .any(|(e, k, _)| *e == self.event && *k == d.as_str()),
            None => DESCRIPTIONS.contains(&self.event.as_str()),
        }
    }

    /// Smí mít událost takových údajů víc (kmotři)?
    fn repeatable(&self) -> bool {
        DETAILS
            .iter()
            .any(|(e, k, many)| *many && *e == self.event && Some(*k) == self.detail.as_deref())
    }

    fn label(&self) -> String {
        let what = match &self.detail {
            Some(d) => crate::web::site::detail_label(d, &self.event),
            None => tr!("custom_move.description"),
        };
        format!("{}, {what}", crate::i18n::event_label(&self.event))
    }
}

/// Co se s údajem osoby stane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveStatus {
    /// Převede se do události, kterou osoba už má.
    Move,
    /// Převede se do nově založené události.
    MoveNewEvent,
    /// U události už stejná hodnota je; vlastní údaj se jen odebere.
    Same,
    /// U události je jiná hodnota; vlastní údaj zůstane, nic se nepřepíše.
    Conflict,
    /// Uzamčená osoba se nemění.
    Locked,
    /// Žijící osobě se úmrtí ani pohřeb nezakládá.
    Living,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoveItem {
    pub person: PersonId,
    pub name: String,
    pub value: String,
    pub status: MoveStatus,
    /// Hodnota, která už u události je (u `Conflict`).
    pub current: String,
}

/// Náhled nebo výsledek převodu po osobách.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MoveReport {
    pub items: Vec<MoveItem>,
    /// Vlastní údaj už nemá nikdo, takže se zruší i jeho název.
    pub empties_field: bool,
}

/// Jedna osoba převodu a co se u ní zapíše.
struct Step {
    person: PersonId,
    event: Option<i64>,
    status: MoveStatus,
    /// Všechny hodnoty vlastního údaje osoby.
    values: Vec<String>,
    /// Hodnoty, které u události ještě nejsou.
    add: Vec<String>,
    current: String,
}

/// Pro porovnání: na velikosti písmen a počtu mezer nezáleží.
fn normal(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn plan(conn: &Connection, kind: &str, target: &CustomTarget) -> Result<Vec<Step>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT a.person_id, p.locked, p.living, trim(a.value)
         FROM person_attribute a JOIN person p ON p.id = a.person_id
         WHERE a.kind = ?1 AND trim(a.value) <> ''
         ORDER BY a.person_id, a.position, a.id",
    )?;
    let rows = stmt
        .query_map([kind], |r| {
            Ok((
                r.get::<_, PersonId>(0)?,
                r.get::<_, bool>(1)?,
                r.get::<_, bool>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut people: Vec<(PersonId, bool, bool, Vec<String>)> = Vec::new();
    for (id, locked, living, value) in rows {
        match people.last_mut() {
            Some(p) if p.0 == id => {
                if !p.3.iter().any(|v| normal(v) == normal(&value)) {
                    p.3.push(value);
                }
            }
            _ => people.push((id, locked, living, vec![value])),
        }
    }

    let mut event_stmt = conn.prepare(
        "SELECT id, trim(description) FROM event WHERE person_id = ?1 AND kind = ?2
         ORDER BY is_primary DESC, id LIMIT 1",
    )?;
    let mut detail_stmt = conn.prepare(
        "SELECT trim(value) FROM event_detail
         WHERE event_id = ?1 AND kind = ?2 AND trim(value) <> '' ORDER BY id",
    )?;
    let after_death = matches!(target.event.as_str(), "death" | "burial");
    let mut out = Vec::new();
    for (person, locked, living, values) in people {
        let event: Option<(i64, String)> = event_stmt
            .query_row(params![person, target.event], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        let current: Vec<String> = match (&event, &target.detail) {
            (None, _) => Vec::new(),
            (Some((id, _)), Some(detail)) => detail_stmt
                .query_map(params![id, detail], |r| r.get(0))?
                .collect::<Result<_, _>>()?,
            (Some((_, d)), None) if d.is_empty() => Vec::new(),
            (Some((_, d)), None) => vec![d.clone()],
        };
        // víc hodnot jedné osoby jde do popisu dohromady
        let wanted = if target.detail.is_none() {
            vec![values.join(", ")]
        } else {
            values.clone()
        };
        let add: Vec<String> = wanted
            .into_iter()
            .filter(|v| !current.iter().any(|c| normal(c) == normal(v)))
            .collect();
        let status = if locked {
            MoveStatus::Locked
        } else if living && after_death {
            MoveStatus::Living
        } else if add.is_empty() {
            MoveStatus::Same
        } else if !current.is_empty() && !target.repeatable() {
            MoveStatus::Conflict
        } else if event.is_none() {
            MoveStatus::MoveNewEvent
        } else {
            MoveStatus::Move
        };
        out.push(Step {
            person,
            event: event.map(|(id, _)| id),
            status,
            values,
            add,
            current: current.join(", "),
        });
    }
    Ok(out)
}

fn apply(
    conn: &Connection,
    kind: &str,
    target: &CustomTarget,
    step: &Step,
) -> Result<(), StoreError> {
    match step.status {
        MoveStatus::Conflict | MoveStatus::Locked | MoveStatus::Living => return Ok(()),
        MoveStatus::Same => {}
        MoveStatus::Move | MoveStatus::MoveNewEvent => {
            let event = match step.event {
                Some(id) => id,
                None => {
                    conn.execute(
                        &format!("INSERT INTO event (id, kind, person_id, is_primary) VALUES ({NEW_EVENT}, ?1, ?2, 1)"),
                        params![target.event, step.person],
                    )?;
                    conn.last_insert_rowid()
                }
            };
            for value in &step.add {
                match &target.detail {
                    Some(detail) => conn.execute(
                        "INSERT INTO event_detail (event_id, kind, value) VALUES (?1, ?2, ?3)",
                        params![event, detail, value],
                    )?,
                    None => conn.execute(
                        "UPDATE event SET description = ?2 WHERE id = ?1",
                        params![event, value],
                    )?,
                };
            }
        }
    }
    conn.execute(
        "DELETE FROM person_attribute WHERE person_id = ?1 AND kind = ?2",
        params![step.person, kind],
    )?;
    conn.execute(
        "UPDATE person SET changed_at = ?2 WHERE id = ?1",
        params![step.person, crate::edit::now_iso()],
    )?;
    Ok(())
}

fn check(index: usize, target: &CustomTarget) -> Result<String, StoreError> {
    if !(1..=CUSTOM_FIELDS).contains(&index) || !target.is_valid() {
        return Err(StoreError::Invalid(tr!("custom_move.invalid")));
    }
    Ok(format!("custom{index}"))
}

impl Store {
    fn move_report(&self, steps: &[Step]) -> Result<MoveReport, StoreError> {
        let mut items = Vec::with_capacity(steps.len());
        for s in steps {
            items.push(MoveItem {
                person: s.person,
                name: self
                    .person_ref(s.person)?
                    .map_or_else(String::new, |p| p.name),
                value: s.values.join(", "),
                status: s.status,
                current: s.current.clone(),
            });
        }
        let stays = |s: &Step| {
            matches!(
                s.status,
                MoveStatus::Conflict | MoveStatus::Locked | MoveStatus::Living
            )
        };
        Ok(MoveReport {
            empties_field: !steps.is_empty() && !steps.iter().any(stays),
            items,
        })
    }

    /// Co by převod vlastního údaje `index` (1–5) udělal; nic nemění.
    pub fn custom_move_preview(
        &self,
        index: usize,
        target: &CustomTarget,
    ) -> Result<MoveReport, StoreError> {
        let kind = check(index, target)?;
        self.move_report(&plan(&self.conn, &kind, target)?)
    }

    /// Převede vlastní údaj `index` (1–5) všech osob do události. Hodnotu, která u události
    /// už je, nepřepíše: takové osobě vlastní údaj zůstane. Vrátí se jedním krokem Zpět.
    pub fn move_custom_field(
        &mut self,
        index: usize,
        target: &CustomTarget,
    ) -> Result<MoveReport, StoreError> {
        let kind = check(index, target)?;
        let steps = plan(&self.conn, &kind, target)?;
        let report = self.move_report(&steps)?;
        let name = match self.custom_labels()?.swap_remove(index - 1) {
            l if l.is_empty() => tr!("attr.custom", n = index),
            l => l,
        };
        let label = tr!("history.custom_move", name = name, target = target.label());
        self.edit(&label, |conn| {
            for step in &steps {
                apply(conn, &kind, target, step)?;
            }
            if report.empties_field {
                conn.execute("DELETE FROM meta WHERE key = ?1", [format!("{kind}_label")])?;
            }
            Ok(())
        })?;
        Ok(report)
    }
}
