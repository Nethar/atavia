//! Co se v rodokmenu změnilo: z SQLite sad změn (stejných, jaké používá Zpět/Znovu)
//! se zjistí, kterých osob se úprava týkala a jestli se změnily nabídky míst a hodnot.
//! Okno pak po úpravě dostane jen změněné osoby místo celého seznamu, což je
//! u velkých rodokmenů (desítky tisíc osob) řádově rychlejší.

use std::collections::{BTreeSet, HashMap};

use rusqlite::hooks::Action;
use rusqlite::session::ChangesetIter;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OptionalExtension, params};

use crate::model::{PersonId, PersonSummary};
use crate::store::{Store, StoreError};

/// Sady změn zaznamenané od `Store::track_changes`.
#[derive(Default)]
pub(crate) struct Tracking {
    /// Kolikrát proběhla úprava, Zpět nebo Znovu (i bez změn).
    pub(crate) steps: usize,
    pub(crate) changesets: Vec<Vec<u8>>,
}

/// Dopad úprav na seznam osob a nabídky ve formulářích.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Touched {
    /// Osoby, jejichž řádek v seznamu se mohl změnit (i smazané).
    pub people: BTreeSet<PersonId>,
    /// Změnil se seznam míst (nové, smazané nebo přejmenované místo).
    pub places: bool,
    /// Přibyla nebo zmizela hodnota nabízená při psaní (jména, tituly, podrobnosti …).
    pub suggestions: bool,
}

/// Změny seznamu osob: nové nebo upravené řádky a smazané osoby.
#[derive(Debug, Default, Clone, PartialEq, serde::Serialize)]
pub struct PeopleDelta {
    pub changed: Vec<PersonSummary>,
    pub removed: Vec<PersonId>,
}

/// Sloupce, ze kterých se skládají nabídky při psaní (viz `Store::suggestions`).
const SUGGESTION_COLUMNS: &[(&str, &[&str])] = &[
    (
        "person_name",
        &["given", "surname", "prefix_title", "suffix_title"],
    ),
    ("event_detail", &["value"]),
    ("person_attribute", &["value"]),
    ("event", &["description"]),
];

impl Store {
    /// Začne sledovat změny pro `take_touched` (volá se před každou úpravou z okna).
    pub fn track_changes(&mut self) {
        self.tracking = Some(Tracking::default());
    }

    pub(crate) fn record_changes(&mut self, changes: &[u8]) {
        if !changes.is_empty() {
            self.change_count += 1;
        }
        if let Some(t) = &mut self.tracking {
            t.steps += 1;
            if !changes.is_empty() {
                t.changesets.push(changes.to_vec());
            }
        }
    }

    /// Počet úprav (i Zpět a Znovu) od otevření; podle něj se pozná, zda je co zálohovat.
    pub fn change_count(&self) -> u64 {
        self.change_count
    }

    /// Dopad úprav od `track_changes`. `None`, když neproběhla žádná sledovaná úprava
    /// (rodokmen se mohl změnit jinak, okno pak načte vše znovu).
    pub fn take_touched(&mut self) -> Result<Option<Touched>, StoreError> {
        let Some(tracking) = self.tracking.take() else {
            return Ok(None);
        };
        if tracking.steps == 0 {
            return Ok(None);
        }
        let mut an = Analysis::new(&self.conn)?;
        for changes in &tracking.changesets {
            an.add(changes)?;
        }
        an.finish()
    }

    /// Řádky seznamu osob pro změněné osoby (smazané osoby v `removed`).
    pub fn people_delta(&self, ids: &BTreeSet<PersonId>) -> Result<PeopleDelta, StoreError> {
        let changed = self.person_summaries_where(ids)?;
        let found: BTreeSet<PersonId> = changed.iter().map(|p| p.id).collect();
        let removed = ids.difference(&found).copied().collect();
        Ok(PeopleDelta { changed, removed })
    }
}

/// Dopad jedné sady změn (pro deník změn).
pub(crate) fn touched_by(conn: &Connection, changes: &[u8]) -> Result<Option<Touched>, StoreError> {
    let mut an = Analysis::new(conn)?;
    an.add(changes)?;
    an.finish()
}

/// Postupné vyhodnocení sad změn.
struct Analysis<'c> {
    conn: &'c Connection,
    columns: HashMap<String, Vec<String>>,
    touched: Touched,
    /// Rodiny, jejichž děti a partneři se musí dohledat.
    families: BTreeSet<i64>,
    /// Řádky (tabulka, id), u kterých úprava nenesla person_id, dohledá se podle id.
    rows: BTreeSet<(String, i64)>,
    /// Čistý přírůstek nabízených hodnot (tabulka, sloupec, hodnota).
    values: HashMap<(String, String, String), i64>,
}

fn int(v: ValueRef<'_>) -> Option<i64> {
    match v {
        ValueRef::Integer(i) => Some(i),
        _ => None,
    }
}

fn text(v: ValueRef<'_>) -> Option<String> {
    match v {
        ValueRef::Text(t) => Some(String::from_utf8_lossy(t).trim().to_string()),
        _ => None,
    }
}

impl<'c> Analysis<'c> {
    fn new(conn: &'c Connection) -> Result<Self, StoreError> {
        Ok(Analysis {
            conn,
            columns: HashMap::new(),
            touched: Touched::default(),
            families: BTreeSet::new(),
            rows: BTreeSet::new(),
            values: HashMap::new(),
        })
    }

