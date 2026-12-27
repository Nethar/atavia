//! Místa: nadřazené místo, druh, souřadnice, další (historické, cizojazyčné) názvy
//! a správa míst (úpravy, sloučení variant, mazání nepoužitých).
//!
//! Název místa (`place.name`) je text, který se zobrazuje u událostí; změna názvu
//! se tedy projeví u všech událostí najednou.

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::store::{Store, StoreError};

pub(crate) mod area;
pub mod gazetteer;
pub(crate) mod gedcom;
pub mod map;
pub(crate) mod merge;
pub mod town;
pub use map::{MapData, MapEvent, MapPath, MapPlace};

/// Rozšíření tabulky míst (verze schématu 5). Volá se při založení nového
/// rodokmenu i při převodu staršího; sloupce přidává jen tam, kde chybí.
pub(crate) fn ensure_schema(conn: &Connection) -> Result<(), StoreError> {
    for (column, kind) in [
        ("kind", "TEXT"),
        ("lat", "REAL"),
        ("lon", "REAL"),
        ("note", "TEXT"),
    ] {
        let exists: bool = conn.query_row(
            "SELECT count(*) > 0 FROM pragma_table_info('place') WHERE name = ?1",
            [column],
            |r| r.get(0),
        )?;
        if !exists {
            conn.execute_batch(&format!("ALTER TABLE place ADD COLUMN {column} {kind}"))?;
        }
    }
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS place_name (
             id        INTEGER PRIMARY KEY,
             place_id  INTEGER NOT NULL REFERENCES place(id) ON DELETE CASCADE,
             name      TEXT NOT NULL,
             -- jazyk názvu (cs, de, la …), prázdný = neuvedeno
             lang      TEXT,
             -- období platnosti názvu (roky, včetně)
             from_year INTEGER,
             to_year   INTEGER
         );
         CREATE INDEX IF NOT EXISTS place_name_place ON place_name(place_id);
         CREATE INDEX IF NOT EXISTS place_parent ON place(parent);",
    )?;
    Ok(())
}

/// Druhy míst nabízené v rozhraní (uložený kód; popisky má rozhraní).
pub const PLACE_KINDS: &[&str] = &[
    "country", "region", "district", "town", "village", "part", "parish", "church", "cemetery",
    "address", "other",
];

/// Další název místa (historický, cizojazyčný, nářeční …).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct PlaceName {
    pub name: String,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub from_year: Option<i32>,
    #[serde(default)]
    pub to_year: Option<i32>,
}

/// Upravitelné údaje místa.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct PlaceData {
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lon: Option<f64>,
    #[serde(default)]
    pub parent: Option<i64>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub names: Vec<PlaceName>,
}

/// Místo v Správě míst: údaje, cesta nadřazených míst a kolikrát je použité.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlaceInfo {
    pub id: i64,
    pub data: PlaceData,
    /// Názvy nadřazených míst od nejbližšího („Ostrava, Moravskoslezský kraj, Česko“).
    pub parents: Vec<String>,
    /// Počet událostí s tímto místem.
    pub events: usize,
    /// Počet různých osob, u jejichž událostí (i svazků) místo je.
    pub persons: usize,
}

/// Použití místa: osoba a druh události (pro seznam „Kde je místo použité“).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlaceUse {
    pub person: i64,
    pub name: String,
    pub kind: String,
    pub date: String,
    /// Podřazené místo, kde se událost stala (prázdné u místa samotného),
    /// např. dům „Lhota čp. 12“ u obce Lhota.
    pub place: String,
}

/// Údaje slučované varianty: název, druh, šířka, délka, nadřazené místo, poznámka.
type MergedPlace = (
    String,
    Option<String>,
    Option<f64>,
    Option<f64>,
    Option<i64>,
    Option<String>,
);

