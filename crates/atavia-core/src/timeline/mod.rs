//! Podklady časové osy: životy osob jako úsečky na ose let, seřazené
//! po rodinách (rodiče, partneři a hned pod nimi jejich děti).
//!
//! Chybějící data se odhadnou (narození z dětí, sňatku nebo úmrtí, úmrtí
//! z narození), odhad se označí, aby ho okno mohlo vykreslit jinak.

mod events;

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;

use crate::model::PersonId;
use crate::store::{Store, StoreError};

/// Obvyklý věk při narození prvního dítěte a při sňatku (pro odhad narození).
const PARENT_AGE: f64 = 25.0;
/// Obvyklá délka života pro odhad chybějícího narození či úmrtí.
const LIFESPAN: f64 = 60.0;

/// Osoba na časové ose.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TimelinePerson {
    pub id: PersonId,
    pub name: String,
    /// `M`, `F` nebo `U`.
    pub sex: String,
    /// Začátek úsečky (rok s desetinnou částí).
    pub from: f64,
    /// Konec úsečky; u žijících dnešek.
    pub to: f64,
    /// Narození je odhadnuté (nemá datum).
    pub from_estimated: bool,
    /// Úmrtí je odhadnuté (nemá datum a osoba nežije).
    pub to_estimated: bool,
    pub living: bool,
    /// Rodiče na časové ose.
    pub parents: Vec<PersonId>,
    /// Rod (osoba na začátku rodové větve); podle něj se volí barva.
    pub branch: PersonId,
    /// Zanoření ve větvi (0 = kořen, děti o úroveň níž).
    pub depth: u32,
}

/// Sňatek dvou osob na ose.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TimelineMarriage {
    pub a: PersonId,
    pub b: PersonId,
    pub year: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TimelineData {
    /// Osoby v pořadí řádků.
    pub persons: Vec<TimelinePerson>,
    pub marriages: Vec<TimelineMarriage>,
    /// Osoby vynechané pro úplný nedostatek dat.
    pub skipped: usize,
}

/// Rok z řadicího klíče data (`RRRRMMDD`) s desetinnou částí.
fn year_of(sort_key: i64) -> f64 {
    let y = (sort_key / 10_000) as f64;
    let m = ((sort_key / 100) % 100).max(1) as f64;
    let d = (sort_key % 100).max(1) as f64;
    y + (m - 1.0) / 12.0 + (d - 1.0) / 365.0
}

/// Dnešek jako rok s desetinnou částí.
fn today() -> f64 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    1970.0 + secs / (365.2425 * 86_400.0)
}

struct Raw {
    name: String,
    sex: String,
    living: bool,
    birth: Option<f64>,
    death: Option<f64>,
}