    fn column_names(&mut self, table: &str) -> Result<&Vec<String>, StoreError> {
        if !self.columns.contains_key(table) {
            let mut stmt = self
                .conn
                .prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")?;
            let names = stmt
                .query_map([table], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            self.columns.insert(table.to_string(), names);
        }
        Ok(&self.columns[table])
    }

    fn add(&mut self, changes: &[u8]) -> Result<(), StoreError> {
        let mut input: &[u8] = changes;
        let reader: &mut dyn std::io::Read = &mut input;
        let mut iter = ChangesetIter::start_strm(&reader)?;
        while let Some(item) =
            rusqlite::fallible_streaming_iterator::FallibleStreamingIterator::next(&mut iter)?
        {
            let op = item.op()?;
            let table = op.table_name().to_string();
            let code = op.code();
            let cols = self.column_names(&table)?.clone();
            let n = cols.len();
            // hodnota sloupce: nová (vložení, změna), nebo stará (smazání, změna)
            let get_new = |i: usize| -> Option<ValueRef<'_>> {
                match code {
                    Action::SQLITE_INSERT | Action::SQLITE_UPDATE => item.new_value(i).ok(),
                    _ => None,
                }
            };
            let get_old = |i: usize| -> Option<ValueRef<'_>> {
                match code {
                    Action::SQLITE_DELETE | Action::SQLITE_UPDATE => item.old_value(i).ok(),
                    _ => None,
                }
            };
            let idx = |name: &str| cols.iter().position(|c| c == name);
            // u změny nese sada jen klíč a změněné sloupce (ostatní jsou Null)
            let ints = |i: usize| -> Vec<i64> {
                [get_old(i), get_new(i)]
                    .into_iter()
                    .flatten()
                    .filter_map(int)
                    .collect()
            };

            match table.as_str() {
                "person" => self.touched.people.extend(ints(0)),
                "person_name" | "event" | "family_child" => {
                    let person = idx("person_id").map(ints).unwrap_or_default();
                    if person.is_empty()
                        && let Some(id) = ints(0).first()
                    {
                        self.rows.insert((table.clone(), *id));
                    }
                    self.touched.people.extend(person);
                    if table == "event" {
                        // zapsaný sňatek dělá ze svazku manželství i u obou partnerů
                        self.families
                            .extend(idx("family_id").map(ints).unwrap_or_default());
                    }
                    if table == "family_child" {
                        // dítě přibylo nebo ubylo: rodiče se v seznamu nemění,
                        // počet rodičů dítěte ano (person_id už je zahrnuté)
                    }
                }
                "family" => {
                    // změna partnerů mění počet rodičů u dětí rodiny
                    if let Some(id) = ints(0).first() {
                        self.families.insert(*id);
                    }
                    for col in ["partner1", "partner2"] {
                        if let Some(i) = idx(col) {
                            self.touched.people.extend(ints(i));
                        }
                    }
                }
                "place" | "place_name" => self.touched.places = true,
                _ => {}
            }

            if let Some((_, watched)) = SUGGESTION_COLUMNS.iter().find(|(t, _)| *t == table) {
                for col in *watched {
                    let Some(i) = idx(col).filter(|&i| i < n) else {
                        continue;
                    };
                    for (v, delta) in [(get_old(i), -1), (get_new(i), 1)] {
                        if let Some(value) = v.and_then(text).filter(|s| !s.is_empty()) {
                            *self
                                .values
                                .entry((table.clone(), (*col).to_string(), value))
                                .or_default() += delta;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn finish(mut self) -> Result<Option<Touched>, StoreError> {
        let conn = self.conn;
        for (table, id) in &self.rows {
            let sql = format!("SELECT person_id FROM {table} WHERE rowid = ?1");
            if let Some(Some(p)) = conn
                .query_row(&sql, params![id], |r| r.get::<_, Option<i64>>(0))
                .optional()?
            {
                self.touched.people.insert(p);
            }
        }
        for (_, id) in self.rows.iter().filter(|(table, _)| table == "event") {
            if let Some(Some(f)) = conn
                .query_row("SELECT family_id FROM event WHERE id = ?1", [id], |r| {
                    r.get::<_, Option<i64>>(0)
                })
                .optional()?
            {
                self.families.insert(f);
            }
        }
        for family in &self.families {
            let mut stmt = conn.prepare(
                "SELECT person_id FROM family_child WHERE family_id = ?1
                 UNION SELECT partner1 FROM family WHERE id = ?1 AND partner1 IS NOT NULL
                 UNION SELECT partner2 FROM family WHERE id = ?1 AND partner2 IS NOT NULL",
            )?;
            let ids = stmt
                .query_map(params![family], |r| r.get::<_, i64>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            self.touched.people.extend(ids);
        }
        // Nabídka se mění, jen když hodnota přibyla (dosud nebyla) nebo zmizela úplně.
        let changed: Vec<_> = self.values.into_iter().filter(|(_, d)| *d != 0).collect();
        if changed.len() > 50 {
            self.touched.suggestions = true;
        } else {
            for ((table, col, value), delta) in changed {
                let count: i64 = conn.query_row(
                    &format!("SELECT count(*) FROM {table} WHERE trim({col}) = ?1"),
                    params![value],
                    |r| r.get(0),
                )?;
                if (delta > 0 && count == delta) || (delta < 0 && count == 0) {
                    self.touched.suggestions = true;
                    break;
                }
            }
        }
        Ok(Some(self.touched))
    }
}
