//! V čem se záloha liší od dnešního rodokmenu: kolik osob, snímků a pramenů v ní chybí nebo
//! je navíc a kolik osob je jinak zapsaných.
//!
//! Z každého stavu se udělá otisk (`Snapshot`): jedno číslo za osobu se vším, co k ní patří.
//! Porovnávají se jen otisky, takže i desítky záloh velkého rodokmenu jsou hotové rychle.
//! Otisky platí jen v běžícím programu, nikam se neukládají.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::Serialize;

use crate::model::PersonId;
use crate::safety::{is_encrypted, unlock};
use crate::store::{APPLICATION_ID, Store, StoreError};

/// Údaje v tabulce `meta`, které zapisuje uživatel (ostatní si vede program sám).
const META: &[&str] = &[
    "name",
    "author",
    "created",
    "coworkers",
    "note",
    "home_person",
    "timeline_events",
];

/// Tabulky, které se neporovnávají: deník změn, odvozené údaje a pomocná čísla.
/// Každá další tabulka rodokmenu patří sem, nebo do `Snapshot::read` (hlídá test).
#[cfg(test)]
const LEFT_OUT: &[&str] = &[
    "change_log",
    "citation_upload",
    "media_focus",
    "media_original",
    "media_uid",
    "used_number",
    crate::notice::NOTICE_TABLE,
];

/// Kolik záznamů je v záloze méně a kolik více než dnes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Count {
    /// Dnes jsou, v záloze chybí.
    pub missing: usize,
    /// V záloze jsou, dnes už ne.
    pub extra: usize,
}

impl Count {
    fn of<K: Eq + Hash, V>(now: &HashMap<K, V>, old: &HashMap<K, V>) -> Self {
        Count {
            missing: now.keys().filter(|k| !old.contains_key(k)).count(),
            extra: old.keys().filter(|k| !now.contains_key(k)).count(),
        }
    }

    fn is_empty(&self) -> bool {
        *self == Count::default()
    }
}

/// V čem se záloha liší od dnešního rodokmenu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct BackupDiff {
    pub people: Count,
    /// Osoby, které jsou v obou stavech, ale mají jiné údaje.
    pub changed: usize,
    /// Fotky, dokumenty a soubory.
    pub media: Count,
    pub sources: Count,
    /// Liší se i něco dalšího: místo, popis fotky, pramen, skupina, uložený strom. Pořadí
    /// a seznam míst se sem počítají, jen když jinak rozdíl není (mění se samy s osobami).
    pub other: bool,
}

/// Otisk stavu rodokmenu.
#[derive(Debug, Default)]
pub struct Snapshot {
    people: HashMap<PersonId, Print>,
    media: HashMap<i64, u64>,
    sources: HashMap<i64, u64>,
    places: HashMap<i64, u64>,
    /// Skupiny, uložené stromy a údaje o rodokmenu.
    rest: u64,
    /// Pořadí dětí a svazků.
    order: u64,
}

/// Otisk osoby.
#[derive(Debug, Default)]
struct Print {
    own: u64,
    /// Rodiče a partneři s tím, co ke vztahu patří. Zvlášť, aby se osoba nepočítala jako
    /// upravená, když přibyl nebo zmizel jen její příbuzný.
    links: Vec<(PersonId, u64)>,
}

impl Store {
    /// Kolik řádků zapsalo spojení od otevření; beze změny platí i dřívější otisk.
    pub fn write_count(&self) -> u64 {
        self.conn.total_changes()
    }
}

fn hash_of(value: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

fn add(sum: &mut u64, value: u64) {
    *sum = sum.wrapping_add(value);
}

/// Otisk hodnoty; prázdná hodnota nedá nic. Sloupec, který starší záloha ještě nemá, tak
/// vyjde stejně jako nevyplněný.
fn cell(column: u64, value: ValueRef) -> u64 {
    match value {
        ValueRef::Null | ValueRef::Integer(0) | ValueRef::Text(b"") | ValueRef::Blob(b"") => 0,
        ValueRef::Integer(v) => hash_of((column, v)),
        ValueRef::Real(v) => hash_of((column, v.to_bits())),
        ValueRef::Text(v) | ValueRef::Blob(v) => hash_of((column, v)),
    }
}

fn has_table(conn: &Connection, table: &str) -> Result<bool, StoreError> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
        [table],
        |r| r.get(0),
    )?)
}