impl Store {
    /// Časová osa vybraných osob (`None` = celý rodokmen).
    pub fn timeline(&self, persons: Option<&[PersonId]>) -> Result<TimelineData, StoreError> {
        let only: Option<HashSet<PersonId>> = persons.map(|p| p.iter().copied().collect());
        let keep = |id: PersonId| only.as_ref().is_none_or(|s| s.contains(&id));

        let mut raw: BTreeMap<PersonId, Raw> = BTreeMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT p.id, p.sex, p.living,
                        coalesce(n.given,''), coalesce(n.surname,''),
                        coalesce((SELECT b.surname FROM person_name b WHERE b.person_id = p.id AND b.kind = 'birth' LIMIT 1), ''),
                        (SELECT min(e.sort_key) FROM event e
                          WHERE e.person_id = p.id AND e.kind = 'birth' AND e.sort_key IS NOT NULL),
                        (SELECT min(e.sort_key) FROM event e
                          WHERE e.person_id = p.id AND e.kind IN ('baptism','christening') AND e.sort_key IS NOT NULL),
                        (SELECT min(e.sort_key) FROM event e
                          WHERE e.person_id = p.id AND e.kind = 'death' AND e.sort_key IS NOT NULL),
                        (SELECT min(e.sort_key) FROM event e
                          WHERE e.person_id = p.id AND e.kind IN ('burial','cremation') AND e.sort_key IS NOT NULL)
                 FROM person p
                 LEFT JOIN person_name n ON n.person_id = p.id AND n.kind = 'primary'
                 GROUP BY p.id",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, PersonId>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, bool>(2)?,
                    crate::names::full_name(
                        &r.get::<_, String>(3)?,
                        &r.get::<_, String>(4)?,
                        &r.get::<_, String>(5)?,
                    ),
                    r.get::<_, Option<i64>>(6)?.or(r.get::<_, Option<i64>>(7)?),
                    r.get::<_, Option<i64>>(8)?.or(r.get::<_, Option<i64>>(9)?),
                ))
            })?;
            for row in rows {
                let (id, sex, living, name, birth, death) = row?;
                if !keep(id) {
                    continue;
                }
                raw.insert(
                    id,
                    Raw {
                        name,
                        sex,
                        living: living && death.is_none(),
                        birth: birth.map(year_of),
                        death: death.map(year_of),
                    },
                );
            }
        }

        // rodiče, děti a sňatky (jen mezi vybranými osobami)
        let mut parents: HashMap<PersonId, Vec<PersonId>> = HashMap::new();
        let mut children: HashMap<PersonId, Vec<PersonId>> = HashMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT fc.person_id, f.partner1, f.partner2 FROM family_child fc
                 JOIN family f ON f.id = fc.family_id",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, PersonId>(0)?,
                    r.get::<_, Option<PersonId>>(1)?,
                    r.get::<_, Option<PersonId>>(2)?,
                ))
            })?;
            for row in rows {
                let (child, p1, p2) = row?;
                if !raw.contains_key(&child) {
                    continue;
                }
                for p in [p1, p2].into_iter().flatten() {
                    if raw.contains_key(&p) && p != child {
                        let list = parents.entry(child).or_default();
                        if !list.contains(&p) {
                            list.push(p);
                            children.entry(p).or_default().push(child);
                        }
                    }
                }
            }
        }
        let mut marriages = Vec::new();
        let mut partners: HashMap<PersonId, Vec<PersonId>> = HashMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT f.partner1, f.partner2,
                        (SELECT min(e.sort_key) FROM event e
                          WHERE e.family_id = f.id AND e.kind = 'marriage' AND e.sort_key IS NOT NULL)
                 FROM family f WHERE f.partner1 IS NOT NULL AND f.partner2 IS NOT NULL",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, PersonId>(0)?,
                    r.get::<_, PersonId>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                ))
            })?;
            for row in rows {
                let (a, b, key) = row?;
                if !raw.contains_key(&a) || !raw.contains_key(&b) || a == b {
                    continue;
                }
                partners.entry(a).or_default().push(b);
                partners.entry(b).or_default().push(a);
                marriages.push(TimelineMarriage {
                    a,
                    b,
                    year: key.map(year_of),
                });
            }
        }

        // odhad chybějících dat
        let now = today();
        let mut spans: HashMap<PersonId, (f64, f64, bool, bool)> = HashMap::new();
        let mut skipped = 0;
        for (&id, r) in &raw {
            let first_child = children
                .get(&id)
                .into_iter()
                .flatten()
                .filter_map(|c| raw.get(c).and_then(|c| c.birth))
                .reduce(f64::min);
            let wedding = marriages
                .iter()
                .filter(|m| m.a == id || m.b == id)
                .filter_map(|m| m.year)
                .reduce(f64::min);
            let from = match r.birth {
                Some(b) => Some((b, false)),
                None => first_child
                    .map(|c| c - PARENT_AGE)
                    .or(wedding.map(|w| w - PARENT_AGE))
                    .or(r.death.map(|d| d - LIFESPAN))
                    .map(|b| (b, true)),
            };
            let Some((from, from_est)) = from else {
                skipped += 1;
                continue;
            };
            let (to, to_est) = match (r.death, r.living) {
                (Some(d), _) => (d.max(from), false),
                (None, true) if now - from < 110.0 => (now, false),
                // bez data úmrtí: nejméně do narození posledního dítěte
                (None, _) => {
                    let last_child = children
                        .get(&id)
                        .into_iter()
                        .flatten()
                        .filter_map(|c| raw.get(c).and_then(|c| c.birth))
                        .reduce(f64::max);
                    let end = (from + LIFESPAN).max(last_child.unwrap_or(from)).min(now);
                    (end.max(from), true)
                }
            };
            spans.insert(id, (from, to, from_est, to_est));
        }

        // pořadí řádků: kořeny rodů podle narození, pod osobou její partneři
        // a pak děti (rekurzivně), každá osoba jen jednou
        let birth_of = |id: &PersonId| spans.get(id).map(|s| s.0).unwrap_or(f64::MAX);
        let mut roots: Vec<PersonId> = spans
            .keys()
            .copied()
            .filter(|id| {
                parents
                    .get(id)
                    .is_none_or(|p| p.iter().all(|p| !spans.contains_key(p)))
            })
            .collect();
        roots.sort_by(|a, b| birth_of(a).total_cmp(&birth_of(b)).then(a.cmp(b)));
        let mut out: Vec<TimelinePerson> = Vec::new();
        let mut placed: HashSet<PersonId> = HashSet::new();

        struct Ctx<'a> {
            spans: &'a HashMap<PersonId, (f64, f64, bool, bool)>,
            raw: &'a BTreeMap<PersonId, Raw>,
            parents: &'a HashMap<PersonId, Vec<PersonId>>,
            children: &'a HashMap<PersonId, Vec<PersonId>>,
            partners: &'a HashMap<PersonId, Vec<PersonId>>,
        }
        fn push(
            ctx: &Ctx,
            id: PersonId,
            branch: PersonId,
            depth: u32,
            out: &mut Vec<TimelinePerson>,
            placed: &mut HashSet<PersonId>,
        ) -> bool {
            let Some(&(from, to, from_estimated, to_estimated)) = ctx.spans.get(&id) else {
                return false;
            };
            if !placed.insert(id) {
                return false;
            }
            let r = &ctx.raw[&id];
            out.push(TimelinePerson {
                id,
                name: r.name.clone(),
                sex: r.sex.clone(),
                from,
                to,
                from_estimated,
                to_estimated,
                living: r.living,
                parents: ctx
                    .parents
                    .get(&id)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|p| ctx.spans.contains_key(p))
                    .collect(),
                branch,
                depth,
            });
            true
        }
        fn family(
            ctx: &Ctx,
            id: PersonId,
            branch: PersonId,
            depth: u32,
            out: &mut Vec<TimelinePerson>,
            placed: &mut HashSet<PersonId>,
        ) {
            if !push(ctx, id, branch, depth, out, placed) {
                return;
            }
            let by_birth = |list: &mut Vec<PersonId>| {
                list.sort_by(|a, b| {
                    let x = ctx.spans.get(a).map(|s| s.0).unwrap_or(f64::MAX);
                    let y = ctx.spans.get(b).map(|s| s.0).unwrap_or(f64::MAX);
                    x.total_cmp(&y).then(a.cmp(b))
                });
            };
            let mut mates = ctx.partners.get(&id).cloned().unwrap_or_default();
            by_birth(&mut mates);
            for m in &mates {
                // partner bez rodičů na ose patří k této rodině
                let has_parents = ctx
                    .parents
                    .get(m)
                    .is_some_and(|p| p.iter().any(|p| ctx.spans.contains_key(p)));
                if !has_parents {
                    push(ctx, *m, branch, depth, out, placed);
                }
            }
            let mut kids: Vec<PersonId> = ctx.children.get(&id).cloned().unwrap_or_default();
            for m in &mates {
                if placed.contains(m) {
                    for k in ctx.children.get(m).into_iter().flatten() {
                        if !kids.contains(k) {
                            kids.push(*k);
                        }
                    }
                }
            }
            by_birth(&mut kids);
            for k in kids {
                family(ctx, k, branch, depth + 1, out, placed);
            }
        }
        let ctx = Ctx {
            spans: &spans,
            raw: &raw,
            parents: &parents,
            children: &children,
            partners: &partners,
        };
        for root in roots {
            // kořen, který je partnerem už zařazené osoby, se zařadil u ní
            if !placed.contains(&root) {
                family(&ctx, root, root, 0, &mut out, &mut placed);
            }
        }
        // zbytek (např. cykly v datech)
        let mut rest: Vec<PersonId> = spans
            .keys()
            .copied()
            .filter(|id| !placed.contains(id))
            .collect();
        rest.sort_by(|a, b| birth_of(a).total_cmp(&birth_of(b)).then(a.cmp(b)));
        for id in rest {
            family(&ctx, id, id, 0, &mut out, &mut placed);
        }

        marriages.retain(|m| placed.contains(&m.a) && placed.contains(&m.b));
        Ok(TimelineData {
            persons: out,
            marriages,
            skipped,
        })
    }
}