impl Store {
    /// Všechna místa rodokmenu seřazená podle názvu.
    pub fn places_overview(&self) -> Result<Vec<PlaceInfo>, StoreError> {
        let conn = &self.conn;
        let mut names: HashMap<i64, Vec<PlaceName>> = HashMap::new();
        {
            let mut stmt = conn.prepare(
                "SELECT place_id, name, coalesce(lang,''), from_year, to_year FROM place_name
                 ORDER BY place_id, coalesce(from_year, -100000), id",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    PlaceName {
                        name: r.get(1)?,
                        lang: r.get(2)?,
                        from_year: r.get(3)?,
                        to_year: r.get(4)?,
                    },
                ))
            })?;
            for row in rows {
                let (id, n) = row?;
                names.entry(id).or_default().push(n);
            }
        }
        let mut uses = place_use_counts(conn)?;
        let mut stmt = conn.prepare(
            "SELECT id, name, coalesce(kind,''), lat, lon, parent, coalesce(note,'') FROM place",
        )?;
        let rows = stmt.query_map([], |r| {
            let id = r.get(0)?;
            let (events, persons) = uses.remove(&id).unwrap_or_default();
            Ok(PlaceInfo {
                id,
                data: PlaceData {
                    name: r.get(1)?,
                    kind: r.get(2)?,
                    lat: r.get(3)?,
                    lon: r.get(4)?,
                    parent: r.get(5)?,
                    note: r.get(6)?,
                    names: Vec::new(),
                },
                parents: Vec::new(),
                events,
                persons,
            })
        })?;
        let mut places = rows.collect::<Result<Vec<_>, _>>()?;
        places.sort_by_cached_key(|p| (crate::web::data::cs_key(&p.data.name), p.id));
        let by_id: HashMap<i64, (String, Option<i64>)> = places
            .iter()
            .map(|p| (p.id, (p.data.name.clone(), p.data.parent)))
            .collect();
        for p in &mut places {
            p.data.names = names.remove(&p.id).unwrap_or_default();
            let mut next = p.data.parent;
            while let Some(id) = next {
                let Some((name, parent)) = by_id.get(&id) else {
                    break;
                };
                if p.parents.len() > 20 {
                    break;
                }
                p.parents.push(name.clone());
                next = *parent;
            }
        }
        Ok(places)
    }

    /// Kde je místo použité: osoby a jejich události (u svazku oba partneři),
    /// včetně podřazených míst (domy a ulice obce, obce okresu …).
    pub fn place_uses(&self, place: i64) -> Result<Vec<PlaceUse>, StoreError> {
        let mut stmt = self.conn.prepare(
            "WITH RECURSIVE sub(id, depth) AS (
                 SELECT ?1, 0
                 UNION
                 SELECT p.id, sub.depth + 1 FROM place p JOIN sub ON p.parent = sub.id
                 WHERE sub.depth < 20),
             u AS (
                 SELECT e.person_id AS person, e.kind, coalesce(e.date_text,'') AS date, e.sort_key, e.place_id
                 FROM event e WHERE e.place_id IN (SELECT id FROM sub) AND e.person_id IS NOT NULL
                 UNION ALL
                 SELECT f.partner1, e.kind, coalesce(e.date_text,''), e.sort_key, e.place_id
                 FROM event e JOIN family f ON f.id = e.family_id
                 WHERE e.place_id IN (SELECT id FROM sub) AND f.partner1 IS NOT NULL
                 UNION ALL
                 SELECT f.partner2, e.kind, coalesce(e.date_text,''), e.sort_key, e.place_id
                 FROM event e JOIN family f ON f.id = e.family_id
                 WHERE e.place_id IN (SELECT id FROM sub) AND f.partner2 IS NOT NULL)
             SELECT u.person, coalesce(n.given,''), coalesce(n.surname,''),
                    coalesce((SELECT b.surname FROM person_name b WHERE b.person_id = u.person AND b.kind = 'birth' LIMIT 1), ''),
                    u.kind, u.date, CASE WHEN u.place_id = ?1 THEN '' ELSE coalesce(pl.name,'') END
             FROM u LEFT JOIN person_name n ON n.person_id = u.person AND n.kind = 'primary'
                    LEFT JOIN place pl ON pl.id = u.place_id
             GROUP BY u.person, u.kind, u.date, u.place_id
             ORDER BY u.sort_key IS NULL, u.sort_key, n.given, n.surname",
        )?;
        let uses = stmt
            .query_map([place], |r| {
                Ok(PlaceUse {
                    person: r.get(0)?,
                    name: crate::names::full_name(
                        &r.get::<_, String>(1)?,
                        &r.get::<_, String>(2)?,
                        &r.get::<_, String>(3)?,
                    ),
                    kind: r.get(4)?,
                    date: r.get(5)?,
                    place: r.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(uses)
    }

    /// Uloží údaje místa (jeden krok historie). Nový název nesmí patřit jinému místu;
    /// varianty téhož místa se spojují [`Store::merge_places`].
    pub fn update_place(&mut self, id: i64, data: &PlaceData) -> Result<(), StoreError> {
        let data = clean(data)?;
        let old = place_name_of(&self.conn, id)?;
        if let Some(other) = find_place(&self.conn, &data.name)?
            && other != id
        {
            return Err(StoreError::Invalid(tr!("places.name_taken")));
        }
        if let Some(parent) = data.parent {
            place_name_of(&self.conn, parent)?;
            if parent == id || ancestors(&self.conn, parent)?.contains(&id) {
                return Err(StoreError::Invalid(tr!("places.cycle")));
            }
        }
        self.edit(&tr!("history.place_edit", name = old), |conn| {
            conn.execute(
                "UPDATE place SET name = ?2, kind = nullif(?3,''), lat = ?4, lon = ?5,
                                  parent = ?6, note = nullif(?7,'')
                 WHERE id = ?1",
                params![
                    id,
                    data.name,
                    data.kind,
                    data.lat,
                    data.lon,
                    data.parent,
                    data.note
                ],
            )?;
            write_names(conn, id, &data.names)
        })
    }

    /// Založí místo bez události (např. nadřazený kraj nebo stát) a vrátí jeho id.
    pub fn add_place(&mut self, data: &PlaceData) -> Result<i64, StoreError> {
        let data = clean(data)?;
        if find_place(&self.conn, &data.name)?.is_some() {
            return Err(StoreError::Invalid(tr!("places.name_taken")));
        }
        if let Some(parent) = data.parent {
            place_name_of(&self.conn, parent)?;
        }
        self.edit(&tr!("history.place_add", name = data.name), |conn| {
            conn.execute(
                "INSERT INTO place (name, kind, lat, lon, parent, note)
                 VALUES (?1, nullif(?2,''), ?3, ?4, ?5, nullif(?6,''))",
                params![
                    data.name,
                    data.kind,
                    data.lat,
                    data.lon,
                    data.parent,
                    data.note
                ],
            )?;
            let id = conn.last_insert_rowid();
            write_names(conn, id, &data.names)?;
            Ok(id)
        })
    }

    /// Sloučí varianty `others` do místa `target`: události i podřízená místa přejdou
    /// na `target`, názvy variant se uloží jako jeho další názvy a chybějící údaje
    /// (druh, souřadnice, nadřazené místo, poznámka) se doplní z variant.
    pub fn merge_places(&mut self, target: i64, others: &[i64]) -> Result<(), StoreError> {
        let target_name = place_name_of(&self.conn, target)?;
        let others: Vec<i64> = others.iter().copied().filter(|&o| o != target).collect();
        for &o in &others {
            place_name_of(&self.conn, o)?;
        }
        if others.is_empty() {
            return Ok(());
        }
        self.edit(&tr!("history.place_merge", name = target_name), |conn| {
            merge_into(conn, target, &target_name, &others)
        })
    }

    /// Smaže místo, které není u žádné události; jeho podřízená místa přejdou
    /// k jeho nadřazenému místu.
    pub fn delete_place(&mut self, id: i64) -> Result<(), StoreError> {
        let name = place_name_of(&self.conn, id)?;
        let used: i64 = self.conn.query_row(
            "SELECT count(*) FROM event WHERE place_id = ?1",
            [id],
            |r| r.get(0),
        )?;
        if used > 0 {
            return Err(StoreError::Invalid(tr!("places.in_use")));
        }
        self.edit(&tr!("history.place_delete", name = name), |conn| {
            conn.execute(
                "UPDATE place SET parent = (SELECT parent FROM place WHERE id = ?1) WHERE parent = ?1",
                [id],
            )?;
            conn.execute("DELETE FROM place WHERE id = ?1", [id])?;
            Ok(())
        })
    }

    /// Souřadnice podle názvu místa; místo bez vlastních převezme souřadnice
    /// nejbližšího nadřazeného místa (pro web a odkazy do map).
    pub fn place_coordinates(&self) -> Result<HashMap<String, (f64, f64)>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, lat, lon, parent FROM place")?;
        let rows = stmt.query_map([], |r| {
            let lat: Option<f64> = r.get(2)?;
            let lon: Option<f64> = r.get(3)?;
            Ok((
                r.get::<_, i64>(0)?,
                (
                    r.get::<_, String>(1)?,
                    lat.zip(lon),
                    r.get::<_, Option<i64>>(4)?,
                ),
            ))
        })?;
        let all: HashMap<i64, map::PlaceCoords> = rows.collect::<Result<_, _>>()?;
        let mut out = HashMap::new();
        for (name, ll, parent) in all.values() {
            let mut found = *ll;
            let mut next = *parent;
            let mut depth = 0;
            while found.is_none()
                && let Some(p) = next
                && depth < 30
            {
                let Some((_, pll, pp)) = all.get(&p) else {
                    break;
                };
                found = *pll;
                next = *pp;
                depth += 1;
            }
            if let Some(ll) = found {
                out.insert(name.clone(), ll);
            }
        }
        Ok(out)
    }

    /// Skupiny míst, která jsou nejspíš variantami téhož (liší se jen velikostí
    /// písmen, diakritikou, interpunkcí, mezerami nebo zkratkou „n.“/„nad“ apod.).
    /// Každá skupina má aspoň dvě místa; nejpoužívanější je první.
    pub fn place_variants(&self) -> Result<Vec<Vec<i64>>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT p.id, p.name FROM place p
             LEFT JOIN (SELECT place_id, count(*) AS n FROM event
                        WHERE place_id IS NOT NULL GROUP BY place_id) u ON u.place_id = p.id
             ORDER BY coalesce(u.n, 0) DESC, p.id",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        let mut groups: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        let mut order: Vec<String> = Vec::new();
        for row in rows {
            let (id, name) = row?;
            let key = variant_key(&name);
            if key.is_empty() {
                continue;
            }
            let entry = groups.entry(key.clone()).or_default();
            if entry.is_empty() {
                order.push(key);
            }
            entry.push(id);
        }
        Ok(order
            .into_iter()
            .filter_map(|k| groups.remove(&k))
            .filter(|g| g.len() > 1)
            .collect())
    }
}