/// Projde řádky tabulky: `each` dostane čísla ze sloupců `keys` a otisk ostatních sloupců
/// kromě `skip`. Tabulka, kterou starší záloha nemá, je prázdná.
fn rows<const N: usize>(
    conn: &Connection,
    table: &str,
    keys: [&str; N],
    skip: &[&str],
    mut each: impl FnMut([Option<i64>; N], u64),
) -> Result<(), StoreError> {
    if !has_table(conn, table)? {
        return Ok(());
    }
    let mut stmt = conn.prepare(&format!("SELECT * FROM {table}"))?;
    let names: Vec<String> = stmt.column_names().into_iter().map(String::from).collect();
    let keys = keys.map(|k| names.iter().position(|n| n == k));
    let hashed: Vec<(usize, u64)> = names
        .iter()
        .enumerate()
        .filter(|(i, n)| !keys.contains(&Some(*i)) && !skip.contains(&n.as_str()))
        .map(|(i, n)| (i, hash_of(n)))
        .collect();
    let mut found = stmt.query([])?;
    while let Some(row) = found.next()? {
        let mut ids = [None; N];
        for (id, column) in ids.iter_mut().zip(keys) {
            if let Some(column) = column {
                *id = row.get(column)?;
            }
        }
        let mut sum = 0;
        for &(i, column) in &hashed {
            add(&mut sum, cell(column, row.get_ref(i)?));
        }
        // součet se ještě promíchá, aby se hodnoty dvou řádků nedaly prohodit
        each(ids, hash_of((table, sum)));
    }
    Ok(())
}

/// Otisky připojené k záznamu s daným číslem (podrobnosti události, snímky citace …).
type Parts = HashMap<i64, u64>;

fn attach(parts: &mut Parts, id: Option<i64>, value: u64) {
    if let Some(id) = id {
        add(parts.entry(id).or_default(), value);
    }
}

fn with(parts: &Parts, id: Option<i64>, own: u64) -> u64 {
    let extra = id.and_then(|id| parts.get(&id)).copied().unwrap_or(0);
    hash_of((own, extra))
}

impl Snapshot {
    /// Otisk otevřeného rodokmenu.
    pub fn of(store: &Store) -> Result<Self, StoreError> {
        Self::read(&store.conn)
    }

