//! Uložená zobrazení stromů (v Ancestry 1 „zobrazení“): pojmenované plochy
//! s rozmístěnými boxy osob, komentáři a čarami. Rozmístění a vzhled ukládá
//! uživatelské rozhraní jako JSON, jádro je drží v souboru a zná vazby mezi
//! osobami, aby se spojnice kreslily samy.

use std::collections::BTreeSet;

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::edit::now_iso;
use crate::model::PersonId;
use crate::store::{Store, StoreError};
use crate::tree::{TreeFamily, TreeGraph, UNION_KIND_SQL};

pub type ViewId = i64;

/// Zobrazení v seznamu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewInfo {
    pub id: ViewId,
    pub name: String,
    pub changed_at: Option<String>,
    /// Počet osob v zobrazení.
    pub people: usize,
}

/// Celé zobrazení: `data` je rozmístění a vzhled ve formátu rozhraní.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedView {
    pub id: ViewId,
    pub name: String,
    pub data: serde_json::Value,
}

/// Tabulka zobrazení (schéma 2).
pub(crate) const VIEWS_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS tree_view (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL,
    data       TEXT NOT NULL,
    created_at TEXT,
    changed_at TEXT
);
";

/// Osoby uvedené v datech zobrazení (`boxes[].person`).
pub(crate) fn people_in(data: &serde_json::Value) -> BTreeSet<PersonId> {
    data.get("boxes")
        .and_then(|b| b.as_array())
        .map(|boxes| {
            boxes
                .iter()
                .filter_map(|b| b.get("person").and_then(|p| p.as_i64()))
                .collect()
        })
        .unwrap_or_default()
}

/// Odebere osobu ze všech zobrazení (při smazání osoby). Jinak by se do
/// zobrazení dostala nová osoba, která po ní dostane stejné číslo.
pub(crate) fn forget_person(
    conn: &rusqlite::Connection,
    person: PersonId,
) -> Result<(), StoreError> {
    let views: Vec<(ViewId, String)> = {
        let mut stmt = conn.prepare("SELECT id, data FROM tree_view")?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?
    };
    for (id, data) in views {
        let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&data) else {
            continue;
        };
        let Some(boxes) = value.get_mut("boxes").and_then(|b| b.as_array_mut()) else {
            continue;
        };
        let before = boxes.len();
        boxes.retain(|b| b.get("person").and_then(|p| p.as_i64()) != Some(person));
        if boxes.len() != before {
            conn.execute(
                "UPDATE tree_view SET data = ?2 WHERE id = ?1",
                params![id, value.to_string()],
            )?;
        }
    }
    Ok(())
}

