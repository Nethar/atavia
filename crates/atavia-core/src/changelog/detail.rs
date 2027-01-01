//! Co přesně úprava změnila: dvojice stará a nová hodnota údaje, pro rozbalený řádek
//! v Historii změn („narození: 1850 → 12.3.1851“).
//!
//! Hodnoty se berou ze sady změn, kterou úprava stejně vytváří pro Zpět a Znovu. Formulář osoby
//! své řádky maže a zapisuje znovu, proto se stejné staré a nové řádky nejdřív vyruší.
//! Ukládají se kódy a holé hodnoty, popisky doplní okno ve zvoleném jazyce.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use rusqlite::hooks::Action;
use rusqlite::session::ChangesetIter;
use rusqlite::types::{Value, ValueRef};
use rusqlite::{Connection, OptionalExtension, params_from_iter};
use serde::{Deserialize, Serialize};

use crate::model::{FamilyId, Name, PersonId};
use crate::store::{Store, StoreError, name_kind_from};

/// Kolik změněných údajů se u jedné úpravy uloží; zbytek se jen spočítá.
pub const ITEM_LIMIT: usize = 60;
/// Úprava s víc řádky (spojení rodokmenů, hromadné změny) se nerozebírá.
const ROW_LIMIT: usize = 2000;
/// Větší sada změn jsou hlavně vkládané soubory, ty se nečtou.
const BYTE_LIMIT: usize = 16 * 1024 * 1024;
/// Nejdelší uložená hodnota (znaků) a kolik textu zůstane před místem změny v poznámce.
const TEXT_LIMIT: usize = 240;
const CONTEXT: usize = 40;

/// Podrobnosti úpravy.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChangeDetail {
    pub items: Vec<ChangeItem>,
    /// Kolik dalších údajů se změnilo (nad [`ITEM_LIMIT`]).
    #[serde(skip_serializing_if = "is_zero")]
    pub more: usize,
    /// Úprava byla tak velká, že se podrobnosti neukládají.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub large: bool,
    /// Souhrn velké úpravy, která se nevypisuje.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub people: Option<PeopleCount>,
}

/// Kolika osob se velká úprava týkala.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PeopleCount {
    pub added: usize,
    pub changed: usize,
    pub removed: usize,
}

/// Jeden změněný údaj. Chybí-li `old`, údaj přibyl; chybí-li `new`, zmizel.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChangeItem {
    /// Čí údaj to je: osoba, dvojice, místo, pramen nebo soubor.
    pub who: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person: Option<PersonId>,
    /// Oblast: `name`, `person`, `event`, `detail`, `attribute`, `note`, `parents` …
    pub what: String,
    /// Upřesnění oblasti (druh jména nebo události).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub field: String,
    /// Uživatelův název vlastního údaje.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new: Option<String>,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // podpis určuje serde
fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// Čtené tabulky: klíč a sloupce, které mají pro uživatele význam.
const TABLES: &[(&str, &[&str], &[&str])] = &[
    (
        "person",
        &["id"],
        &[
            "sex",
            "living",
            "locked",
            "father_unknown",
            "portrait_media_id",
        ],
    ),
    (
        "person_name",
        &["id"],
        &[
            "person_id",
            "kind",
            "given",
            "surname",
            "prefix_title",
            "suffix_title",
        ],
    ),
    ("person_attribute", &["id"], &["person_id", "kind", "value"]),
    ("note", &["id"], &["person_id", "kind", "text"]),
    (
        "event",
        &["id"],
        &[
            "kind",
            "person_id",
            "family_id",
            "date_text",
            "place_id",
            "description",
            "unverified",
            "verify_note",
        ],
    ),
    ("event_detail", &["id"], &["event_id", "kind", "value"]),
    ("family", &["id"], &["kind", "partner1", "partner2"]),
    (
        "family_child",
        &["family_id", "person_id"],
        &["relation", "other_parent", "other_relation"],
    ),
    ("parent_unverified", &["child_id", "parent_id"], &[]),
    ("person_group", &["id"], &["name"]),
    ("group_member", &["group_id", "person_id"], &[]),
    (
        "citation",
        &["id"],
        &["source_id", "event_id", "person_id", "page", "url", "note"],
    ),
    (
        "source",
        &["id"],
        &[
            "title",
            "author",
            "repository",
            "call_number",
            "volume",
            "url",
            "note",
        ],
    ),
    (
        "source_search",
        &["id"],
        &["person_id", "source_id", "extent", "state"],
    ),
    ("place", &["id"], &["name", "lat", "lon", "note"]),
    ("place_name", &["id"], &["place_id", "name"]),
    ("media", &["id"], &["kind", "title", "year", "comment"]),
    ("media_link", &["media_id", "person_id"], &[]),
];