    /// Otisk zálohy. Soubor se jen čte a nic se v něm nedoplňuje ani neověřuje.
    pub fn of_backup(path: &Path, password: Option<&str>) -> Result<Self, StoreError> {
        let open = || crate::sqlite::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY);
        let conn = if is_encrypted(path) {
            let password = password.ok_or(StoreError::PasswordRequired)?;
            unlock(&open, password)?.0
        } else {
            open()?
        };
        let app_id: i32 = conn.pragma_query_value(None, "application_id", |r| r.get(0))?;
        if app_id != APPLICATION_ID {
            return Err(StoreError::NotAtavia);
        }
        Self::read(&conn)
    }

    fn read(conn: &Connection) -> Result<Self, StoreError> {
        let mut out = Snapshot::default();
        // pramen u události nebo osoby i s obrázky
        let mut images = Parts::new();
        rows(
            conn,
            "citation_image",
            ["citation_id"],
            &["id"],
            |[c], h| {
                attach(&mut images, c, h);
            },
        )?;
        let (mut by_event, mut by_person) = (Parts::new(), Parts::new());
        let keys = ["id", "event_id", "person_id"];
        rows(conn, "citation", keys, &["share_id"], |[id, e, p], h| {
            let h = with(&images, id, h);
            attach(&mut by_event, e, h);
            attach(&mut by_person, p, h);
        })?;
        rows(conn, "event_detail", ["event_id"], &["id"], |[e], h| {
            attach(&mut by_event, e, h);
        })?;
        // datum je celé v date_text, zbylé dva sloupce jsou z něj odvozené
        let mut by_family = Parts::new();
        let keys = ["id", "person_id", "family_id"];
        let derived = ["date_json", "sort_key"];
        rows(conn, "event", keys, &derived, |[id, p, f], h| {
            let h = with(&by_event, id, h);
            attach(&mut by_person, p, h);
            attach(&mut by_family, f, h);
        })?;
        for table in ["person_name", "person_attribute", "note", "source_search"] {
            rows(conn, table, ["person_id"], &["id"], |[p], h| {
                attach(&mut by_person, p, h);
            })?;
        }
        for table in ["media_link", "group_member"] {
            rows(conn, table, ["person_id"], &[], |[p], h| {
                attach(&mut by_person, p, h);
            })?;
        }
        let mut links: HashMap<PersonId, Vec<(PersonId, u64)>> = HashMap::new();
        out.families(conn, &by_family, &mut by_person, &mut links)?;
        let keys = ["child_id", "parent_id"];
        rows(conn, "parent_unverified", keys, &[], |[c, p], h| {
            if let (Some(c), Some(p)) = (c, p) {
                links.entry(c).or_default().push((p, h));
            }
        })?;
        let people = &mut out.people;
        let stamps = ["created_at", "changed_at"];
        rows(conn, "person", ["id"], &stamps, |[id], h| {
            if let Some(key) = id {
                let own = with(&by_person, id, h);
                let links = links.remove(&key).unwrap_or_default();
                people.insert(key, Print { own, links });
            }
        })?;
        out.media = media(conn)?;
        rows(conn, "source", ["id"], &[], |[id], h| {
            attach(&mut out.sources, id, h);
        })?;
        let mut names = Parts::new();
        rows(conn, "place_name", ["place_id"], &["id"], |[p], h| {
            attach(&mut names, p, h);
        })?;
        rows(conn, "place", ["id"], &[], |[id], h| {
            attach(&mut out.places, id, with(&names, id, h));
        })?;
        rows(conn, "person_group", [], &[], |[], h| add(&mut out.rest, h))?;
        rows(conn, "record_main", [], &["share_id"], |[], h| {
            add(&mut out.order, h);
        })?;
        rows(conn, "tree_view", [], &stamps, |[], h| {
            add(&mut out.rest, h);
        })?;
        for key in META {
            let value: Option<String> = conn
                .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
                .optional()?;
            if let Some(value) = value {
                add(&mut out.rest, hash_of((key, value)));
            }
        }
        Ok(out)
    }

    /// Partneři a rodiče. Číslo rodiny se po smazání může použít znovu, proto rozhodují
    /// osoby v ní.
    fn families(
        &mut self,
        conn: &Connection,
        events: &Parts,
        by_person: &mut Parts,
        links: &mut HashMap<PersonId, Vec<(PersonId, u64)>>,
    ) -> Result<(), StoreError> {
        let mut parents: HashMap<i64, [Option<PersonId>; 2]> = HashMap::new();
        let keys = ["id", "partner1", "partner2"];
        let positions = ["position1", "position2"];
        rows(conn, "family", keys, &positions, |[id, a, b], h| {
            let h = with(events, id, h);
            match (a, b) {
                (Some(a), Some(b)) => {
                    links.entry(a).or_default().push((b, h));
                    links.entry(b).or_default().push((a, h));
                }
                // svazek s neznámým partnerem je údaj osoby, jen když v něm něco stojí
                (Some(p), None) | (None, Some(p))
                    if id.is_some_and(|f| events.contains_key(&f)) =>
                {
                    attach(by_person, Some(p), h);
                }
                _ => {}
            }
            if let Some(id) = id {
                parents.insert(id, [a, b]);
            }
        })?;
        // pořadí svazků a dětí
        rows(conn, "family", [], &["id", "kind"], |[], h| {
            add(&mut self.order, h);
        })?;
        rows(conn, "family_child", [], &[], |[], h| {
            add(&mut self.order, h);
        })?;
        let mut stmt = conn.prepare(
            if crate::store::has_column(conn, "family_child", "other_parent")? {
                "SELECT family_id, person_id, relation, other_parent, other_relation FROM family_child"
            } else {
                "SELECT family_id, person_id, relation, NULL, NULL FROM family_child"
            },
        )?;
        let mut found = stmt.query([])?;
        while let Some(r) = found.next()? {
            let child: PersonId = r.get(1)?;
            let relation: String = r.get(2)?;
            let (other, other_relation): (Option<PersonId>, Option<String>) =
                (r.get(3)?, r.get(4)?);
            for parent in parents.get(&r.get(0)?).into_iter().flatten().flatten() {
                let own = other_relation
                    .as_ref()
                    .filter(|_| other == Some(*parent))
                    .unwrap_or(&relation);
                links
                    .entry(child)
                    .or_default()
                    .push((*parent, hash_of(("parent", own))));
            }
        }
        Ok(())
    }

    /// V čem se záloha `old` liší od tohoto (dnešního) stavu.
    pub fn compare(&self, old: &Snapshot) -> BackupDiff {
        let edited = |now: &Parts, old: &Parts| {
            now.iter()
                .any(|(id, h)| old.get(id).is_some_and(|before| before != h))
        };
        let changed = self
            .people
            .iter()
            .filter(|(id, now)| {
                old.people.get(id).is_some_and(|before| {
                    now.own != before.own
                        || now.kept_links(&old.people) != before.kept_links(&self.people)
                })
            })
            .count();
        let mut diff = BackupDiff {
            people: Count::of(&self.people, &old.people),
            changed,
            media: Count::of(&self.media, &old.media),
            sources: Count::of(&self.sources, &old.sources),
            other: self.rest != old.rest
                || edited(&self.media, &old.media)
                || edited(&self.sources, &old.sources)
                || edited(&self.places, &old.places),
        };
        if diff == BackupDiff::default() {
            diff.other =
                self.order != old.order || !Count::of(&self.places, &old.places).is_empty();
        }
        diff
    }
}