impl Store {
    pub fn views(&self) -> Result<Vec<ViewInfo>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, changed_at, data FROM tree_view ORDER BY name COLLATE NOCASE, id",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let data: String = r.get(3)?;
                let people = serde_json::from_str(&data)
                    .map(|d| people_in(&d).len())
                    .unwrap_or(0);
                Ok(ViewInfo {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    changed_at: r.get(2)?,
                    people,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn view(&self, id: ViewId) -> Result<Option<SavedView>, StoreError> {
        let row: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT name, data FROM tree_view WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        Ok(row.map(|(name, data)| SavedView {
            id,
            name,
            data: serde_json::from_str(&data).unwrap_or(serde_json::Value::Null),
        }))
    }

    /// Uloží zobrazení (nové, je-li `id` prázdné). Vrací jeho číslo.
    pub fn save_view(
        &mut self,
        id: Option<ViewId>,
        name: &str,
        data: &serde_json::Value,
    ) -> Result<ViewId, StoreError> {
        let name = name.trim();
        let default_name = tr!("views.default_name");
        let name = if name.is_empty() {
            default_name.as_str()
        } else {
            name
        };
        let json = serde_json::to_string(data).expect("JSON jde serializovat");
        let label = if id.is_some() {
            tr!("history.edit_view")
        } else {
            tr!("history.new_view")
        };
        self.edit(&label, |c| {
            let now = now_iso();
            match id {
                Some(id) => {
                    let n = c.execute(
                        "UPDATE tree_view SET name = ?2, data = ?3, changed_at = ?4 WHERE id = ?1",
                        params![id, name, json, now],
                    )?;
                    if n == 0 {
                        return Err(StoreError::Invalid(tr!("views.missing")));
                    }
                    Ok(id)
                }
                None => {
                    c.execute(
                        "INSERT INTO tree_view (name, data, created_at, changed_at) VALUES (?1, ?2, ?3, ?3)",
                        params![name, json, now],
                    )?;
                    Ok(c.last_insert_rowid())
                }
            }
        })
    }

    pub fn rename_view(&mut self, id: ViewId, name: &str) -> Result<(), StoreError> {
        let name = name.trim().to_string();
        self.edit(&tr!("history.rename_view"), |c| {
            c.execute(
                "UPDATE tree_view SET name = ?2 WHERE id = ?1",
                params![id, name],
            )?;
            Ok(())
        })
    }

    pub fn delete_view(&mut self, id: ViewId) -> Result<(), StoreError> {
        self.edit(&tr!("history.delete_view"), |c| {
            c.execute("DELETE FROM tree_view WHERE id = ?1", [id])?;
            Ok(())
        })
    }

    /// Kopie zobrazení pod novým jménem.
    pub fn copy_view(&mut self, id: ViewId, name: &str) -> Result<ViewId, StoreError> {
        let view = self
            .view(id)?
            .ok_or_else(|| StoreError::Invalid(tr!("views.missing")))?;
        self.save_view(None, name, &view.data)
    }

    /// Osoby a vazby mezi nimi pro zobrazení: jen rodiny, které spojují aspoň
    /// dvě z daných osob, děti jen ty z daných osob.
    pub fn view_graph(&self, ids: &[PersonId]) -> Result<TreeGraph, StoreError> {
        let set: BTreeSet<PersonId> = ids.iter().copied().collect();
        let mut people = Vec::new();
        for &id in &set {
            if let Some(p) = self.person_ref(id)? {
                people.push(p);
            }
        }
        let present: BTreeSet<PersonId> = people.iter().map(|p| p.id).collect();
        let mut stmt = self.conn.prepare(&format!(
            "SELECT f.id, {UNION_KIND_SQL}, f.partner1, f.partner2,
                    (SELECT group_concat(person_id) FROM (SELECT person_id FROM family_child
                        WHERE family_id = f.id ORDER BY position, person_id)),
                    f.position1, f.position2
             FROM family f"
        ))?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<PersonId>>(2)?,
                r.get::<_, Option<PersonId>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
            ))
        })?;
        let mut families = Vec::new();
        for row in rows {
            let (id, kind, p1, p2, kids, position1, position2) = row?;
            let keep = |p: Option<PersonId>| p.filter(|p| present.contains(p));
            let (p1, p2) = (keep(p1), keep(p2));
            let children: Vec<PersonId> = kids
                .unwrap_or_default()
                .split(',')
                .filter_map(|s| s.parse().ok())
                .filter(|c| present.contains(c))
                .collect();
            let members = p1.iter().count() + p2.iter().count() + children.len();
            let links = (p1.is_some() || p2.is_some()) && (members >= 2);
            if links {
                families.push(TreeFamily {
                    id,
                    kind,
                    partner1: p1,
                    partner2: p2,
                    position1,
                    position2,
                    children,
                });
            }
        }
        Ok(TreeGraph {
            root: ids.first().copied().unwrap_or(0),
            people,
            families,
            more_ancestors: Vec::new(),
            more_descendants: Vec::new(),
            father_unknown: Vec::new(),
            both_parents: Vec::new(),
        })
    }
}

// ---- převod zobrazení z Ancestry 1 ----

/// Rozměry boxu osoby v rozhraní (viz `treeLayout.ts`), aby se převedené
/// boxy nepřekrývaly: boxy v Ancestry 1 byly menší.
const BOX_W: f64 = 176.0;
const BOX_H: f64 = 66.0;