/// Řádek tabulky (jen sloupce z [`TABLES`]).
#[derive(Debug, Clone, Default, PartialEq)]
struct Row(BTreeMap<&'static str, Value>);

impl Row {
    fn int(&self, column: &str) -> Option<i64> {
        match self.0.get(column) {
            Some(Value::Integer(i)) => Some(*i),
            _ => None,
        }
    }

    fn text(&self, column: &str) -> String {
        match self.0.get(column) {
            Some(Value::Text(t)) => t.trim().to_string(),
            Some(Value::Integer(i)) => i.to_string(),
            Some(Value::Real(r)) => format!("{r}"),
            _ => String::new(),
        }
    }

    /// Hodnota zaškrtávátka; nezaškrtnuté je prázdné.
    fn flag(&self, column: &str) -> String {
        if self.int(column).unwrap_or(0) == 0 {
            String::new()
        } else {
            "1".to_string()
        }
    }

    /// Týž obsah bez ohledu na číslo řádku.
    fn same_content(&self, other: &Row) -> bool {
        fn content(r: &Row) -> impl Iterator<Item = (&&'static str, &Value)> {
            r.0.iter().filter(|(c, _)| **c != "id")
        }
        content(self).eq(content(other))
    }
}

impl Row {
    /// Otisk obsahu bez čísel řádků, události a rodiny, která se při novém zápisu mění.
    fn fingerprint(&self, table: &str) -> u64 {
        let mut hash = DefaultHasher::new();
        table.hash(&mut hash);
        for (column, value) in &self.0 {
            if !["id", "event_id", "family_id"].contains(column) {
                column.hash(&mut hash);
                format!("{value:?}").hash(&mut hash);
            }
        }
        hash.finish()
    }
}

/// Stav před úpravou nebo po ní.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Old,
    New,
}

/// Řádek před úpravou a po ní.
type Change = (Option<Row>, Option<Row>);
type Rows = HashMap<&'static str, Vec<Change>>;
type Pair<'a> = (Option<&'a Row>, Option<&'a Row>);

struct Changes<'s> {
    store: &'s Store,
    rows: Rows,
    names: HashMap<PersonId, String>,
    items: Vec<(Order, ChangeItem)>,
}

/// Pořadí údaje: oblast, pořadí události, číslo události.
type Order = (u8, u8, i64);

/// Podrobnosti úpravy ze sady změn; `subject` je osoba, které se úprava týkala (je první).
pub(super) fn of_changes(
    store: &Store,
    changes: &[u8],
    subject: Option<PersonId>,
) -> Result<ChangeDetail, StoreError> {
    let rows = if changes.len() > BYTE_LIMIT {
        None
    } else {
        read_rows(&store.conn, changes)?
    };
    let Some(rows) = rows else {
        return Ok(ChangeDetail {
            large: true,
            people: Some(count_people(&store.conn, changes)?),
            ..Default::default()
        });
    };
    let mut c = Changes {
        store,
        rows,
        names: HashMap::new(),
        items: Vec::new(),
    };
    c.people()?;
    c.events()?;
    c.family(subject)?;
    c.sources()?;
    c.others()?;
    Ok(c.finish(subject))
}

/// Změněné řádky podle tabulek; `None`, když jich je moc.
fn read_rows(conn: &Connection, changes: &[u8]) -> Result<Option<Rows>, StoreError> {
    let mut out = Rows::new();
    let mut count = 0;
    let all = each_row(conn, changes, |table, change| {
        count += 1;
        out.entry(table).or_default().push(change);
        Ok(count <= ROW_LIMIT)
    })?;
    Ok(all.then_some(out))
}