/// Počet událostí a různých osob (u svazku oba partneři) podle místa. Události se projdou
/// jen jednou: počítat je pro každé místo zvlášť trvalo u tisíců míst minuty.
fn place_use_counts(conn: &Connection) -> Result<HashMap<i64, (usize, usize)>, StoreError> {
    let mut found: HashMap<i64, (usize, HashSet<i64>)> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT e.place_id, coalesce(e.person_id, f.partner1), f.partner2
         FROM event e LEFT JOIN family f ON f.id = e.family_id
         WHERE e.place_id IS NOT NULL",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let (events, persons) = found.entry(r.get(0)?).or_default();
        *events += 1;
        persons.extend(r.get::<_, Option<i64>>(1)?);
        persons.extend(r.get::<_, Option<i64>>(2)?);
    }
    Ok(found
        .into_iter()
        .map(|(place, (events, persons))| (place, (events, persons.len())))
        .collect())
}

/// Klíč pro hledání variant: malá písmena bez diakritiky, jen písmena a číslice,
/// běžné zkratky rozepsané („n.“ → „nad“, „p.“ → „pod“, „sv.“ → „svaty“).
pub fn variant_key(name: &str) -> String {
    let folded = crate::search::fold(name);
    let mut words: Vec<String> = Vec::new();
    for word in folded.split(|c: char| !c.is_alphanumeric()) {
        if word.is_empty() {
            continue;
        }
        let word = match word {
            "n" => "nad",
            "p" => "pod",
            "sv" => "svaty",
            "svate" | "svata" | "sw" => "svaty",
            w => w,
        };
        words.push(word.to_string());
    }
    words.concat()
}