/// Barva `TColor` (0x00BBGGRR) jako `#rrggbb`. Bílá a systémové barvy = bez barvy,
/// tmavé barvy se zesvětlí, aby text v boxu zůstal čitelný.
fn legacy_color(c: Option<i64>) -> Option<String> {
    let c = c?;
    if !(0..0x0100_0000).contains(&c) || c == 0xFF_FFFF {
        return None;
    }
    let (mut r, mut g, mut b) = (
        (c & 0xFF) as f64,
        ((c >> 8) & 0xFF) as f64,
        ((c >> 16) & 0xFF) as f64,
    );
    let lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
    if lum < 0.7 {
        let k = 0.65;
        r += (255.0 - r) * k;
        g += (255.0 - g) * k;
        b += (255.0 - b) * k;
    }
    Some(format!(
        "#{:02x}{:02x}{:02x}",
        r.round() as u8,
        g.round() as u8,
        b.round() as u8
    ))
}

/// Nejmenší kladný rozdíl mezi sousedními hodnotami (větší než `min`).
fn min_gap(mut v: Vec<i64>, min: i64) -> Option<i64> {
    v.sort_unstable();
    v.windows(2).map(|w| w[1] - w[0]).filter(|&d| d > min).min()
}

/// Barva písma, rámečku nebo čáry (`TColor`) jako `#rrggbb`. Černá (výchozí v Ancestry 1),
/// bílá a systémové barvy = výchozí vzhled; příliš světlé barvy by nebyly vidět.
fn legacy_ink(c: Option<i64>) -> Option<String> {
    let c = c?;
    if !(1..0x0100_0000).contains(&c) {
        return None;
    }
    let (r, g, b) = (c & 0xFF, (c >> 8) & 0xFF, (c >> 16) & 0xFF);
    let lum = (0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64) / 255.0;
    (lum < 0.85).then(|| format!("#{r:02x}{g:02x}{b:02x}"))
}