/// Projde změněné řádky čtených tabulek, dokud `visit` vrací `true`; vrátí, jestli prošel všechny.
fn each_row(
    conn: &Connection,
    changes: &[u8],
    mut visit: impl FnMut(&'static str, Change) -> Result<bool, StoreError>,
) -> Result<bool, StoreError> {
    let mut columns: HashMap<&'static str, Vec<String>> = HashMap::new();
    let mut input: &[u8] = changes;
    let reader: &mut dyn std::io::Read = &mut input;
    let mut iter = ChangesetIter::start_strm(&reader)?;
    while let Some(item) =
        rusqlite::fallible_streaming_iterator::FallibleStreamingIterator::next(&mut iter)?
    {
        let op = item.op()?;
        let Some(&(table, key, wanted)) = TABLES.iter().find(|(t, ..)| *t == op.table_name())
        else {
            continue;
        };
        if !columns.contains_key(table) {
            let names = conn
                .prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")?
                .query_map([table], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            columns.insert(table, names);
        }
        let names = &columns[table];
        let index = |column: &str| names.iter().position(|n| n == column);
        let all = || key.iter().chain(wanted);
        let read = |value: &dyn Fn(usize) -> Option<Value>| {
            Row(all()
                .filter_map(|c| Some((*c, value(index(c)?)?)))
                .collect())
        };
        let old = |i: usize| item.old_value(i).ok().map(owned);
        let new = |i: usize| item.new_value(i).ok().map(owned);
        let pair = match op.code() {
            Action::SQLITE_INSERT => (None, Some(read(&new))),
            Action::SQLITE_DELETE => (Some(read(&old)), None),
            _ => {
                // u změny jsou v sadě jen klíč a změněné sloupce, zbytek je v tabulce
                let Some(now) = load(conn, table, key, wanted, &read(&old))? else {
                    continue;
                };
                let mut before = now.clone();
                for c in wanted {
                    let Some(i) = index(c) else { continue };
                    let (was, is) = (old(i).unwrap_or(Value::Null), new(i).unwrap_or(Value::Null));
                    if was != Value::Null || is != Value::Null {
                        before.0.insert(c, was);
                    }
                }
                if before == now {
                    continue;
                }
                (Some(before), Some(now))
            }
        };
        if !visit(table, pair)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Souhrn velké úpravy: kolik osob přibylo, kolik se jich změnilo a kolik zmizelo. Změněná je
/// i osoba, které přibyl jen svazek, rodič nebo údaj u události.
fn count_people(conn: &Connection, changes: &[u8]) -> Result<PeopleCount, StoreError> {
    let (mut added, mut removed) = (HashSet::new(), HashSet::new());
    // stejný řádek smazaný a zapsaný znovu se vyruší
    let mut balance: HashMap<(PersonId, u64), i32> = HashMap::new();
    let mut families: HashMap<i64, Vec<PersonId>> = HashMap::new();
    let mut events: HashMap<i64, Vec<PersonId>> = HashMap::new();
    each_row(conn, changes, |table, (old, new)| {
        if table == "person" {
            match (&old, &new) {
                (None, Some(n)) => added.extend(n.int("id")),
                (Some(o), None) => removed.extend(o.int("id")),
                _ => {}
            }
        }
        for (row, step) in [(old, -1), (new, 1)] {
            let Some(row) = row else { continue };
            let people = match table {
                "person" => row.int("id").into_iter().collect(),
                "family" => partners_of(&row),
                "parent_unverified" => row.int("child_id").into_iter().collect(),
                _ => owners(conn, &row, &mut events, &mut families)?,
            };
            if people.is_empty() {
                continue;
            }
            let content = row.fingerprint(table);
            for p in people {
                *balance.entry((p, content)).or_default() += step;
            }
        }
        Ok(true)
    })?;
    let changed: HashSet<PersonId> = balance
        .into_iter()
        .filter(|((p, _), n)| *n != 0 && !added.contains(p) && !removed.contains(p))
        .map(|((p, _), _)| p)
        .collect();
    Ok(PeopleCount {
        added: added.len(),
        changed: changed.len(),
        removed: removed.len(),
    })
}

fn partners_of(family: &Row) -> Vec<PersonId> {
    [family.int("partner1"), family.int("partner2")]
        .into_iter()
        .flatten()
        .collect()
}

/// Osoby, kterým řádek patří: přímo, přes událost, nebo přes svazek.
fn owners(
    conn: &Connection,
    row: &Row,
    events: &mut HashMap<i64, Vec<PersonId>>,
    families: &mut HashMap<i64, Vec<PersonId>>,
) -> Result<Vec<PersonId>, StoreError> {
    if let Some(p) = row.int("person_id") {
        return Ok(vec![p]);
    }
    if let Some(e) = row.int("event_id") {
        if let Some(found) = events.get(&e) {
            return Ok(found.clone());
        }
        let found = match load_by_id(conn, "event", e)? {
            Some(event) => owners(conn, &event, events, families)?,
            None => Vec::new(),
        };
        events.insert(e, found.clone());
        return Ok(found);
    }
    let Some(f) = row.int("family_id") else {
        return Ok(Vec::new());
    };
    if let Some(found) = families.get(&f) {
        return Ok(found.clone());
    }
    let found = load_by_id(conn, "family", f)?.map_or(Vec::new(), |f| partners_of(&f));
    families.insert(f, found.clone());
    Ok(found)
}

fn owned(v: ValueRef<'_>) -> Value {
    match v {
        // obsah souborů se nečte
        ValueRef::Blob(_) | ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => Value::Integer(i),
        ValueRef::Real(r) => Value::Real(r),
        ValueRef::Text(t) => Value::Text(String::from_utf8_lossy(t).into_owned()),
    }
}

/// Současný řádek tabulky s jednoduchým klíčem `id`.
fn load_by_id(conn: &Connection, table: &str, id: i64) -> Result<Option<Row>, StoreError> {
    let Some(&(table, key, wanted)) = TABLES.iter().find(|(t, ..)| *t == table) else {
        return Ok(None);
    };
    let by = Row([("id", Value::Integer(id))].into());
    load(conn, table, key, wanted, &by)
}

/// Současný řádek tabulky podle klíče z `row`.
fn load(
    conn: &Connection,
    table: &str,
    key: &'static [&'static str],
    wanted: &'static [&'static str],
    row: &Row,
) -> Result<Option<Row>, StoreError> {
    let columns: Vec<&'static str> = key.iter().chain(wanted).copied().collect();
    let filter: Vec<String> = key.iter().map(|k| format!("{k} = ?")).collect();
    let sql = format!(
        "SELECT {} FROM {table} WHERE {}",
        columns.join(", "),
        filter.join(" AND ")
    );
    Ok(conn
        .prepare_cached(&sql)?
        .query_row(params_from_iter(key.iter().map(|k| row.int(k))), |r| {
            columns
                .iter()
                .enumerate()
                .map(|(i, c)| Ok((*c, owned(r.get_ref(i)?))))
                .collect::<Result<_, _>>()
                .map(Row)
        })
        .optional()?)
}

/// Spáruje staré a nové řádky: stejné vyruší, zbylé spojí podle klíče v daném pořadí.
fn pairs<'a, K: PartialEq>(rows: &'a [Change], key: impl Fn(&Row) -> K) -> Vec<Pair<'a>> {
    let mut old: Vec<&Row> = rows.iter().filter_map(|(o, _)| o.as_ref()).collect();
    let mut new: Vec<&Row> = rows.iter().filter_map(|(_, n)| n.as_ref()).collect();
    new.retain(|n| match old.iter().position(|o| o.same_content(n)) {
        Some(i) => {
            old.remove(i);
            false
        }
        None => true,
    });
    let mut out: Vec<Pair<'a>> = new
        .into_iter()
        .map(|n| {
            let i = old.iter().position(|o| key(o) == key(n));
            (i.map(|i| old.remove(i)), Some(n))
        })
        .collect();
    out.extend(old.into_iter().map(|o| (Some(o), None)));
    out
}

