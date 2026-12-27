//! Údaje míst v GEDCOM: souřadnice (`PLAC` › `MAP` › `LATI`/`LONG`), poznámka (`PLAC` › `NOTE`)
//! a jiné názvy (7.0 `TRAN` s `LANG`, v 5.5.1 vlastní značka `_TRAN`).

use std::collections::HashMap;

use rusqlite::{Connection, params};

use crate::gedcom::Node;
use crate::store::StoreError;

/// Souřadnice, poznámka a jiné názvy jednoho místa.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct PlaceDetails {
    pub coords: Option<(f64, f64)>,
    /// Jiné názvy s jazykem (BCP 47, může být prázdný).
    pub names: Vec<(String, String)>,
    pub note: String,
}

impl PlaceDetails {
    fn is_empty(&self) -> bool {
        self.coords.is_none() && self.names.is_empty() && self.note.is_empty()
    }
}

/// Údaje míst rodokmenu podle názvu (jen místa, která nějaké mají).
pub(crate) fn load(conn: &Connection) -> Result<HashMap<String, PlaceDetails>, StoreError> {
    let mut out: HashMap<String, PlaceDetails> = HashMap::new();
    let mut stmt =
        conn.prepare("SELECT name, lat, lon FROM place WHERE lat IS NOT NULL AND lon IS NOT NULL")?;
    for row in stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, f64>(1)?,
            r.get::<_, f64>(2)?,
        ))
    })? {
        let (name, lat, lon) = row?;
        out.entry(name).or_default().coords = Some((lat, lon));
    }
    let mut stmt = conn.prepare(
        "SELECT p.name, n.name, coalesce(n.lang, '') FROM place_name n
         JOIN place p ON p.id = n.place_id ORDER BY n.place_id, n.rowid",
    )?;
    for row in stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
        ))
    })? {
        let (place, name, lang) = row?;
        if !name.trim().is_empty() {
            out.entry(place).or_default().names.push((name, lang));
        }
    }
    let mut stmt =
        conn.prepare("SELECT name, note FROM place WHERE trim(coalesce(note, '')) <> ''")?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (name, note) = row?;
        out.entry(name).or_default().note = note.trim().to_string();
    }
    Ok(out)
}

/// Souřadnice ve tvaru GEDCOM: `N49.195`, `E16.6068`.
pub(crate) fn format_coord(value: f64, positive: char, negative: char) -> String {
    let dir = if value < 0.0 { negative } else { positive };
    let mut num = format!("{:.6}", value.abs());
    while num.ends_with('0') {
        num.pop();
    }
    if num.ends_with('.') {
        num.pop();
    }
    format!("{dir}{num}")
}

/// Přečte souřadnici GEDCOM (`N49.195`, `S12.5`, `W3`, nebo jen číslo).
pub(crate) fn parse_coord(text: &str, positive: char, negative: char) -> Option<f64> {
    let t = text.trim().replace(',', ".");
    let mut chars = t.chars();
    let first = chars.next()?.to_ascii_uppercase();
    let (sign, num) = if first == positive {
        (1.0, chars.as_str())
    } else if first == negative {
        (-1.0, chars.as_str())
    } else {
        (1.0, t.as_str())
    };
    let v: f64 = num.trim().parse().ok()?;
    v.is_finite().then_some(sign * v)
}