/// Data zobrazení ve formátu rozhraní ze zobrazení Ancestry 1.
///
/// `related` jsou dvojice čísel osob, které spojuje přímá vazba (rodič – dítě, partneři):
/// čáry mezi nimi kreslí Atavia 2 sama, takže se z Ancestry 1 přebírají jen ostatní
/// (ručně přidané) čáry mezi boxy a komentáři. Čáry ke spojnicím a svatbám vytvářel
/// Ancestry 1 sám při stavbě stromu a nahrazují je automatické spojnice.
pub(crate) fn legacy_view_data(
    view: &crate::legacy::LegacyView,
    ids: &std::collections::HashMap<i64, PersonId>,
    related: &std::collections::HashSet<(i64, i64)>,
) -> serde_json::Value {
    use crate::legacy::LegacyLineShape;
    // měřítko podle nejbližších boxů v řádku a nejbližších řádků
    let mut rows: std::collections::BTreeMap<i64, Vec<i64>> = Default::default();
    for b in &view.boxes {
        rows.entry(b.y / 8).or_default().push(b.x);
    }
    let dx = rows.values().filter_map(|xs| min_gap(xs.clone(), 8)).min();
    let dy = min_gap(view.boxes.iter().map(|b| b.y).collect(), 8);
    let sx = dx.map_or(1.0, |d| ((BOX_W + 18.0) / d as f64).clamp(1.0, 4.0));
    let sy = dy.map_or(1.0, |d| ((BOX_H + 40.0) / d as f64).clamp(1.0, 4.0));
    let pos = |x: i64, y: i64| ((x as f64 * sx).round(), (y as f64 * sy).round());

    /// Konec čáry: klíč v novém zobrazení, poloha v Ancestry 1 a osoba (u boxu).
    struct End {
        key: String,
        old: (i64, i64),
        new: (f64, f64),
        person: Option<i64>,
    }
    let mut ends: std::collections::HashMap<i64, End> = Default::default();

    let mut seen = BTreeSet::new();
    let mut boxes = Vec::new();
    for (i, b) in view.boxes.iter().enumerate() {
        let Some(&person) = ids.get(&b.person) else {
            continue;
        };
        if !seen.insert(person) {
            continue;
        }
        let (x, y) = pos(b.x, b.y);
        let key = format!("b{i}");
        let mut v = serde_json::json!({"key": key, "person": person, "x": x, "y": y});
        if let Some(c) = legacy_color(b.background) {
            v["color"] = c.into();
        }
        if let Some(c) = legacy_ink(b.border) {
            v["border"] = c.into();
        }
        if let Some(c) = legacy_ink(b.font_color) {
            v["ink"] = c.into();
        }
        if b.bold {
            v["bold"] = true.into();
        }
        if b.italic {
            v["italic"] = true.into();
        }
        if let Some(id) = b.id {
            ends.insert(
                id,
                End {
                    key,
                    old: (b.x, b.y),
                    new: (x, y),
                    person: Some(b.person),
                },
            );
        }
        boxes.push(v);
    }
    let comments: Vec<_> = view
        .comments
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let (x, y) = pos(c.x, c.y);
            let key = format!("c{i}");
            if let Some(id) = c.id {
                ends.insert(
                    id,
                    End {
                        key: key.clone(),
                        old: (c.x, c.y),
                        new: (x, y),
                        person: None,
                    },
                );
            }
            let mut v = serde_json::json!({"key": key, "text": c.lines.join("\n"), "x": x, "y": y});
            if let Some(col) = legacy_color(c.background) {
                v["color"] = col.into();
            }
            v
        })
        .collect();

    let mut lines = Vec::new();
    let mut drawn = BTreeSet::new();
    for (i, l) in view.lines.iter().enumerate() {
        let (Some(a), Some(b)) = (ends.get(&l.entity1), ends.get(&l.entity2)) else {
            continue;
        };
        if a.key == b.key || !drawn.insert((a.key.clone(), b.key.clone())) {
            continue;
        }
        if let (Some(p), Some(q)) = (a.person, b.person)
            && (related.contains(&(p, q)) || related.contains(&(q, p)))
        {
            continue;
        }
        let shape = match l.shape {
            LegacyLineShape::Straight => "straight",
            LegacyLineShape::Elbow => "elbow",
            LegacyLineShape::DoubleVertical => "vh",
            LegacyLineShape::DoubleHorizontal => "hv",
        };
        let mut v =
            serde_json::json!({"key": format!("l{i}"), "from": a.key, "to": b.key, "shape": shape});
        if let Some(c) = legacy_ink(l.color) {
            v["color"] = c.into();
        }
        // zlom ve stejném poměru mezi konci jako v Ancestry 1
        if let Some(at) = l.at {
            let (o1, o2, n1, n2, half) = match l.shape {
                LegacyLineShape::DoubleVertical => {
                    (a.old.1, b.old.1, a.new.1, b.new.1, BOX_H / 2.0)
                }
                LegacyLineShape::DoubleHorizontal => {
                    (a.old.0, b.old.0, a.new.0, b.new.0, BOX_W / 2.0)
                }
                _ => (0, 0, 0.0, 0.0, 0.0),
            };
            if o1 != o2 {
                let t = (at - o1) as f64 / (o2 - o1) as f64;
                v["at"] = (n1 + (n2 - n1) * t + half).round().into();
            }
        }
        lines.push(v);
    }

    let mut data = serde_json::json!({
        "version": 1,
        "boxes": boxes,
        "comments": comments,
        "options": {"lines": "square"},
    });
    if !lines.is_empty() {
        data["lines"] = lines.into();
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_file_gets_views_table() {
        let dir = std::env::temp_dir().join(format!("anc-views-mig-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("stary.atavia");
        {
            let s = Store::open(&path).unwrap();
            s.conn.execute_batch("DROP TABLE tree_view").unwrap();
            s.conn.pragma_update(None, "user_version", 1).unwrap();
        }
        let mut s = Store::open(&path).unwrap();
        let v: i64 = s
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, crate::store::SCHEMA_VERSION);
        s.save_view(None, "Nové", &serde_json::json!({})).unwrap();
        assert_eq!(s.views().unwrap().len(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }
}