impl Print {
    /// Vztahy jen k osobám, které jsou i ve druhém stavu.
    fn kept_links(&self, other: &HashMap<PersonId, Print>) -> u64 {
        self.links
            .iter()
            .filter(|(p, _)| other.contains_key(p))
            .fold(0, |sum, link| sum.wrapping_add(hash_of(link)))
    }
}

/// Fotky a soubory. Obsah se nečte, stačí jeho velikost; běžná záloha ho má uložený zvlášť
/// (tabulka `backup_media`, viz `safety.rs`).
fn media(conn: &Connection) -> Result<Parts, StoreError> {
    let mut out = Parts::new();
    let mut aside = HashSet::new();
    let size = hash_of("size");
    if has_table(conn, "backup_media")? {
        let mut stmt = conn.prepare("SELECT media_id, size FROM backup_media")?;
        let mut found = stmt.query([])?;
        while let Some(r) = found.next()? {
            let (id, bytes): (i64, i64) = (r.get(0)?, r.get(1)?);
            attach(&mut out, Some(id), hash_of((size, bytes)));
            aside.insert(id);
        }
    }
    let mut stmt = conn.prepare(
        "SELECT id, length(data), kind, title, year, comment, file_type, linked_path FROM media",
    )?;
    let columns = stmt.column_count();
    let mut found = stmt.query([])?;
    while let Some(r) = found.next()? {
        let id: i64 = r.get(0)?;
        if let Some(bytes) = r.get::<_, Option<i64>>(1)?.filter(|_| !aside.contains(&id)) {
            attach(&mut out, Some(id), hash_of((size, bytes)));
        }
        let mut sum = 0;
        for i in 2..columns {
            add(&mut sum, cell(i as u64, r.get_ref(i)?));
        }
        attach(&mut out, Some(id), hash_of(sum));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nová tabulka nesmí z porovnání potichu vypadnout.
    #[test]
    fn every_table_is_compared_or_left_out() {
        let code = include_str!("backup_diff.rs");
        let code = &code[..code.find("mod tests").unwrap()];
        let store = Store::in_memory().unwrap();
        let mut stmt = store
            .conn
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            )
            .unwrap();
        let tables: Vec<String> = stmt
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        for table in tables {
            assert!(
                LEFT_OUT.contains(&table.as_str())
                    || code.contains(&format!("\"{table}\""))
                    || code.contains(&format!("FROM {table} "))
                    || code.contains(&format!("FROM {table}\"")),
                "tabulka {table} se neporovnává"
            );
        }
    }
}