/// Údaje jednoho řádku PLAC. `text` vrátí znění poznámky (i odkazem na záznam).
fn details_of(plac: &Node, text: &dyn Fn(&Node) -> String) -> PlaceDetails {
    let mut d = PlaceDetails::default();
    if let Some(map) = plac.child("MAP") {
        let lat = parse_coord(map.value_of("LATI"), 'N', 'S');
        let lon = parse_coord(map.value_of("LONG"), 'E', 'W');
        if let (Some(lat), Some(lon)) = (lat, lon)
            && lat.abs() <= 90.0
            && lon.abs() <= 180.0
        {
            d.coords = Some((lat, lon));
        }
    }
    for tran in plac
        .children
        .iter()
        .filter(|c| c.tag == "TRAN" || c.tag == "_TRAN")
    {
        let name = tran.value.trim();
        if !name.is_empty() {
            d.names
                .push((name.to_string(), tran.value_of("LANG").trim().to_string()));
        }
    }
    for n in plac
        .children
        .iter()
        .filter(|c| c.tag == "NOTE" || c.tag == "SNOTE")
    {
        add_note(&mut d.note, &text(n));
    }
    d
}

/// Připíše poznámku, pokud v dosavadní ještě není.
fn add_note(note: &mut String, text: &str) {
    let text = text.trim();
    if text.is_empty() || note.contains(text) {
        return;
    }
    if text.contains(note.as_str()) {
        note.clear();
    }
    if !note.is_empty() {
        note.push('\n');
    }
    note.push_str(text);
}

/// Projde všechny záznamy a posbírá údaje míst podle názvu (první souřadnice vyhrávají,
/// jiné názvy a poznámky se slučují bez opakování).
pub(crate) fn collect(
    records: &[Node],
    text: &dyn Fn(&Node) -> String,
) -> HashMap<String, PlaceDetails> {
    fn walk(node: &Node, text: &dyn Fn(&Node) -> String, out: &mut HashMap<String, PlaceDetails>) {
        if node.tag == "PLAC" {
            let name = node.value.trim();
            let d = details_of(node, text);
            if !name.is_empty() && !d.is_empty() {
                let e = out.entry(name.to_string()).or_default();
                if e.coords.is_none() {
                    e.coords = d.coords;
                }
                add_note(&mut e.note, &d.note);
                for n in d.names {
                    if !e.names.iter().any(|(m, _)| m == &n.0) {
                        e.names.push(n);
                    }
                }
            }
        }
        for c in &node.children {
            walk(c, text, out);
        }
    }
    let mut out = HashMap::new();
    for r in records {
        walk(r, text, &mut out);
    }
    out
}

/// Zapíše posbírané údaje k založeným místům (podle názvu → id).
pub(crate) fn apply(
    conn: &Connection,
    places: &HashMap<String, i64>,
    details: &HashMap<String, PlaceDetails>,
) -> Result<(), StoreError> {
    for (name, d) in details {
        let Some(&id) = places.get(name) else {
            continue;
        };
        if let Some((lat, lon)) = d.coords {
            conn.execute(
                "UPDATE place SET lat = ?2, lon = ?3 WHERE id = ?1 AND lat IS NULL",
                params![id, lat, lon],
            )?;
        }
        if !d.note.is_empty() {
            conn.execute(
                "UPDATE place SET note = ?2 WHERE id = ?1 AND trim(coalesce(note, '')) = ''",
                params![id, d.note],
            )?;
        }
        for (alt, lang) in &d.names {
            if alt == name {
                continue;
            }
            conn.execute(
                "INSERT INTO place_name (place_id, name, lang)
                 SELECT ?1, ?2, nullif(?3, '') WHERE NOT EXISTS
                   (SELECT 1 FROM place_name WHERE place_id = ?1 AND name = ?2)",
                params![id, alt, lang],
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_roundtrip() {
        assert_eq!(format_coord(49.195, 'N', 'S'), "N49.195");
        assert_eq!(format_coord(-3.0, 'E', 'W'), "W3");
        assert_eq!(parse_coord("N49.195", 'N', 'S'), Some(49.195));
        assert_eq!(parse_coord("w3", 'E', 'W'), Some(-3.0));
        assert_eq!(parse_coord("16,5", 'E', 'W'), Some(16.5));
        assert_eq!(parse_coord("", 'E', 'W'), None);
        assert_eq!(parse_coord("Nx", 'N', 'S'), None);
    }
}
