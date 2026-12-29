//! Podklady pro mapu: místa událostí se souřadnicemi a stěhování osob.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;

use crate::model::PersonId;
use crate::store::{Store, StoreError};

/// Událost osoby v místě na mapě.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MapEvent {
    pub person: PersonId,
    pub name: String,
    pub kind: String,
    pub year: Option<i64>,
}

/// Místo na mapě se svými událostmi.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MapPlace {
    pub id: i64,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    /// Souřadnice jsou převzaté z nadřazeného místa (např. část obce bez vlastních).
    pub inherited: bool,
    pub events: Vec<MapEvent>,
}

/// Cesta osoby přes místa v časovém pořadí (narození → bydliště → úmrtí).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MapPath {
    pub person: PersonId,
    pub name: String,
    pub places: Vec<i64>,
}

/// Vše, co mapa zobrazí.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MapData {
    pub places: Vec<MapPlace>,
    pub paths: Vec<MapPath>,
    /// Místa (názvy) s událostmi, která nemají souřadnice, s počtem událostí.
    pub missing: Vec<(String, usize)>,
}

/// Název, vlastní souřadnice a nadřazené místo.
pub(crate) type PlaceCoords = (String, Option<(f64, f64)>, Option<i64>);
/// Zastávka osoby: (pořadí, místo).
type Stop = ((i64, i64), i64);

/// Pořadí událostí bez data: narození a křest na začátku, úmrtí a pohřeb na konci.
fn undated_rank(kind: &str) -> i64 {
    match kind {
        "birth" | "baptism" => -1,
        "death" | "burial" | "cremation" => 1,
        _ => 0,
    }
}

impl Store {
    /// Podklady mapy pro vybrané osoby (`None` = celý rodokmen) a druhy událostí
    /// (`None` = všechny). Události svazku se počítají oběma partnerům.
    pub fn map_data(
        &self,
        persons: Option<&[PersonId]>,
        kinds: Option<&[String]>,
    ) -> Result<MapData, StoreError> {
        let only: Option<HashSet<PersonId>> = persons.map(|p| p.iter().copied().collect());
        let kinds: Option<HashSet<&str>> = kinds.map(|k| k.iter().map(String::as_str).collect());

        // souřadnice míst, případně zděděné od nejbližšího nadřazeného místa
        let mut coords: HashMap<i64, PlaceCoords> = HashMap::new();
        {
            let mut stmt = self
                .conn
                .prepare("SELECT id, name, lat, lon, parent FROM place")?;
            let rows = stmt.query_map([], |r| {
                let lat: Option<f64> = r.get(2)?;
                let lon: Option<f64> = r.get(3)?;
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    lat.zip(lon),
                    r.get::<_, Option<i64>>(4)?,
                ))
            })?;
            for row in rows {
                let (id, name, ll, parent) = row?;
                coords.insert(id, (name, ll, parent));
            }
        }
        let resolve = |id: i64| -> Option<((f64, f64), bool)> {
            let mut cur = id;
            for depth in 0..30 {
                let (_, ll, parent) = coords.get(&cur)?;
                if let Some(ll) = ll {
                    return Some((*ll, depth > 0));
                }
                cur = (*parent)?;
            }
            None
        };

        let mut stmt = self.conn.prepare(&format!(
            "WITH ev AS (
                 SELECT e.person_id AS person, e.kind, {KNOWN_SORT_KEY} AS sort_key, e.place_id, e.id
                 FROM event e WHERE e.place_id IS NOT NULL AND e.person_id IS NOT NULL
                 UNION ALL
                 SELECT f.partner1, e.kind, {KNOWN_SORT_KEY}, e.place_id, e.id
                 FROM event e JOIN family f ON f.id = e.family_id
                 WHERE e.place_id IS NOT NULL AND f.partner1 IS NOT NULL
                 UNION ALL
                 SELECT f.partner2, e.kind, {KNOWN_SORT_KEY}, e.place_id, e.id
                 FROM event e JOIN family f ON f.id = e.family_id
                 WHERE e.place_id IS NOT NULL AND f.partner2 IS NOT NULL)
             SELECT ev.person, coalesce(n.given,''), coalesce(n.surname,''),
                    coalesce((SELECT b.surname FROM person_name b WHERE b.person_id = ev.person AND b.kind = 'birth' LIMIT 1), ''),
                    ev.kind, ev.sort_key, ev.place_id
             FROM ev LEFT JOIN person_name n ON n.person_id = ev.person AND n.kind = 'primary'
             ORDER BY ev.person, ev.id",
            KNOWN_SORT_KEY = crate::date::KNOWN_SORT_KEY,
        ))?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, PersonId>(0)?,
                crate::names::full_name(
                    &r.get::<_, String>(1)?,
                    &r.get::<_, String>(2)?,
                    &r.get::<_, String>(3)?,
                ),
                r.get::<_, String>(4)?,
                r.get::<_, Option<i64>>(5)?,
                r.get::<_, i64>(6)?,
            ))
        })?;

        let mut places: BTreeMap<i64, MapPlace> = BTreeMap::new();
        let mut missing: BTreeMap<String, usize> = BTreeMap::new();
        // osoba → (jméno, [(řazení, místo)])
        let mut per_person: BTreeMap<PersonId, (String, Vec<Stop>)> = BTreeMap::new();
        for row in rows {
            let (person, name, kind, sort_key, place) = row?;
            if only.as_ref().is_some_and(|o| !o.contains(&person))
                || kinds.as_ref().is_some_and(|k| !k.contains(kind.as_str()))
            {
                continue;
            }
            let Some(((lat, lon), inherited)) = resolve(place) else {
                if let Some((pname, _, _)) = coords.get(&place) {
                    *missing.entry(pname.clone()).or_default() += 1;
                }
                continue;
            };
            let entry = places.entry(place).or_insert_with(|| MapPlace {
                id: place,
                name: coords.get(&place).map(|c| c.0.clone()).unwrap_or_default(),
                lat,
                lon,
                inherited,
                events: Vec::new(),
            });
            entry.events.push(MapEvent {
                person,
                name: name.clone(),
                kind: kind.clone(),
                year: sort_key.map(|k| k.div_euclid(10_000)),
            });
            // bez data: narození na začátek, úmrtí na konec, ostatní mezi ně podle zápisu
            let order = match (sort_key, undated_rank(&kind)) {
                (Some(k), _) => (0, k),
                (None, 0) => (0, i64::MAX / 2),
                (None, rank) => (rank, 0),
            };
            per_person
                .entry(person)
                .or_insert_with(|| (name, Vec::new()))
                .1
                .push((order, place));
        }

        let mut paths = Vec::new();
        for (person, (name, mut stops)) in per_person {
            stops.sort_by_key(|(order, _)| *order);
            let mut seq: Vec<i64> = Vec::new();
            for (_, place) in stops {
                let here = places.get(&place).map(|p| (p.lat, p.lon));
                let last = seq
                    .last()
                    .and_then(|l| places.get(l))
                    .map(|p| (p.lat, p.lon));
                if here != last {
                    seq.push(place);
                }
            }
            if seq.len() > 1 {
                paths.push(MapPath {
                    person,
                    name,
                    places: seq,
                });
            }
        }
        let mut missing: Vec<(String, usize)> = missing.into_iter().collect();
        missing.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        Ok(MapData {
            places: places.into_values().collect(),
            paths,
            missing,
        })
    }
}