fn clean(data: &PlaceData) -> Result<PlaceData, StoreError> {
    let name = data.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err(StoreError::Invalid(tr!("places.empty_name")));
    }
    let (lat, lon) = match (data.lat, data.lon) {
        (Some(lat), Some(lon)) => {
            if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
                return Err(StoreError::Invalid(tr!("places.bad_coords")));
            }
            (Some(lat), Some(lon))
        }
        _ => (None, None),
    };
    let kind = data.kind.trim().to_string();
    let names = data
        .names
        .iter()
        .map(|n| PlaceName {
            name: n.name.split_whitespace().collect::<Vec<_>>().join(" "),
            lang: n.lang.trim().to_string(),
            from_year: n.from_year,
            to_year: n.to_year,
        })
        .filter(|n| !n.name.is_empty() && n.name != name)
        .collect();
    Ok(PlaceData {
        name,
        kind,
        lat,
        lon,
        parent: data.parent,
        note: data.note.trim().to_string(),
        names,
    })
}

fn write_names(conn: &Connection, id: i64, names: &[PlaceName]) -> Result<(), StoreError> {
    let current: Vec<PlaceName> = {
        let mut stmt = conn.prepare(
            "SELECT name, coalesce(lang,''), from_year, to_year FROM place_name
             WHERE place_id = ?1 ORDER BY coalesce(from_year, -100000), id",
        )?;
        stmt.query_map([id], |r| {
            Ok(PlaceName {
                name: r.get(0)?,
                lang: r.get(1)?,
                from_year: r.get(2)?,
                to_year: r.get(3)?,
            })
        })?
        .collect::<Result<_, _>>()?
    };
    if current == names {
        return Ok(());
    }
    conn.execute("DELETE FROM place_name WHERE place_id = ?1", [id])?;
    for n in names {
        conn.execute(
            "INSERT INTO place_name (place_id, name, lang, from_year, to_year)
             VALUES (?1, ?2, nullif(?3,''), ?4, ?5)",
            params![id, n.name, n.lang, n.from_year, n.to_year],
        )?;
    }
    Ok(())
}