/// Pořadí událostí v životě pro výpis.
fn event_rank(kind: &str) -> u8 {
    match kind {
        "birth" => 0,
        "baptism" => 1,
        "confirmation" => 2,
        "death" => 8,
        "burial" | "cremation" => 9,
        _ => 5,
    }
}

impl Changes<'_> {
    fn table(&self, table: &str) -> Vec<Change> {
        self.rows.get(table).cloned().unwrap_or_default()
    }

    /// Řádek s jednoduchým klíčem `id` ve stavu před úpravou nebo po ní.
    fn row(&self, table: &str, id: i64, side: Side) -> Result<Option<Row>, StoreError> {
        let changed = self.rows.get(table).and_then(|rows| {
            rows.iter()
                .find(|(o, n)| o.as_ref().or(n.as_ref()).and_then(|r| r.int("id")) == Some(id))
        });
        if let Some((old, new)) = changed {
            return Ok(match side {
                Side::Old => old.clone(),
                Side::New => new.clone(),
            });
        }
        load_by_id(&self.store.conn, table, id)
    }

    /// Řádek z novějšího stavu, ve kterém ještě (nebo už) je.
    fn any_row(&self, table: &str, id: i64) -> Result<Option<Row>, StoreError> {
        match self.row(table, id, Side::New)? {
            Some(r) => Ok(Some(r)),
            None => self.row(table, id, Side::Old),
        }
    }

    fn text_of(&self, table: &str, id: Option<i64>, column: &str) -> Result<String, StoreError> {
        Ok(match id {
            Some(id) => self
                .any_row(table, id)?
                .map_or(String::new(), |r| r.text(column)),
            None => String::new(),
        })
    }

    /// Jméno osoby; u smazané to, které měla.
    fn name(&mut self, id: PersonId) -> Result<String, StoreError> {
        if let Some(name) = self.names.get(&id) {
            return Ok(name.clone());
        }
        let name = match self.store.person_ref(id)? {
            Some(p) => p.name,
            None => {
                let names: Vec<Name> = self
                    .table("person_name")
                    .iter()
                    .filter_map(|(old, _)| old.as_ref())
                    .filter(|r| r.int("person_id") == Some(id))
                    .map(|r| Name {
                        given: r.text("given"),
                        surname: r.text("surname"),
                        kind: name_kind_from(&r.text("kind")),
                        ..Default::default()
                    })
                    .collect();
                Name::display(&names)
            }
        };
        self.names.insert(id, name.clone());
        Ok(name)
    }

    fn couple_name(&mut self, family: FamilyId) -> Result<String, StoreError> {
        let Some(f) = self.any_row("family", family)? else {
            return Ok(String::new());
        };
        let mut names = Vec::new();
        for p in [f.int("partner1"), f.int("partner2")].into_iter().flatten() {
            names.push(self.name(p)?);
        }
        Ok(names.join(" + "))
    }

    fn push(&mut self, order: Order, mut item: ChangeItem, old: String, new: String) {
        if old == new {
            return;
        }
        let (old, new) = clip(&old, &new);
        item.old = Some(old).filter(|s| !s.is_empty());
        item.new = Some(new).filter(|s| !s.is_empty());
        self.items.push((order, item));
    }

    /// Položka s údajem osoby.
    fn of_person(&mut self, id: PersonId, what: &str) -> Result<ChangeItem, StoreError> {
        Ok(ChangeItem {
            who: self.name(id)?,
            person: Some(id),
            what: what.to_string(),
            ..Default::default()
        })
    }

    /// Jména, pohlaví a další údaje, poznámky.
    fn people(&mut self) -> Result<(), StoreError> {
        let rows = self.table("person_name");
        for (old, new) in pairs(&rows, |r| (r.int("person_id"), r.text("kind"))) {
            let Some(row) = new.or(old) else { continue };
            let Some(id) = row.int("person_id") else {
                continue;
            };
            let mut item = self.of_person(id, "name")?;
            item.kind = row.text("kind");
            for (column, field) in [
                ("prefix_title", "prefix"),
                ("given", "given"),
                ("surname", "surname"),
                ("suffix_title", "suffix"),
            ] {
                item.field = field.to_string();
                self.push(
                    (0, 0, 0),
                    item.clone(),
                    text(old, column),
                    text(new, column),
                );
            }
        }
        for (old, new) in self.table("person") {
            let (old, new) = (old.as_ref(), new.as_ref());
            let Some(id) = new.or(old).and_then(|r| r.int("id")) else {
                continue;
            };
            let mut item = self.of_person(id, "person")?;
            let sex = |r: Option<&Row>| text(r, "sex").replace('U', "");
            item.field = "sex".into();
            self.push((1, 0, 0), item.clone(), sex(old), sex(new));
            // u nové a smazané osoby by zaškrtávátka jen překážela
            if old.is_none() || new.is_none() {
                continue;
            }
            for field in ["living", "locked", "father_unknown"] {
                let flag = |r: Option<&Row>| {
                    r.map(|r| r.flag(field))
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "0".into())
                };
                item.field = field.to_string();
                self.push((1, 0, 0), item.clone(), flag(old), flag(new));
            }
            let portrait = |r: Option<&Row>| r.and_then(|r| r.int("portrait_media_id"));
            let (was, is) = (portrait(old), portrait(new));
            if was != is {
                item.field = "portrait".to_string();
                item.old = was.map(|_| String::new());
                item.new = is.map(|_| String::new());
                self.items.push(((1, 0, 0), item));
            }
        }
        let custom = self.store.custom_labels().unwrap_or_default();
        let rows = self.table("person_attribute");
        for (old, new) in pairs(&rows, |r| (r.int("person_id"), r.text("kind"))) {
            let Some(row) = new.or(old) else { continue };
            let Some(id) = row.int("person_id") else {
                continue;
            };
            let mut item = self.of_person(id, "attribute")?;
            item.field = row.text("kind");
            item.label = item
                .field
                .strip_prefix("custom")
                .and_then(|n| n.parse::<usize>().ok())
                .and_then(|n| custom.get(n.checked_sub(1)?).cloned())
                .unwrap_or_default();
            self.push((3, 0, 0), item, text(old, "value"), text(new, "value"));
        }
        let rows = self.table("note");
        for (old, new) in pairs(&rows, |r| (r.int("person_id"), r.text("kind"))) {
            let Some(row) = new.or(old) else { continue };
            let Some(id) = row.int("person_id") else {
                continue;
            };
            let mut item = self.of_person(id, "note")?;
            item.field = row.text("kind");
            self.push((4, 0, 0), item, text(old, "text"), text(new, "text"));
        }
        Ok(())
    }

    /// Položka s údajem události osoby nebo svazku a její pořadí ve výpisu.
    fn of_event(&mut self, id: i64, what: &str) -> Result<Option<(Order, ChangeItem)>, StoreError> {
        let Some(event) = self.any_row("event", id)? else {
            return Ok(None);
        };
        let kind = event.text("kind");
        let order = (2, event_rank(&kind), id);
        let mut item = match (event.int("person_id"), event.int("family_id")) {
            (Some(p), _) => self.of_person(p, what)?,
            (None, Some(f)) => ChangeItem {
                who: self.couple_name(f)?,
                what: what.to_string(),
                ..Default::default()
            },
            _ => return Ok(None),
        };
        item.kind = kind;
        Ok(Some((order, item)))
    }

    fn events(&mut self) -> Result<(), StoreError> {
        for (old, new) in self.table("event") {
            let (old, new) = (old.as_ref(), new.as_ref());
            let Some(id) = new.or(old).and_then(|r| r.int("id")) else {
                continue;
            };
            let Some((order, item)) = self.of_event(id, "event")? else {
                continue;
            };
            let before = self.items.len();
            let field = |c: &mut Self, name: &str, old: String, new: String| {
                let item = ChangeItem {
                    field: name.to_string(),
                    ..item.clone()
                };
                c.push(order, item, old, new);
            };
            if old.is_some() && new.is_some() {
                field(self, "kind", text(old, "kind"), text(new, "kind"));
            }
            field(self, "date", text(old, "date_text"), text(new, "date_text"));
            let place = |r: Option<&Row>| r.and_then(|r| r.int("place_id"));
            let (was, is) = (place(old), place(new));
            if was != is {
                let (was, is) = (
                    self.text_of("place", was, "name")?,
                    self.text_of("place", is, "name")?,
                );
                field(self, "place", was, is);
            }
            field(
                self,
                "description",
                text(old, "description"),
                text(new, "description"),
            );
            let flag = |r: Option<&Row>| r.map_or(String::new(), |r| r.flag("unverified"));
            field(self, "unverified", flag(old), flag(new));
            field(
                self,
                "verify_note",
                text(old, "verify_note"),
                text(new, "verify_note"),
            );
            // událost bez data a místa (třeba jen s pramenem) přibyla nebo zmizela
            if self.items.len() == before && (old.is_none() || new.is_none()) {
                self.items.push((
                    order,
                    ChangeItem {
                        old: old.map(|_| String::new()),
                        new: new.map(|_| String::new()),
                        ..item
                    },
                ));
            }
        }
        let rows = self.table("event_detail");
        for (old, new) in pairs(&rows, |r| (r.int("event_id"), r.text("kind"))) {
            let Some(row) = new.or(old) else { continue };
            let Some(event) = row.int("event_id") else {
                continue;
            };
            if let Some((order, mut item)) = self.of_event(event, "detail")? {
                item.field = row.text("kind");
                self.push(order, item, text(old, "value"), text(new, "value"));
            }
        }
        Ok(())
    }

    /// Partneři rodiny před úpravou nebo po ní.
    fn partners(&self, family: FamilyId, side: Side) -> Result<Vec<PersonId>, StoreError> {
        Ok(self.row("family", family, side)?.map_or(Vec::new(), |f| {
            [f.int("partner1"), f.int("partner2")]
                .into_iter()
                .flatten()
                .collect()
        }))
    }

    /// Rodiče dítěte před úpravou nebo po ní (rodina se při úpravě může rozdělit, na rodičích
    /// to nic nemění).
    fn parents(&self, child: PersonId, side: Side) -> Result<Vec<PersonId>, StoreError> {
        let mut families: Vec<FamilyId> = self
            .store
            .conn
            .prepare_cached("SELECT family_id FROM family_child WHERE person_id = ?1 ORDER BY 1")?
            .query_map([child], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        if side == Side::Old
            && let Some(rows) = self.rows.get("family_child")
        {
            for (old, new) in rows {
                let Some(row) = old.as_ref().or(new.as_ref()) else {
                    continue;
                };
                let Some(f) = row
                    .int("family_id")
                    .filter(|_| row.int("person_id") == Some(child))
                else {
                    continue;
                };
                match (old, new) {
                    (None, Some(_)) => families.retain(|x| *x != f),
                    (Some(_), None) => families.push(f),
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        for f in families {
            for p in self.partners(f, side)? {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        Ok(out)
    }

    fn joined(&mut self, people: &[PersonId]) -> Result<String, StoreError> {
        let mut names = Vec::new();
        for &p in people {
            names.push(self.name(p)?);
        }
        Ok(names.join(", "))
    }

    /// Vazby: rodiče, partneři, druh svazku a vztah dítěte k rodičům.
    fn family(&mut self, subject: Option<PersonId>) -> Result<(), StoreError> {
        let conn = &self.store.conn;
        let families = self.table("family");
        let links = self.table("family_child");
        let mut children: Vec<PersonId> = Vec::new();
        for (old, new) in &links {
            children.extend(
                old.as_ref()
                    .or(new.as_ref())
                    .and_then(|r| r.int("person_id")),
            );
        }
        for (_, new) in &families {
            if let Some(id) = new.as_ref().and_then(|r| r.int("id")) {
                let more = conn
                    .prepare_cached("SELECT person_id FROM family_child WHERE family_id = ?1")?
                    .query_map([id], |r| r.get(0))?
                    .collect::<Result<Vec<PersonId>, _>>()?;
                children.extend(more);
            }
        }
        let mut seen = HashSet::new();
        children.retain(|c| seen.insert(*c));
        for child in children {
            let (was, is) = (
                self.parents(child, Side::Old)?,
                self.parents(child, Side::New)?,
            );
            let set = |v: &[PersonId]| v.iter().copied().collect::<HashSet<_>>();
            if set(&was) != set(&is) {
                let (old, new) = (self.joined(&was)?, self.joined(&is)?);
                let item = self.of_person(child, "parents")?;
                self.push((5, 0, 0), item, old, new);
            }
        }

        // dvojice: rozdělení rodiny na dvě se stejnými partnery není změna
        let couple = |r: Option<&Row>| {
            let r = r?;
            let (a, b) = (r.int("partner1")?, r.int("partner2")?);
            Some((a.min(b), a.max(b)))
        };
        let changed: HashSet<i64> = families
            .iter()
            .filter_map(|(o, n)| o.as_ref().or(n.as_ref())?.int("id"))
            .collect();
        let mut kept = Vec::new();
        for (a, b) in families
            .iter()
            .flat_map(|(o, n)| [couple(o.as_ref()), couple(n.as_ref())])
            .flatten()
        {
            let elsewhere = conn
                .prepare_cached(
                    "SELECT id FROM family WHERE min(partner1, partner2) = ?1
                       AND max(partner1, partner2) = ?2 AND (partner1 = ?1 OR partner2 = ?1)",
                )?
                .query_map([a, b], |r| r.get::<_, i64>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            if elsewhere.iter().any(|f| !changed.contains(f)) {
                kept.push((a, b));
            }
        }
        let list = |side: Side| {
            let mut out: Vec<(i64, i64)> = Vec::new();
            for (o, n) in &families {
                let row = if side == Side::Old { o } else { n };
                if let Some(c) = couple(row.as_ref())
                    && !out.contains(&c)
                    && !kept.contains(&c)
                {
                    out.push(c);
                }
            }
            out
        };
        let (was, is) = (list(Side::Old), list(Side::New));
        let gone = was.iter().filter(|c| !is.contains(c)).map(|c| (*c, false));
        let added = is.iter().filter(|c| !was.contains(c)).map(|c| (*c, true));
        for ((a, b), added) in gone.chain(added).collect::<Vec<_>>() {
            let (a, b) = if subject == Some(b) { (b, a) } else { (a, b) };
            let item = self.of_person(a, "partner")?;
            let other = self.name(b)?;
            let (old, new) = if added {
                (String::new(), other)
            } else {
                (other, String::new())
            };
            self.push((5, 1, 0), item, old, new);
        }
        for (old, new) in &families {
            if let (Some(old), Some(new)) = (old, new) {
                let item = ChangeItem {
                    who: self.couple_name(new.int("id").unwrap_or_default())?,
                    what: "union".into(),
                    ..Default::default()
                };
                self.push((5, 2, 0), item, old.text("kind"), new.text("kind"));
            }
        }
        for (old, new) in &links {
            if let (Some(old), Some(new)) = (old, new) {
                let child = new.int("person_id").unwrap_or_default();
                let item = self.of_person(child, "relation")?;
                self.push(
                    (5, 3, 0),
                    item.clone(),
                    old.text("relation"),
                    new.text("relation"),
                );
                // vztah k jednomu z rodičů, je-li jiný než k druhému
                if old.text("other_relation") != new.text("other_relation")
                    && let Some(parent) = new.int("other_parent").or(old.int("other_parent"))
                {
                    let item = ChangeItem {
                        label: self.name(parent)?,
                        ..item
                    };
                    let value = |r: &Row| {
                        let own = r.text("other_relation");
                        if own.is_empty() {
                            r.text("relation")
                        } else {
                            own
                        }
                    };
                    self.push((5, 3, 0), item, value(old), value(new));
                }
            }
        }
        for (old, new) in self.table("parent_unverified") {
            let Some(row) = new.as_ref().or(old.as_ref()) else {
                continue;
            };
            if let (Some(child), Some(parent)) = (row.int("child_id"), row.int("parent_id")) {
                let item = self.of_person(child, "parent_unverified")?;
                let name = self.name(parent)?;
                self.push_presence((5, 4, 0), item, old.is_some(), name);
            }
        }
        Ok(())
    }

    /// Údaj, který jen přibyl nebo zmizel.
    fn push_presence(&mut self, order: Order, item: ChangeItem, gone: bool, value: String) {
        if gone {
            self.push(order, item, value, String::new());
        } else {
            self.push(order, item, String::new(), value);
        }
    }

    /// Prameny, jejich citace a seznam „Kde už jsem hledal“.
    fn sources(&mut self) -> Result<(), StoreError> {
        let rows = self.table("citation");
        let owner = |r: &Row| (r.int("event_id"), r.int("person_id"), r.int("source_id"));
        for (old, new) in pairs(&rows, owner) {
            let Some(row) = new.or(old) else { continue };
            let (order, item) = match (row.int("event_id"), row.int("person_id")) {
                (Some(e), _) => match self.of_event(e, "citation")? {
                    Some(found) => found,
                    None => continue,
                },
                (None, Some(p)) => ((6, 0, 0), self.of_person(p, "citation")?),
                _ => continue,
            };
            let title = self.text_of("source", row.int("source_id"), "title")?;
            if old.is_some() && new.is_some() {
                for field in ["page", "url", "note"] {
                    let item = ChangeItem {
                        field: field.to_string(),
                        label: title.clone(),
                        ..item.clone()
                    };
                    self.push(order, item, text(old, field), text(new, field));
                }
            } else {
                let value = [title, row.text("page")]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ");
                self.push_presence(order, item, old.is_some(), value);
            }
        }
        self.named(
            "source",
            "title",
            &[
                "title",
                "author",
                "repository",
                "call_number",
                "volume",
                "url",
                "note",
            ],
        )?;
        let rows = self.table("source_search");
        for (old, new) in pairs(&rows, |r| (r.int("person_id"), r.int("source_id"))) {
            let Some(row) = new.or(old) else { continue };
            let Some(person) = row.int("person_id") else {
                continue;
            };
            let title = self.text_of("source", row.int("source_id"), "title")?;
            let item = self.of_person(person, "search")?;
            let value = |r: Option<&Row>| {
                r.map_or(String::new(), |r| {
                    [title.clone(), r.text("extent")]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
            };
            self.push((6, 1, 0), item.clone(), value(old), value(new));
            if old.is_some() && new.is_some() {
                let item = ChangeItem {
                    field: "state".into(),
                    label: title.clone(),
                    ..item
                };
                self.push((6, 1, 0), item, text(old, "state"), text(new, "state"));
            }
        }
        Ok(())
    }

    /// Změny záznamu s vlastním názvem (pramen, místo, soubor). Nový nebo smazaný záznam
    /// pojmenuje už popis kroku.
    fn named(
        &mut self,
        table: &'static str,
        name: &str,
        fields: &[&str],
    ) -> Result<(), StoreError> {
        for (old, new) in self.table(table) {
            let (Some(old), Some(new)) = (old, new) else {
                continue;
            };
            for field in fields {
                let item = ChangeItem {
                    who: new.text(name),
                    what: table.to_string(),
                    field: (*field).to_string(),
                    ..Default::default()
                };
                self.push((9, 0, 0), item, old.text(field), new.text(field));
            }
        }
        Ok(())
    }

    /// Skupiny, místa a soubory.
    fn others(&mut self) -> Result<(), StoreError> {
        for (old, new) in self.table("group_member") {
            let Some(row) = new.as_ref().or(old.as_ref()) else {
                continue;
            };
            if let Some(person) = row.int("person_id") {
                let item = self.of_person(person, "group")?;
                let name = self.text_of("person_group", row.int("group_id"), "name")?;
                self.push_presence((7, 0, 0), item, old.is_some(), name);
            }
        }
        for (old, new) in self.table("media_link") {
            let Some(row) = new.as_ref().or(old.as_ref()) else {
                continue;
            };
            if let Some(person) = row.int("person_id") {
                let mut item = self.of_person(person, "media_link")?;
                let media = row.int("media_id").unwrap_or_default();
                let media = self.any_row("media", media)?.unwrap_or_default();
                item.kind = media.text("kind");
                item.old = old.as_ref().map(|_| media.text("title"));
                item.new = new.as_ref().map(|_| media.text("title"));
                if old.is_none() || new.is_none() {
                    self.items.push(((8, 0, 0), item));
                }
            }
        }
        self.named("media", "title", &["title", "year", "comment"])?;
        self.named("place", "name", &["name", "note"])?;
        for (old, new) in self.table("place") {
            let (Some(old), Some(new)) = (old, new) else {
                continue;
            };
            let coords = |r: &Row| match (r.0.get("lat"), r.0.get("lon")) {
                (Some(Value::Real(lat)), Some(Value::Real(lon))) => format!("{lat:.5}, {lon:.5}"),
                _ => String::new(),
            };
            let item = ChangeItem {
                who: new.text("name"),
                what: "place".into(),
                field: "coords".into(),
                ..Default::default()
            };
            self.push((9, 0, 0), item, coords(&old), coords(&new));
        }
        let rows = self.table("place_name");
        for (old, new) in pairs(&rows, |r| r.int("place_id")) {
            let Some(row) = new.or(old) else { continue };
            let item = ChangeItem {
                who: self.text_of("place", row.int("place_id"), "name")?,
                what: "place".into(),
                field: "other_name".into(),
                ..Default::default()
            };
            self.push((9, 1, 0), item, text(old, "name"), text(new, "name"));
        }
        Ok(())
    }

    /// Údaje jedné osoby pohromadě: nejdřív ta, které se úprava týkala, pak podle výskytu.
    fn finish(self, subject: Option<PersonId>) -> ChangeDetail {
        let owner = |i: &ChangeItem| {
            (
                i.person,
                if i.person.is_none() {
                    i.who.clone()
                } else {
                    String::new()
                },
            )
        };
        let mut owners = Vec::new();
        for (_, item) in &self.items {
            let o = owner(item);
            if !owners.contains(&o) && owners.len() <= ITEM_LIMIT {
                owners.push(o);
            }
        }
        let mut items = self.items;
        items.sort_by_key(|(order, item)| {
            let o = owner(item);
            let first = subject.is_none() || item.person != subject;
            let place = owners.iter().position(|x| *x == o).unwrap_or(usize::MAX);
            (first, place, *order)
        });
        let more = items.len().saturating_sub(ITEM_LIMIT);
        items.truncate(ITEM_LIMIT);
        ChangeDetail {
            items: items.into_iter().map(|(_, item)| item).collect(),
            more,
            ..Default::default()
        }
    }
}

fn text(row: Option<&Row>, column: &str) -> String {
    row.map_or(String::new(), |r| r.text(column))
}

/// Zkrátí dlouhé hodnoty tak, aby bylo vidět místo, kde se liší.
fn clip(old: &str, new: &str) -> (String, String) {
    let (a, b): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
    let start = if a.len().max(b.len()) <= TEXT_LIMIT || a.is_empty() || b.is_empty() {
        0
    } else {
        let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        same.saturating_sub(CONTEXT)
    };
    let cut = |v: &[char]| {
        let mut out = String::new();
        if start > 0 {
            out.push('…');
        }
        out.extend(v.iter().skip(start).take(TEXT_LIMIT));
        if v.len() > start + TEXT_LIMIT {
            out.push('…');
        }
        out
    };
    (cut(&a), cut(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_texts_show_the_changed_place() {
        let old = format!("{} konec", "a".repeat(1000));
        let new = format!("{} závěr", "a".repeat(1000));
        let (o, n) = clip(&old, &new);
        assert!(o.starts_with("…a") && o.ends_with(" konec"), "{o}");
        assert!(n.ends_with(" závěr") && n.chars().count() < 60, "{n}");
        // nový dlouhý text se jen ořízne
        let (o, n) = clip("", &old);
        assert!(o.is_empty() && n.ends_with('…'));
        assert_eq!(n.chars().count(), TEXT_LIMIT + 1);
    }
}
