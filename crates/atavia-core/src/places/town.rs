//! Obec, pod kterou místo patří: pro seskupení ve Správě míst a pro web („jen obce“).
//!
//! Obec se pozná (1) z nadřazeného místa („Leží v“), když to není stát, kraj ani okres;
//! (2) jinak z názvu: rozdělí se podle čárek a vezme se první část, kterou zná seznam
//! obcí, přednostně část bez čísla domu („Dykova 946, Hradec
//! Králové“ → Hradec Králové); název, který končí číslem domu, dá obec i bez seznamu
//! („Bratrouchov, č. 41“ → Bratrouchov); (3) jinak je místo samo sobě obcí.

use std::collections::HashMap;

use rusqlite::params;
use serde::Serialize;

use super::gazetteer::{is_known_town, is_place_name, split_house_number};
use super::{find_place, merge_into};
use crate::store::{Store, StoreError};

/// Druhy nadřazených míst, které obcí nejsou.
pub(super) const ABOVE_TOWN: [&str; 3] = ["country", "region", "district"];

/// Obec z názvu místa (bez ohledu na nadřazené místo), nebo `None`, když se nepozná.
pub fn town_of(name: &str) -> Option<String> {
    let parts: Vec<(String, bool)> = name
        .split(',')
        .map(|part| {
            let part = part.trim();
            match split_house_number(part) {
                Some((base, _)) => (base, true),
                None => (part.to_owned(), false),
            }
        })
        .collect();
    // nejdřív části bez čísla domu („Husova 5, Hořice“: ulice s číslem obcí není),
    // pak části, od kterých se číslo odřízlo („Lhota 12, okres Kladno“)
    for with_number in [false, true] {
        if let Some((base, _)) = parts
            .iter()
            .find(|(base, n)| *n == with_number && is_place_name(base) && is_known_town(base))
        {
            return Some(base.clone());
        }
    }
    // „Bratrouchov, č. 41“, „Samota 12“: název před číslem domu
    split_house_number(name)
        .map(|(base, _)| base)
        .filter(|b| is_place_name(b))
}

/// Obec místa ve Správě míst.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlaceTown {
    pub place: i64,
    /// Název obce (u místa, které se nepozná, jeho celý název).
    pub town: String,
    /// Obec určená nadřazeným místem (při přejmenování obce se mění jen ono).
    pub by_parent: bool,
}

/// Navržená změna názvu při přejmenování obce.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TownRename {
    pub place: i64,
    pub old: String,
    pub new: String,
    /// Místo s novým názvem už existuje: obě se sloučí.
    pub merge: bool,
}