/// Po sloučení: bez dvojic stejných dalších názvů a bez názvu shodného s hlavním.
fn dedupe_names(conn: &Connection, id: i64, name: &str) -> Result<(), StoreError> {
    conn.execute(
        "DELETE FROM place_name WHERE place_id = ?1 AND (name = ?2 OR id NOT IN (
             SELECT min(id) FROM place_name WHERE place_id = ?1
             GROUP BY name, coalesce(lang,''), from_year, to_year))",
        params![id, name],
    )?;
    Ok(())
}

/// Sloučí místa `others` do `target` (uvnitř jednoho kroku historie, viz `merge_places`).
pub(crate) fn merge_into(
    conn: &Connection,
    target: i64,
    target_name: &str,
    others: &[i64],
) -> Result<(), StoreError> {
    for &o in others {
        let (name, kind, lat, lon, parent, note): MergedPlace = conn.query_row(
            "SELECT name, kind, lat, lon, parent, note FROM place WHERE id = ?1",
            [o],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )?;
        conn.execute(
            "UPDATE event SET place_id = ?1 WHERE place_id = ?2",
            [target, o],
        )?;
        conn.execute(
            "UPDATE place SET parent = ?1 WHERE parent = ?2 AND id <> ?1",
            [target, o],
        )?;
        // nadřazené místo převezme, jen pokud nevznikne smyčka
        let parent = parent.filter(|p| *p != target && !others.contains(p));
        conn.execute(
            "UPDATE place SET kind = coalesce(kind, ?2),
                         lat = CASE WHEN lat IS NULL OR lon IS NULL THEN ?3 ELSE lat END,
                         lon = CASE WHEN lat IS NULL OR lon IS NULL THEN ?4 ELSE lon END,
                         note = CASE WHEN coalesce(note,'') = '' THEN ?5
                                     WHEN coalesce(?5,'') = '' OR instr(note, ?5) > 0 THEN note
                                     ELSE note || char(10) || ?5 END
                     WHERE id = ?1",
            params![target, kind, lat, lon, note],
        )?;
        if let Some(p) = parent {
            let has_parent: bool = conn.query_row(
                "SELECT parent IS NOT NULL FROM place WHERE id = ?1",
                [target],
                |r| r.get(0),
            )?;
            if !has_parent && !ancestors(conn, p)?.contains(&target) {
                conn.execute("UPDATE place SET parent = ?2 WHERE id = ?1", [target, p])?;
            }
        }
        // další názvy varianty a její vlastní název
        conn.execute(
            "UPDATE place_name SET place_id = ?1 WHERE place_id = ?2",
            [target, o],
        )?;
        conn.execute("DELETE FROM place WHERE id = ?1", [o])?;
        if name != target_name {
            conn.execute(
                "INSERT INTO place_name (place_id, name) VALUES (?1, ?2)",
                params![target, name],
            )?;
        }
    }
    dedupe_names(conn, target, target_name)
}

fn find_place(conn: &Connection, name: &str) -> Result<Option<i64>, StoreError> {
    Ok(conn
        .query_row("SELECT id FROM place WHERE name = ?1", [name], |r| r.get(0))
        .optional()?)
}

fn place_name_of(conn: &Connection, id: i64) -> Result<String, StoreError> {
    conn.query_row("SELECT name FROM place WHERE id = ?1", [id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| StoreError::Invalid(tr!("places.no_place")))
}

/// Nadřazená místa (bez samotného místa), nejbližší první.
fn ancestors(conn: &Connection, id: i64) -> Result<Vec<i64>, StoreError> {
    let mut out = Vec::new();
    let mut next: Option<i64> = conn
        .query_row("SELECT parent FROM place WHERE id = ?1", [id], |r| r.get(0))
        .optional()?
        .flatten();
    while let Some(p) = next {
        if out.contains(&p) || out.len() > 50 {
            break;
        }
        out.push(p);
        next = conn
            .query_row("SELECT parent FROM place WHERE id = ?1", [p], |r| r.get(0))
            .optional()?
            .flatten();
    }
    Ok(out)
}