impl Store {
    /// Obec každého místa rodokmenu.
    pub fn place_towns(&self) -> Result<Vec<PlaceTown>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, coalesce(kind, ''), parent FROM place")?;
        let rows: Vec<(i64, String, String, Option<i64>)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<Result<_, _>>()?;
        let by_id: HashMap<i64, (&str, &str)> = rows
            .iter()
            .map(|(id, name, kind, _)| (*id, (name.as_str(), kind.as_str())))
            .collect();
        Ok(rows
            .iter()
            .map(|(id, name, _, parent)| {
                let parent = parent
                    .and_then(|p| by_id.get(&p))
                    .filter(|(_, kind)| !ABOVE_TOWN.contains(kind));
                match parent {
                    Some((town, _)) => PlaceTown {
                        place: *id,
                        town: (*town).to_owned(),
                        by_parent: true,
                    },
                    None => PlaceTown {
                        place: *id,
                        town: town_of(name).unwrap_or_else(|| name.clone()),
                        by_parent: false,
                    },
                }
            })
            .collect())
    }

    /// Obec podle názvu místa (pro web: stránka Místa „jen obce“).
    pub fn place_town_names(&self) -> Result<HashMap<String, String>, StoreError> {
        let names: HashMap<i64, String> = self
            .conn
            .prepare("SELECT id, name FROM place")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(self
            .place_towns()?
            .into_iter()
            .filter_map(|t| Some((names.get(&t.place)?.clone(), t.town)))
            .collect())
    }

    /// Náhled přejmenování obce `town` na `new`: místa, jejichž název obsahuje obec,
    /// dostanou nový název („Husova 5, Hořice v Podkrkonoší“ → „Husova 5, Hořice“).
    /// Místa pod obcí jen podle nadřazeného místa se nemění (změní se to nadřazené).
    pub fn rename_town_preview(
        &self,
        town: &str,
        new: &str,
    ) -> Result<Vec<TownRename>, StoreError> {
        let new = new.trim();
        if new.is_empty() || new == town {
            return Ok(Vec::new());
        }
        let towns = self.place_towns()?;
        let mut names: HashMap<i64, String> = HashMap::new();
        {
            let mut stmt = self.conn.prepare("SELECT id, name FROM place")?;
            for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
                let (id, name) = row?;
                names.insert(id, name);
            }
        }
        let mut out: Vec<TownRename> = Vec::new();
        for t in &towns {
            let old = &names[&t.place];
            // samotná obec (i jako nadřazené místo ostatních) a místa s obcí v názvu
            let renamed = if old == town {
                Some(new.to_owned())
            } else if t.town == town && !t.by_parent {
                replace_town(old, town, new)
            } else {
                None
            };
            if let Some(name) = renamed.filter(|n| n != old) {
                out.push(TownRename {
                    place: t.place,
                    old: old.clone(),
                    new: name,
                    merge: false,
                });
            }
        }
        out.sort_by(|a, b| crate::web::data::cmp_cs(&a.old, &b.old));
        // sloučení: nový název už má jiné (nepřejmenované) místo, nebo vyjde u víc míst
        let renamed: std::collections::HashSet<i64> = out.iter().map(|r| r.place).collect();
        let mut seen: HashMap<String, usize> = HashMap::new();
        for r in &mut out {
            let taken = names
                .iter()
                .any(|(id, n)| *n == r.new && !renamed.contains(id));
            let count = seen.entry(r.new.clone()).or_default();
            r.merge = taken || *count > 0;
            *count += 1;
        }
        Ok(out)
    }

    /// Přejmenuje obec jedním krokem historie; místa, jejichž nový název už existuje, sloučí.
    pub fn rename_town(&mut self, town: &str, new: &str) -> Result<usize, StoreError> {
        let plan = self.rename_town_preview(town, new)?;
        if plan.is_empty() {
            return Ok(0);
        }
        let step = crate::tr!("history.town_rename", name = town, new = new.trim());
        self.edit(&step, |conn| {
            for r in &plan {
                match find_place(conn, &r.new)? {
                    Some(existing) if existing != r.place => {
                        merge_into(conn, existing, &r.new, &[r.place])?;
                    }
                    _ => {
                        conn.execute(
                            "UPDATE place SET name = ?2 WHERE id = ?1",
                            params![r.place, r.new],
                        )?;
                    }
                }
            }
            Ok(plan.len())
        })
    }
}

/// Nahradí v názvu místa část s obcí („Husova 5, Hořice v Podkrkonoší“), číslo domu zůstane.
fn replace_town(name: &str, town: &str, new: &str) -> Option<String> {
    let mut parts: Vec<String> = name.split(',').map(str::to_owned).collect();
    for part in &mut parts {
        let trimmed = part.trim();
        let base = split_house_number(trimmed).map_or_else(|| trimmed.to_owned(), |(b, _)| b);
        if base == town {
            let start = part.find(town)?;
            part.replace_range(start..start + town.len(), new);
            return Some(parts.join(","));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn town_from_name() {
        assert_eq!(
            town_of("Dykova 946, Hradec Králové").as_deref(),
            Some("Hradec Králové")
        );
        assert_eq!(
            town_of("Bratrouchov, č. 41").as_deref(),
            Some("Bratrouchov")
        );
        assert_eq!(town_of("Bratrouchov č. 71").as_deref(), Some("Bratrouchov"));
        assert_eq!(town_of("Lhota 12").as_deref(), Some("Lhota"));
        assert_eq!(town_of("Neznámá samota"), None);
    }

    #[test]
    fn replaces_town_part() {
        assert_eq!(
            replace_town(
                "Husova 5, Hořice v Podkrkonoší",
                "Hořice v Podkrkonoší",
                "Hořice"
            )
            .as_deref(),
            Some("Husova 5, Hořice")
        );
        assert_eq!(
            replace_town(
                "Bratrouchov, č. 41",
                "Bratrouchov",
                "Bratrouchov u Jilemnice"
            )
            .as_deref(),
            Some("Bratrouchov u Jilemnice, č. 41")
        );
        assert_eq!(replace_town("Praha", "Brno", "Ostrava"), None);
    }
}
