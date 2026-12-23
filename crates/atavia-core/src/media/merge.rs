//! Spojování dvou rodokmenů.
//!
//! Do otevřeného rodokmenu („tento“) se připojí jiný („druhý“). Postup:
//! 1. [`propose_matches`] navrhne, které osoby druhého rodokmenu jsou shodné
//!    s osobami tohoto (jméno a narození, stejné ID, příbuzní už spojených osob),
//! 2. uživatel dvojice opraví (ruční označení shodné / jiné osoby),
//! 3. [`Store::merge_conflicts`] vypíše údaje, které se u shodných osob a svazků liší,
//! 4. [`Store::merge_from`] spojí rodokmeny podle voleb jako jeden krok historie
//!    (jde tedy celé vrátit tlačítkem Zpět).
//!
//! Shodné fotky a soubory (stejný obsah, nebo stejná cesta u odkazů) se neukládají dvakrát.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::card::MediaId;
use crate::model::{FamilyId, PersonId};
use crate::store::{Store, StoreError};

/// Druhý rodokmen otevřený pro spojení. Soubor `.atavia` se otevírá z dočasné
/// kopie, takže se originál nijak nezmění; kopie se smaže se zavřením.
pub struct OtherTree {
    pub store: Store,
    temp: Option<std::path::PathBuf>,
}

impl Drop for OtherTree {
    fn drop(&mut self) {
        if let Some(path) = self.temp.take() {
            // nejdřív zavřít databázi, pak smazat kopii
            let store = std::mem::replace(
                &mut self.store,
                Store::in_memory().expect("paměťová databáze"),
            );
            drop(store);
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Načte druhý rodokmen pro spojení: `.atavia` z kopie, starší formáty
/// (`.rodz`, `.rodx`, `.rod`) převodem.
pub fn load_other(path: &Path, password: Option<&str>) -> Result<OtherTree, crate::ImportError> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !crate::is_tree_extension(&ext) {
        let store = crate::import_legacy_file(path, password)?.0;
        return Ok(OtherTree { store, temp: None });
    }
    let copy = std::env::temp_dir().join(format!(
        "atavia-spojeni-{}-{}.atavia",
        std::process::id(),
        crate::edit::now_iso().replace(':', "")
    ));
    std::fs::copy(path, &copy).map_err(StoreError::from)?;
    // rodokmen chráněný heslem se otevře stejným heslem jako starý .rodz
    match Store::open_with_password(&copy, password) {
        Ok(store) => Ok(OtherTree {
            store,
            temp: Some(copy),
        }),
        Err(e) => {
            let _ = std::fs::remove_file(&copy);
            Err(e.into())
        }
    }
}

// ───────────────────────── načtení rodokmenu ─────────────────────────

#[derive(Debug, Clone, Default)]
pub(crate) struct EventRow {
    pub(crate) id: i64,
    pub(crate) kind: String,
    pub(crate) date_text: String,
    pub(crate) date_json: Option<String>,
    pub(crate) sort_key: Option<i64>,
    pub(crate) place: String,
    pub(crate) description: String,
    pub(crate) primary: bool,
    /// Údaj čeká na ověření v prameni.
    pub(crate) unverified: bool,
    /// Co a proč ověřit.
    pub(crate) verify_note: String,
    pub(crate) details: Vec<(String, String)>,
    /// Číslo události v rodokmenu, ze kterého byla načtena (nemění se ani u nově vkládané).
    pub(crate) origin: i64,
    /// Události druhého rodokmenu spojené do této (kvůli pramenům a propojeným osobám).
    pub(crate) merged_from: Vec<i64>,
}

impl EventRow {
    fn same(&self, o: &EventRow) -> bool {
        self.kind == o.kind
            && self.date_text.trim() == o.date_text.trim()
            && self.place.trim() == o.place.trim()
            && self.description.trim() == o.description.trim()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct NameRow {
    pub(crate) kind: String,
    pub(crate) given: String,
    pub(crate) surname: String,
    pub(crate) prefix: String,
    pub(crate) suffix: String,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct PersonRow {
    pub(crate) id: PersonId,
    pub(crate) sex: String,
    pub(crate) living: bool,
    pub(crate) locked: bool,
    pub(crate) father_unknown: bool,
    pub(crate) ident: String,
    pub(crate) portrait: Option<MediaId>,
    pub(crate) created: Option<String>,
    pub(crate) names: Vec<NameRow>,
    pub(crate) events: Vec<EventRow>,
    pub(crate) attributes: Vec<(String, String)>,
    pub(crate) notes: Vec<(String, String)>,
    pub(crate) media: Vec<MediaId>,
    pub(crate) groups: Vec<String>,
}

impl PersonRow {
    pub(crate) fn primary(&self) -> Option<&NameRow> {
        self.names
            .iter()
            .find(|n| n.kind == "primary")
            .or(self.names.first())
    }

    pub(crate) fn display(&self) -> String {
        let birth = self
            .names
            .iter()
            .find(|n| n.kind == "birth")
            .map_or("", |n| n.surname.as_str());
        self.primary()
            .map(|n| crate::names::full_name(&n.given, &n.surname, birth))
            .unwrap_or_default()
    }

    fn given_key(&self) -> String {
        self.primary().map(|n| fold(&n.given)).unwrap_or_default()
    }

    fn surname_keys(&self) -> BTreeSet<String> {
        self.names
            .iter()
            .map(|n| fold(&n.surname))
            .filter(|s| !s.is_empty())
            .flat_map(|s| {
                // Novák a Nováková je totéž příjmení.
                let base = surname_base(&s);
                [s, base]
            })
            .collect()
    }

    pub(crate) fn event(&self, kind: &str) -> Option<&EventRow> {
        self.events
            .iter()
            .filter(|e| e.kind == kind)
            .max_by_key(|e| e.primary)
    }

    pub(crate) fn year(&self, kind: &str) -> Option<i64> {
        let e = self.event(kind)?;
        e.sort_key
            .map(|k| k / 10_000)
            .or_else(|| year_in(&e.date_text))
    }

    pub(crate) fn lifespan(&self) -> String {
        let b = self
            .event("birth")
            .map(|e| e.date_text.trim())
            .unwrap_or("");
        let d = self
            .event("death")
            .map(|e| e.date_text.trim())
            .unwrap_or("");
        match (b.is_empty(), d.is_empty()) {
            (false, false) => format!("* {b}, † {d}"),
            (false, true) => format!("* {b}"),
            (true, false) => format!("† {d}"),
            _ => String::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct FamilyRow {
    pub(crate) id: FamilyId,
    pub(crate) kind: String,
    p1: Option<PersonId>,
    p2: Option<PersonId>,
    pub(crate) events: Vec<EventRow>,
    pub(crate) children: Vec<(PersonId, String)>,
}

impl FamilyRow {
    pub(crate) fn partners(&self) -> impl Iterator<Item = PersonId> + '_ {
        self.p1.into_iter().chain(self.p2)
    }
}

#[derive(Debug, Default)]
pub(crate) struct TreeData {
    pub(crate) persons: BTreeMap<PersonId, PersonRow>,
    pub(crate) families: BTreeMap<FamilyId, FamilyRow>,
}

impl TreeData {
    pub(crate) fn children_of(&self, p: PersonId) -> Vec<PersonId> {
        self.families
            .values()
            .filter(|f| f.partners().any(|x| x == p))
            .flat_map(|f| f.children.iter().map(|c| c.0))
            .collect()
    }

    pub(crate) fn partners_of(&self, p: PersonId) -> Vec<PersonId> {
        self.families
            .values()
            .filter(|f| f.partners().any(|x| x == p))
            .flat_map(|f| f.partners())
            .filter(|&x| x != p)
            .collect()
    }

    pub(crate) fn parents_of(&self, p: PersonId) -> Vec<PersonId> {
        self.families
            .values()
            .filter(|f| f.children.iter().any(|c| c.0 == p))
            .flat_map(|f| f.partners())
            .collect()
    }

    /// Rodina, ve které je osoba vlastním dítětem.
    fn birth_family(&self, p: PersonId) -> Option<&FamilyRow> {
        self.families
            .values()
            .filter(|f| f.children.iter().any(|c| c.0 == p))
            .min_by_key(|f| f.children.iter().find(|c| c.0 == p).map(|c| c.1 != "birth"))
    }
}

fn read_events(conn: &Connection, owner: &str, id: i64) -> rusqlite::Result<Vec<EventRow>> {
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT e.id, e.kind, e.date_text, e.date_json, e.sort_key, coalesce(pl.name, ''), e.description, e.is_primary, e.unverified, e.verify_note
         FROM event e LEFT JOIN place pl ON pl.id = e.place_id WHERE e.{owner} = ?1
         ORDER BY e.position IS NULL, e.position, e.sort_key IS NULL, e.sort_key, e.id"
    ))?;
    let mut events: Vec<EventRow> = stmt
        .query_map([id], |r| {
            Ok(EventRow {
                id: r.get(0)?,
                kind: r.get(1)?,
                date_text: r.get(2)?,
                date_json: r.get(3)?,
                sort_key: r.get(4)?,
                place: r.get(5)?,
                description: r.get(6)?,
                primary: r.get(7)?,
                unverified: r.get(8)?,
                verify_note: r.get(9)?,
                details: Vec::new(),
                origin: r.get(0)?,
                merged_from: Vec::new(),
            })
        })?
        .collect::<Result<_, _>>()?;
    let mut stmt = conn
        .prepare_cached("SELECT kind, value FROM event_detail WHERE event_id = ?1 ORDER BY id")?;
    for e in &mut events {
        e.details = stmt
            .query_map([e.id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
    }
    Ok(events)
}

pub(crate) fn read_tree(conn: &Connection) -> Result<TreeData, StoreError> {
    let mut data = TreeData::default();
    let mut stmt = conn.prepare(
        "SELECT id, sex, living, locked, coalesce(nullif(trim(legacy_id), ''), CAST(id AS TEXT)),
                portrait_media_id, created_at, father_unknown FROM person ORDER BY id",
    )?;
    let rows: Vec<PersonRow> = stmt
        .query_map([], |r| {
            Ok(PersonRow {
                id: r.get(0)?,
                sex: r.get(1)?,
                living: r.get(2)?,
                locked: r.get(3)?,
                ident: r.get(4)?,
                portrait: r.get(5)?,
                created: r.get(6)?,
                father_unknown: r.get(7)?,
                ..Default::default()
            })
        })?
        .collect::<Result<_, _>>()?;
    let mut names = conn.prepare(
        "SELECT kind, given, surname, prefix_title, suffix_title FROM person_name WHERE person_id = ?1 ORDER BY position",
    )?;
    let mut attrs = conn.prepare(
        "SELECT kind, value FROM person_attribute WHERE person_id = ?1 ORDER BY kind, position",
    )?;
    let mut notes = conn.prepare("SELECT kind, text FROM note WHERE person_id = ?1 ORDER BY id")?;
    let mut media = conn.prepare(
        "SELECT media_id FROM media_link WHERE person_id = ?1 ORDER BY position, media_id",
    )?;
    let mut groups = conn.prepare(
        "SELECT g.name FROM group_member m JOIN person_group g ON g.id = m.group_id WHERE m.person_id = ?1",
    )?;
    for mut p in rows {
        p.names = names
            .query_map([p.id], |r| {
                Ok(NameRow {
                    kind: r.get(0)?,
                    given: r.get(1)?,
                    surname: r.get(2)?,
                    prefix: r.get(3)?,
                    suffix: r.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        p.attributes = attrs
            .query_map([p.id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        p.notes = notes
            .query_map([p.id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        p.media = media
            .query_map([p.id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        p.groups = groups
            .query_map([p.id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        p.events = read_events(conn, "person_id", p.id)?;
        data.persons.insert(p.id, p);
    }
    let mut stmt = conn.prepare("SELECT id, kind, partner1, partner2 FROM family ORDER BY id")?;
    let fams: Vec<FamilyRow> = stmt
        .query_map([], |r| {
            Ok(FamilyRow {
                id: r.get(0)?,
                kind: r.get(1)?,
                p1: r.get(2)?,
                p2: r.get(3)?,
                ..Default::default()
            })
        })?
        .collect::<Result<_, _>>()?;
    let mut children = conn.prepare(
        "SELECT person_id, relation FROM family_child WHERE family_id = ?1 ORDER BY position, person_id",
    )?;
    for mut f in fams {
        f.children = children
            .query_map([f.id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        f.events = read_events(conn, "family_id", f.id)?;
        data.families.insert(f.id, f);
    }
    Ok(data)
}

// ───────────────────────── porovnávání jmen ─────────────────────────

/// Malá písmena bez diakritiky (pro porovnání jmen).
pub fn fold(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'ä' | 'à' | 'â' | 'ą' | 'ã' => 'a',
            'č' | 'ć' | 'ç' => 'c',
            'ď' => 'd',
            'é' | 'ě' | 'ë' | 'è' | 'ê' | 'ę' => 'e',
            'í' | 'ï' | 'î' => 'i',
            'ľ' | 'ĺ' | 'ł' => 'l',
            'ň' | 'ń' | 'ñ' => 'n',
            'ó' | 'ô' | 'ö' | 'ò' | 'õ' => 'o',
            'ř' | 'ŕ' => 'r',
            'š' | 'ś' => 's',
            'ť' => 't',
            'ú' | 'ů' | 'ü' | 'ù' | 'û' => 'u',
            'ý' | 'ÿ' => 'y',
            'ž' | 'ź' | 'ż' => 'z',
            'ß' => 's',
            c => c,
        })
        .collect()
}

/// Základ příjmení bez ženské koncovky (novakova → novak, novotna → novotn).
pub(crate) fn surname_base(s: &str) -> String {
    for suffix in ["ova", "a", "y"] {
        if let Some(base) = s.strip_suffix(suffix)
            && base.chars().count() >= 3
        {
            return base.to_string();
        }
    }
    s.to_string()
}

pub(crate) fn year_in(text: &str) -> Option<i64> {
    let digits: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < digits.len() {
        if digits[i].is_ascii_digit() {
            let start = i;
            while i < digits.len() && digits[i].is_ascii_digit() {
                i += 1;
            }
            if i - start == 4 {
                return digits[start..i].iter().collect::<String>().parse().ok();
            }
        } else {
            i += 1;
        }
    }
    None
}

fn sex_compatible(a: &PersonRow, b: &PersonRow) -> bool {
    a.sex == b.sex || a.sex == "U" || b.sex == "U"
}

/// Údaje se neodporují (chybějící údaj nevadí).
fn years_compatible(a: Option<i64>, b: Option<i64>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a - b).abs() <= 1,
        _ => true,
    }
}

fn names_match(a: &PersonRow, b: &PersonRow) -> bool {
    let ga = a.given_key();
    !ga.is_empty()
        && ga == b.given_key()
        && (a.surname_keys().is_empty()
            || b.surname_keys().is_empty()
            || !a.surname_keys().is_disjoint(&b.surname_keys()))
}

fn compatible(a: &PersonRow, b: &PersonRow) -> bool {
    sex_compatible(a, b)
        && years_compatible(a.year("birth"), b.year("birth"))
        && years_compatible(a.year("death"), b.year("death"))
}

// ───────────────────────── návrh shodných osob ─────────────────────────

/// Volby rozpoznání shodných osob.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchOptions {
    /// Osoby se stejným ID jsou shodné, když souhlasí aspoň jméno nebo příjmení.
    #[serde(default)]
    pub same_ident: bool,
}

/// Osoba druhého rodokmenu v seznamu pro spojení.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MergePerson {
    pub id: PersonId,
    pub name: String,
    pub sex: String,
    pub lifespan: String,
    pub ident: String,
    /// Rodiče jménem (pro rozlišení osob se stejným jménem).
    pub parents: String,
    /// Navržená shodná osoba tohoto rodokmenu.
    pub matched: Option<PersonId>,
    /// Proč se osoby považují za shodné.
    pub reason: String,
}

/// Návrh spojení: osoby druhého rodokmenu s navrženými shodnými osobami.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MergeProposal {
    pub persons: Vec<MergePerson>,
    pub families: usize,
    pub media: usize,
}

/// Navrhne shodné osoby (klíč: osoba druhého rodokmenu, hodnota: osoba tohoto a důvod).
fn propose(
    this: &TreeData,
    other: &TreeData,
    opts: MatchOptions,
) -> HashMap<PersonId, (PersonId, String)> {
    let mut map: HashMap<PersonId, (PersonId, String)> = HashMap::new();
    let mut taken: HashSet<PersonId> = HashSet::new();

    // Přijme dvojici, jen když je jednoznačná z obou stran.
    let accept = |map: &mut HashMap<PersonId, (PersonId, String)>,
                  taken: &mut HashSet<PersonId>,
                  found: Vec<(PersonId, PersonId)>,
                  reason: &str| {
        let mut by_other: HashMap<PersonId, Vec<PersonId>> = HashMap::new();
        let mut by_this: HashMap<PersonId, Vec<PersonId>> = HashMap::new();
        for &(o, t) in &found {
            by_other.entry(o).or_default().push(t);
            by_this.entry(t).or_default().push(o);
        }
        let mut changed = false;
        for (o, ts) in by_other {
            if ts.len() == 1
                && by_this[&ts[0]].len() == 1
                && !map.contains_key(&o)
                && taken.insert(ts[0])
            {
                map.insert(o, (ts[0], reason.to_string()));
                changed = true;
            }
        }
        changed
    };

    let index: HashMap<String, Vec<&PersonRow>> =
        this.persons.values().fold(HashMap::new(), |mut m, p| {
            m.entry(p.given_key()).or_default().push(p);
            m
        });
    let candidates = |o: &PersonRow| -> Vec<&PersonRow> {
        index
            .get(&o.given_key())
            .map(|v| {
                v.iter()
                    .copied()
                    .filter(|t| names_match(t, o) && compatible(t, o))
                    .collect()
            })
            .unwrap_or_default()
    };

    // 1. stejné jméno a celé datum narození
    let found: Vec<_> = other
        .persons
        .values()
        .flat_map(|o| {
            let date = o
                .event("birth")
                .map(|e| e.date_text.trim().to_string())
                .unwrap_or_default();
            candidates(o)
                .into_iter()
                .filter(move |t| {
                    !date.is_empty()
                        && t.event("birth").map(|e| e.date_text.trim()) == Some(date.as_str())
                })
                .map(move |t| (o.id, t.id))
        })
        .collect();
    accept(
        &mut map,
        &mut taken,
        found,
        &tr!("merge.reason.name_birth_date"),
    );

    // 2. stejné jméno a rok narození
    let found: Vec<_> = other
        .persons
        .values()
        .filter(|o| !map.contains_key(&o.id))
        .flat_map(|o| {
            candidates(o)
                .into_iter()
                .filter(|t| !taken.contains(&t.id))
                .filter(move |t| o.year("birth").is_some() && t.year("birth") == o.year("birth"))
                .map(move |t| (o.id, t.id))
        })
        .collect();
    accept(
        &mut map,
        &mut taken,
        found,
        &tr!("merge.reason.name_birth_year"),
    );

    // 3. stejné ID a aspoň jméno nebo příjmení (volba jako v Ancestry 1)
    if opts.same_ident {
        let by_ident: HashMap<&str, &PersonRow> = this
            .persons
            .values()
            .map(|p| (p.ident.as_str(), p))
            .collect();
        let found: Vec<_> = other
            .persons
            .values()
            .filter(|o| !map.contains_key(&o.id))
            .filter_map(|o| {
                let t = by_ident.get(o.ident.as_str())?;
                let one_same = (!o.given_key().is_empty() && o.given_key() == t.given_key())
                    || !o.surname_keys().is_disjoint(&t.surname_keys());
                (one_same && sex_compatible(t, o) && !taken.contains(&t.id)).then_some((o.id, t.id))
            })
            .collect();
        accept(&mut map, &mut taken, found, &tr!("merge.reason.same_id"));
    }

    // 4. příbuzní už spojených osob se stejným jménem (děti, partneři, rodiče)
    loop {
        let mut found = Vec::new();
        for (&o, &(t, _)) in &map {
            let pairs = [
                (other.children_of(o), this.children_of(t)),
                (other.partners_of(o), this.partners_of(t)),
                (other.parents_of(o), this.parents_of(t)),
            ];
            for (os, ts) in pairs {
                for oc in os.iter().filter(|x| !map.contains_key(x)) {
                    let Some(op) = other.persons.get(oc) else {
                        continue;
                    };
                    for tc in ts.iter().filter(|x| !taken.contains(x)) {
                        let Some(tp) = this.persons.get(tc) else {
                            continue;
                        };
                        if !op.given_key().is_empty()
                            && op.given_key() == tp.given_key()
                            && compatible(tp, op)
                        {
                            found.push((*oc, *tc));
                        }
                    }
                }
            }
        }
        found.sort();
        found.dedup();
        if !accept(&mut map, &mut taken, found, &tr!("merge.reason.relative")) {
            break;
        }
    }
    map
}

impl Store {
    /// Navrhne, které osoby rodokmenu `other` jsou shodné s osobami tohoto rodokmenu.
    pub fn merge_proposal(
        &self,
        other: &Store,
        opts: MatchOptions,
    ) -> Result<MergeProposal, StoreError> {
        let this = read_tree(&self.conn)?;
        let data = read_tree(&other.conn)?;
        let map = propose(&this, &data, opts);
        let persons = data
            .persons
            .values()
            .map(|p| {
                let parents = data
                    .parents_of(p.id)
                    .iter()
                    .filter_map(|x| data.persons.get(x))
                    .map(|x| x.display())
                    .collect::<Vec<_>>()
                    .join(" a ");
                MergePerson {
                    id: p.id,
                    name: p.display(),
                    sex: p.sex.clone(),
                    lifespan: p.lifespan(),
                    ident: p.ident.clone(),
                    parents,
                    matched: map.get(&p.id).map(|m| m.0),
                    reason: map.get(&p.id).map(|m| m.1.clone()).unwrap_or_default(),
                }
            })
            .collect();
        let media: i64 = other
            .conn
            .query_row("SELECT count(*) FROM media", [], |r| r.get(0))?;
        Ok(MergeProposal {
            persons,
            families: data.families.len(),
            media: media as usize,
        })
    }
}

// ───────────────────────── rozdíly a spojení ─────────────────────────

/// Dvojice shodných osob: osoba druhého rodokmenu → osoba tohoto.
pub type MergePairs = BTreeMap<PersonId, PersonId>;

/// Údaj, který se u shodných osob nebo svazků liší; uživatel vybere správnou hodnotu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MergeConflict {
    /// Jednoznačný klíč pro volbu.
    pub key: String,
    /// Čeho se rozdíl týká (jméno osoby, svazek …).
    pub subject: String,
    /// Osoba tohoto rodokmenu (pro přechod na kartu).
    pub person: Option<PersonId>,
    /// Název údaje („Datum narození“ …).
    pub label: String,
    pub this_value: String,
    pub other_value: String,
    /// U portrétů: fotka tohoto a druhého rodokmenu (pro porovnání obrázků).
    pub this_media: Option<MediaId>,
    pub other_media: Option<MediaId>,
}

/// Volby u rozdílných údajů: klíč → `true` = převzít hodnotu z druhého rodokmenu.
pub type MergeChoices = HashMap<String, bool>;

/// Výsledek spojení.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeReport {
    pub added_persons: usize,
    pub merged_persons: usize,
    pub added_families: usize,
    pub merged_families: usize,
    pub added_media: usize,
    pub same_media: usize,
}

pub(crate) const SINGLE_EVENTS: &[&str] = &[
    "birth",
    "baptism",
    "confirmation",
    "death",
    "burial",
    "marriage",
    "divorce",
];
const SINGLE_ATTRIBUTES: &[&str] = &[
    "religion",
    "nationality",
    "citizenship",
    "custom1",
    "custom2",
    "custom3",
    "custom4",
    "custom5",
];

/// Popisek části události („Datum narození“): `field` je `date`, `place` nebo `description`.
fn event_field_label(field: &str, kind: &str) -> String {
    crate::i18n::text_opt(&format!("merge.{field}.{kind}")).map_or_else(
        || {
            crate::i18n::fill(
                crate::i18n::text(&format!("merge.{field}.other")),
                &[("event", &crate::i18n::event_label(kind))],
            )
        },
        str::to_string,
    )
}

fn attribute_label(kind: &str) -> String {
    match crate::i18n::text_opt(&format!("attr.{kind}")) {
        Some(t) => t.to_string(),
        None => tr!("merge.attr_other", kind = kind),
    }
}

/// Popisek části jména podle druhu jména: `field` je `prefix`, `given`, `surname` nebo `suffix`.
fn name_field_label(field: &str, kind: &str) -> String {
    let kind = match kind {
        "birth" | "married" | "nickname" => kind,
        _ => "primary",
    };
    crate::i18n::text(&format!("merge.name.{kind}.{field}")).to_string()
}

pub(crate) fn union_label(kind: &str) -> &'static str {
    crate::i18n::text(match kind {
        "married" => "merge.union.married",
        "divorced" => "merge.union.divorced",
        _ => "merge.union.partners",
    })
}

/// Rozhodování o rozdílných údajích. Při zjišťování rozdílů (`collect`) je zapisuje,
/// při spojení použije volby uživatele (výchozí je hodnota tohoto rodokmenu).
pub(crate) struct Decider<'a> {
    pub(crate) choices: &'a MergeChoices,
    pub(crate) conflicts: Vec<MergeConflict>,
    pub(crate) subject: String,
    pub(crate) person: Option<PersonId>,
}

impl Decider<'_> {
    /// Vrací `true`, má-li se vzít hodnota druhého rodokmenu.
    pub(crate) fn pick(&mut self, key: String, label: &str, this: &str, other: &str) -> bool {
        let (t, o) = (this.trim(), other.trim());
        if t == o || o.is_empty() || o == "?" {
            return false;
        }
        if t.is_empty() || t == "?" {
            return true;
        }
        let take = self.choices.get(&key).copied().unwrap_or(false);
        self.conflicts.push(MergeConflict {
            key,
            subject: self.subject.clone(),
            person: self.person,
            label: label.to_string(),
            this_value: t.to_string(),
            other_value: o.to_string(),
            this_media: None,
            other_media: None,
        });
        take
    }
}

/// Spojení jedné události jednoho druhu (narození, sňatek …): datum a místo zvlášť.
fn merge_single_event(d: &mut Decider, key: &str, this: &mut EventRow, other: &EventRow) {
    let took_date = d.pick(
        format!("{key}:date"),
        &event_field_label("date", &this.kind),
        &this.date_text,
        &other.date_text,
    );
    let mut took_other = false;
    if took_date {
        this.date_text = other.date_text.clone();
        this.date_json = other.date_json.clone();
        this.sort_key = other.sort_key;
    }
    if d.pick(
        format!("{key}:place"),
        &event_field_label("place", &this.kind),
        &this.place,
        &other.place,
    ) {
        this.place = other.place.clone();
        took_other = true;
    }
    if d.pick(
        format!("{key}:description"),
        &event_field_label("description", &this.kind),
        &this.description,
        &other.description,
    ) {
        this.description = other.description.clone();
        took_other = true;
    }
    // „k ověření“ jde s datem; převzaté neověřené místo nebo popis značku přidají
    let keeps = this.unverified && !took_date;
    let adds = other.unverified && (took_date || took_other);
    let mut notes: Vec<&str> = Vec::new();
    for (used, note) in [(keeps, &this.verify_note), (adds, &other.verify_note)] {
        let note = note.trim();
        if used && !note.is_empty() && !notes.contains(&note) {
            notes.push(note);
        }
    }
    this.verify_note = notes.join("; ");
    this.unverified = keeps || adds;
    for det in &other.details {
        if !this.details.contains(det) {
            this.details.push(det.clone());
        }
    }
    this.merged_from.push(other.origin);
}

/// Spojí události: jednorázové po druzích, ostatní (bydliště, povolání …) sjednotí.
pub(crate) fn merge_events(
    d: &mut Decider,
    key: &str,
    this: &mut Vec<EventRow>,
    other: &[EventRow],
) {
    for kind in SINGLE_EVENTS {
        let Some(o) = other
            .iter()
            .filter(|e| e.kind == *kind)
            .max_by_key(|e| e.primary)
        else {
            continue;
        };
        match this
            .iter_mut()
            .filter(|e| e.kind == *kind)
            .max_by_key(|e| e.primary)
        {
            Some(t) => merge_single_event(d, &format!("{key}:event:{kind}"), t, o),
            None => this.push(EventRow { id: 0, ..o.clone() }),
        }
    }
    for o in other
        .iter()
        .filter(|e| !SINGLE_EVENTS.contains(&e.kind.as_str()))
    {
        match this.iter_mut().find(|t| t.same(o)) {
            Some(t) => t.merged_from.push(o.origin),
            None => this.push(EventRow { id: 0, ..o.clone() }),
        }
    }
}

/// Spojená podoba osoby (zapisuje se do tohoto rodokmenu).
pub(crate) fn merge_person(
    d: &mut Decider,
    key: &str,
    this: &PersonRow,
    other: &PersonRow,
) -> PersonRow {
    let mut p = this.clone();
    if p.sex == "U" {
        p.sex = other.sex.clone();
    }
    p.living = this.living && other.living;
    p.locked = this.locked || other.locked;
    p.father_unknown = this.father_unknown || other.father_unknown;
    p.created = match (&this.created, &other.created) {
        (Some(a), Some(b)) => Some(a.min(b).clone()),
        (a, b) => a.clone().or(b.clone()),
    };
    for on in &other.names {
        match p.names.iter_mut().find(|n| n.kind == on.kind) {
            Some(tn) => {
                let k = format!("{key}:name:{}", on.kind);
                if d.pick(
                    format!("{k}:prefix"),
                    &name_field_label("prefix", &on.kind),
                    &tn.prefix,
                    &on.prefix,
                ) {
                    tn.prefix = on.prefix.clone();
                }
                if d.pick(
                    format!("{k}:given"),
                    &name_field_label("given", &on.kind),
                    &tn.given,
                    &on.given,
                ) {
                    tn.given = on.given.clone();
                }
                if d.pick(
                    format!("{k}:surname"),
                    &name_field_label("surname", &on.kind),
                    &tn.surname,
                    &on.surname,
                ) {
                    tn.surname = on.surname.clone();
                }
                if d.pick(
                    format!("{k}:suffix"),
                    &name_field_label("suffix", &on.kind),
                    &tn.suffix,
                    &on.suffix,
                ) {
                    tn.suffix = on.suffix.clone();
                }
            }
            None => p.names.push(on.clone()),
        }
    }
    merge_events(d, key, &mut p.events, &other.events);
    for (kind, value) in &other.attributes {
        let existing: Vec<usize> = p
            .attributes
            .iter()
            .enumerate()
            .filter(|(_, a)| &a.0 == kind)
            .map(|(i, _)| i)
            .collect();
        if SINGLE_ATTRIBUTES.contains(&kind.as_str()) && existing.len() == 1 {
            let i = existing[0];
            let current = p.attributes[i].1.clone();
            if d.pick(
                format!("{key}:attr:{kind}"),
                &attribute_label(kind),
                &current,
                value,
            ) {
                p.attributes[i].1 = value.clone();
            }
        } else if !p
            .attributes
            .iter()
            .any(|a| &a.0 == kind && a.1.trim() == value.trim())
        {
            p.attributes.push((kind.clone(), value.clone()));
        }
    }
    for (kind, text) in &other.notes {
        let t = text.trim();
        if !t.is_empty() && !p.notes.iter().any(|n| &n.0 == kind && n.1.contains(t)) {
            p.notes.push((kind.clone(), text.clone()));
        }
    }
    for g in &other.groups {
        if !p.groups.contains(g) {
            p.groups.push(g.clone());
        }
    }
    p
}

/// Shodná rodina tohoto rodokmenu k rodině druhého (podle partnerů a dětí).
fn matching_family(this: &TreeData, other_fam: &FamilyRow, map: &MergePairs) -> Option<FamilyId> {
    let partners: BTreeSet<PersonId> = other_fam
        .partners()
        .filter_map(|p| map.get(&p).copied())
        .collect();
    let all_partners_matched = other_fam.partners().count() == partners.len();
    let children: BTreeSet<PersonId> = other_fam
        .children
        .iter()
        .filter_map(|c| map.get(&c.0).copied())
        .collect();
    this.families
        .values()
        .filter(|f| {
            let fp: BTreeSet<PersonId> = f.partners().collect();
            let share_child = f.children.iter().any(|c| children.contains(&c.0));
            if partners.len() == 2 && all_partners_matched {
                fp == partners
            } else if !partners.is_empty() {
                partners.is_subset(&fp) && (share_child || fp.len() == partners.len())
            } else {
                share_child && fp.is_empty()
            }
        })
        .map(|f| f.id)
        .min()
}

pub(crate) fn place_id(conn: &Connection, name: &str) -> Result<Option<i64>, StoreError> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(None);
    }
    if let Some(id) = conn
        .query_row("SELECT id FROM place WHERE name = ?1", [name], |r| r.get(0))
        .optional()?
    {
        return Ok(Some(id));
    }
    conn.execute("INSERT INTO place (name) VALUES (?1)", [name])?;
    Ok(Some(conn.last_insert_rowid()))
}

/// Zapíše události osoby nebo rodiny (stávající upraví, nové vloží, chybějící smaže).
/// Vrátí dvojice (událost tohoto rodokmenu, událost druhého rodokmenu), ze kterých
/// se potom převezmou prameny a propojené osoby.
pub(crate) fn write_events(
    conn: &Connection,
    owner: &str,
    owner_id: i64,
    events: &[EventRow],
) -> Result<Vec<(i64, i64)>, StoreError> {
    let mut origins = Vec::new();
    let keep: Vec<i64> = events.iter().map(|e| e.id).filter(|&id| id != 0).collect();
    let existing: Vec<i64> = conn
        .prepare(&format!("SELECT id FROM event WHERE {owner} = ?1"))?
        .query_map([owner_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for id in existing.iter().filter(|id| !keep.contains(id)) {
        conn.execute("DELETE FROM event WHERE id = ?1", [id])?;
    }
    // hlavní položka: ta, kterou rodokmen už označuje, jinak první daného druhu
    let mut seen: Vec<&str> = Vec::new();
    let marked: Vec<&str> = events
        .iter()
        .filter(|e| e.primary)
        .map(|e| e.kind.as_str())
        .collect();
    for (position, e) in events.iter().enumerate() {
        let primary = if marked.contains(&e.kind.as_str()) {
            e.primary && !seen.contains(&e.kind.as_str())
        } else {
            !seen.contains(&e.kind.as_str())
        };
        if primary {
            seen.push(&e.kind);
        }
        let position = position as i64;
        let place = place_id(conn, &e.place)?;
        let id = if e.id != 0 && existing.contains(&e.id) {
            conn.execute(
                "UPDATE event SET date_text = ?2, date_json = ?3, sort_key = ?4, place_id = ?5,
                    description = ?6, is_primary = ?7, unverified = ?8, verify_note = ?9 WHERE id = ?1",
                params![
                    e.id,
                    e.date_text,
                    e.date_json,
                    e.sort_key,
                    place,
                    e.description,
                    primary,
                    e.unverified,
                    e.verify_note
                ],
            )?;
            // údaje, které zůstávají, se nepřepisují (nesou odkazy na osoby)
            let old: Vec<(i64, String, String)> = conn
                .prepare_cached("SELECT id, kind, value FROM event_detail WHERE event_id = ?1")?
                .query_map([e.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<Result<_, _>>()?;
            for (did, k, v) in &old {
                if !e.details.iter().any(|(dk, dv)| dk == k && dv == v) {
                    conn.execute("DELETE FROM event_detail WHERE id = ?1", [did])?;
                }
            }
            for o in &e.merged_from {
                origins.push((e.id, *o));
            }
            e.id
        } else {
            conn.execute(
                &format!(
                    "INSERT INTO event (kind, {owner}, date_text, date_json, sort_key, place_id, description, is_primary, position, unverified, verify_note)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)"
                ),
                params![e.kind, owner_id, e.date_text, e.date_json, e.sort_key, place, e.description, primary, position, e.unverified, e.verify_note],
            )?;
            let id = conn.last_insert_rowid();
            origins.push((id, e.origin));
            for o in &e.merged_from {
                origins.push((id, *o));
            }
            id
        };
        for (kind, value) in &e.details {
            let present: bool = conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM event_detail WHERE event_id = ?1 AND kind = ?2 AND value = ?3)",
                params![id, kind, value],
                |r| r.get(0),
            )?;
            if !present {
                conn.execute(
                    "INSERT INTO event_detail (event_id, kind, value) VALUES (?1, ?2, ?3)",
                    params![id, kind, value],
                )?;
            }
        }
    }
    Ok(origins)
}

pub(crate) fn write_person_data(
    conn: &Connection,
    p: &PersonRow,
) -> Result<Vec<(i64, i64)>, StoreError> {
    conn.execute(
        "UPDATE person SET sex = ?2, living = ?3, locked = ?4, created_at = ?5, changed_at = ?6, father_unknown = ?7 WHERE id = ?1",
        params![p.id, p.sex, p.living, p.locked, p.created, crate::edit::now_iso(), p.father_unknown],
    )?;
    conn.execute("DELETE FROM person_name WHERE person_id = ?1", [p.id])?;
    for (pos, n) in p.names.iter().enumerate() {
        conn.execute(
            "INSERT INTO person_name (person_id, position, kind, given, surname, prefix_title, suffix_title)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![p.id, pos as i64, n.kind, n.given, n.surname, n.prefix, n.suffix],
        )?;
    }
    conn.execute("DELETE FROM person_attribute WHERE person_id = ?1", [p.id])?;
    for (pos, (kind, value)) in p.attributes.iter().enumerate() {
        conn.execute(
            "INSERT INTO person_attribute (person_id, kind, position, value) VALUES (?1, ?2, ?3, ?4)",
            params![p.id, kind, pos as i64, value],
        )?;
    }
    conn.execute("DELETE FROM note WHERE person_id = ?1", [p.id])?;
    for (kind, text) in &p.notes {
        conn.execute(
            "INSERT INTO note (person_id, kind, text) VALUES (?1, ?2, ?3)",
            params![p.id, kind, text],
        )?;
    }
    let origins = write_events(conn, "person_id", p.id, &p.events)?;
    for g in &p.groups {
        let gid: i64 = match conn
            .query_row("SELECT id FROM person_group WHERE name = ?1", [g], |r| {
                r.get(0)
            })
            .optional()?
        {
            Some(id) => id,
            None => {
                conn.execute("INSERT INTO person_group (name) VALUES (?1)", [g])?;
                conn.last_insert_rowid()
            }
        };
        conn.execute(
            "INSERT OR IGNORE INTO group_member (group_id, person_id) VALUES (?1, ?2)",
            [gid, p.id],
        )?;
    }
    Ok(origins)
}

/// Volný identifikátor pro novou osobu (jako v Ancestry 1: případně s „_“ na konci).
fn free_ident(conn: &Connection, wanted: &str, id: PersonId) -> Result<String, StoreError> {
    let used = |s: &str| -> Result<bool, StoreError> {
        Ok(conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM person WHERE id <> ?2 AND coalesce(nullif(trim(legacy_id), ''), CAST(id AS TEXT)) = ?1)",
            params![s, id],
            |r| r.get(0),
        )?)
    };
    let mut ident = wanted.trim().to_string();
    if ident.is_empty() || used(&ident)? {
        ident = id.to_string();
    }
    while used(&ident)? {
        ident.push('_');
    }
    Ok(ident)
}

fn next_union_position(conn: &Connection, person: PersonId) -> Result<i64, StoreError> {
    Ok(conn.query_row(
        "SELECT coalesce(max(CASE WHEN partner1 = ?1 THEN position1 ELSE position2 END) + 1, 0)
         FROM family WHERE partner1 = ?1 OR partner2 = ?1",
        [person],
        |r| r.get(0),
    )?)
}

/// Převod fotek a souborů: shodný obsah (nebo shodná cesta u odkazu) se nevkládá znovu.
struct MediaCopier<'a> {
    other: &'a Connection,
    map: HashMap<MediaId, MediaId>,
    added: usize,
    same: usize,
}

impl MediaCopier<'_> {
    fn copy(&mut self, conn: &Connection, id: MediaId) -> Result<Option<MediaId>, StoreError> {
        if let Some(&m) = self.map.get(&id) {
            return Ok(Some(m));
        }
        type Row = (
            String,
            String,
            String,
            String,
            String,
            Option<String>,
            Option<Vec<u8>>,
        );
        let row: Option<Row> = self
            .other
            .query_row(
                "SELECT kind, title, year, comment, file_type, linked_path, data FROM media WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
            )
            .optional()?;
        let Some((kind, title, year, comment, file_type, linked, data)) = row else {
            return Ok(None);
        };
        let existing: Option<MediaId> = match (&data, &linked) {
            (Some(bytes), _) => conn
                .query_row(
                    "SELECT id FROM media WHERE data IS NOT NULL AND length(data) = ?1 AND data = ?2 ORDER BY id LIMIT 1",
                    params![bytes.len() as i64, bytes],
                    |r| r.get(0),
                )
                .optional()?,
            (None, Some(path)) => conn
                .query_row(
                    "SELECT id FROM media WHERE data IS NULL AND linked_path = ?1 ORDER BY id LIMIT 1",
                    [path],
                    |r| r.get(0),
                )
                .optional()?,
            _ => None,
        };
        let new_id = match existing {
            Some(m) => {
                self.same += 1;
                // doplní popis, pokud ho tento rodokmen nemá
                conn.execute(
                    "UPDATE media SET title = CASE WHEN title = '' THEN ?2 ELSE title END,
                        year = CASE WHEN year = '' THEN ?3 ELSE year END,
                        comment = CASE WHEN comment = '' THEN ?4 ELSE comment END,
                        kind = CASE WHEN kind = 'portrait' AND ?5 <> 'portrait' THEN ?5 ELSE kind END
                     WHERE id = ?1",
                    params![m, title, year, comment, kind],
                )?;
                m
            }
            None => {
                conn.execute(
                    "INSERT INTO media (kind, title, year, comment, file_type, linked_path, data)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![kind, title, year, comment, file_type, linked, data],
                )?;
                self.added += 1;
                conn.last_insert_rowid()
            }
        };
        self.map.insert(id, new_id);
        Ok(Some(new_id))
    }
}

/// Jsou dvě média (v tomto a druhém rodokmenu) stejná?
fn same_media(
    this: &Connection,
    a: MediaId,
    other: &Connection,
    b: MediaId,
) -> Result<bool, StoreError> {
    type Row = (Option<String>, Option<Vec<u8>>);
    let get = |c: &Connection, id: MediaId| -> Result<Option<Row>, StoreError> {
        Ok(c.query_row(
            "SELECT linked_path, data FROM media WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
    };
    Ok(match (get(this, a)?, get(other, b)?) {
        (Some((_, Some(x))), Some((_, Some(y)))) => x == y,
        (Some((Some(x), None)), Some((Some(y), None))) => x == y,
        _ => false,
    })
}

impl Store {
    /// Údaje, které se u shodných osob a svazků liší (uživatel u nich vybere správnou hodnotu).
    pub fn merge_conflicts(
        &self,
        other: &Store,
        pairs: &MergePairs,
    ) -> Result<Vec<MergeConflict>, StoreError> {
        let this = read_tree(&self.conn)?;
        let data = read_tree(&other.conn)?;
        let empty = MergeChoices::new();
        let mut d = Decider {
            choices: &empty,
            conflicts: Vec::new(),
            subject: String::new(),
            person: None,
        };
        plan_persons(&mut d, &this, &data, pairs, &self.conn, &other.conn)?;
        plan_families(&mut d, &this, &data, pairs);
        Ok(d.conflicts)
    }

    /// Spojí do tohoto rodokmenu rodokmen `other` jako jeden krok historie.
    pub fn merge_from(
        &mut self,
        other: &Store,
        pairs: &MergePairs,
        choices: &MergeChoices,
        other_name: &str,
    ) -> Result<MergeReport, StoreError> {
        let this = read_tree(&self.conn)?;
        let data = read_tree(&other.conn)?;
        for (o, t) in pairs {
            if !data.persons.contains_key(o) || !this.persons.contains_key(t) {
                return Err(StoreError::Invalid(tr!("merge.persons_gone")));
            }
        }
        if pairs.values().collect::<HashSet<_>>().len() != pairs.len() {
            return Err(StoreError::Invalid(tr!("merge.person_twice")));
        }
        let label = if other_name.trim().is_empty() {
            tr!("history.merge_trees")
        } else {
            tr!("history.merge_with", name = other_name.trim())
        };
        self.edit(&label, |conn| {
            apply(conn, &this, &data, pairs, choices, &other.conn)
        })
    }
}

/// Spojené podoby shodných osob (a zjištěné rozdíly).
fn plan_persons(
    d: &mut Decider,
    this: &TreeData,
    other: &TreeData,
    pairs: &MergePairs,
    this_conn: &Connection,
    other_conn: &Connection,
) -> Result<Vec<(PersonRow, Option<MediaId>)>, StoreError> {
    let mut out = Vec::new();
    for (o, t) in pairs {
        let (tp, op) = (&this.persons[t], &other.persons[o]);
        d.subject = tp.display();
        d.person = Some(*t);
        let key = format!("p{t}");
        let merged = merge_person(d, &key, tp, op);
        // Portrét: převezme se, když ho tento rodokmen nemá; různé portréty volí uživatel.
        let mut other_portrait = None;
        if let Some(om) = op.portrait {
            match tp.portrait {
                None => other_portrait = Some(om),
                Some(tm) if !same_media(this_conn, tm, other_conn, om)? => {
                    let k = format!("{key}:portrait");
                    if d.choices.get(&k).copied().unwrap_or(false) {
                        other_portrait = Some(om);
                    }
                    d.conflicts.push(MergeConflict {
                        key: k,
                        subject: d.subject.clone(),
                        person: Some(*t),
                        label: tr!("merge.portrait"),
                        this_value: String::new(),
                        other_value: String::new(),
                        this_media: Some(tm),
                        other_media: Some(om),
                    });
                }
                Some(_) => {}
            }
        }
        out.push((merged, other_portrait));
    }
    Ok(out)
}

/// Co se stane s rodinou druhého rodokmenu.
enum FamilyPlan {
    /// Shoduje se s rodinou tohoto rodokmenu; spojený druh svazku a události.
    Merge {
        this: FamilyId,
        kind: String,
        events: Vec<EventRow>,
    },
    /// Nová rodina; děti, které zůstanou u původních rodičů v tomto rodokmenu, se vynechají.
    New { skip_children: Vec<PersonId> },
}

fn plan_families(
    d: &mut Decider,
    this: &TreeData,
    other: &TreeData,
    pairs: &MergePairs,
) -> Vec<(FamilyId, FamilyPlan)> {
    let name = |id: PersonId| {
        this.persons
            .get(&id)
            .map(|p| p.display())
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    for of in other.families.values() {
        match matching_family(this, of, pairs) {
            Some(tf) => {
                let fam = &this.families[&tf];
                d.subject = crate::i18n::join_and(fam.partners().map(name).collect());
                d.person = fam.partners().next();
                let key = format!("f{tf}");
                let mut kind = fam.kind.clone();
                if d.pick(
                    format!("{key}:kind"),
                    &tr!("merge.union_kind"),
                    union_label(&fam.kind),
                    union_label(&of.kind),
                ) {
                    kind = of.kind.clone();
                }
                let mut events = fam.events.clone();
                merge_events(d, &key, &mut events, &of.events);
                out.push((
                    of.id,
                    FamilyPlan::Merge {
                        this: tf,
                        kind,
                        events,
                    },
                ));
            }
            None => {
                // Dítě, které už v tomto rodokmenu má jiné rodiče: rozhodne uživatel.
                let mut skip = Vec::new();
                for (child, relation) in &of.children {
                    let Some(&tc) = pairs.get(child) else {
                        continue;
                    };
                    if relation != "birth" {
                        continue;
                    }
                    let Some(current) = this.birth_family(tc) else {
                        continue;
                    };
                    let names =
                        |f: &FamilyRow| crate::i18n::join_and(f.partners().map(name).collect());
                    let other_parents = crate::i18n::join_and(
                        of.partners()
                            .map(|p| match pairs.get(&p) {
                                Some(&t) => name(t),
                                None => other
                                    .persons
                                    .get(&p)
                                    .map(|x| x.display())
                                    .unwrap_or_default(),
                            })
                            .collect(),
                    );
                    d.subject = name(tc);
                    d.person = Some(tc);
                    let this_parents = names(current);
                    let take = d.pick(
                        format!("c{tc}:parents:{}", of.id),
                        &tr!("merge.parents"),
                        &this_parents,
                        &other_parents,
                    );
                    if !take || this_parents.trim().is_empty() && other_parents.trim().is_empty() {
                        skip.push(*child);
                    }
                }
                out.push((
                    of.id,
                    FamilyPlan::New {
                        skip_children: skip,
                    },
                ));
            }
        }
    }
    out
}

fn apply(
    conn: &Connection,
    this: &TreeData,
    other: &TreeData,
    pairs: &MergePairs,
    choices: &MergeChoices,
    other_conn: &Connection,
) -> Result<MergeReport, StoreError> {
    let mut report = MergeReport::default();
    let mut d = Decider {
        choices,
        conflicts: Vec::new(),
        subject: String::new(),
        person: None,
    };
    let mut media = MediaCopier {
        other: other_conn,
        map: HashMap::new(),
        added: 0,
        same: 0,
    };
    // osoba druhého rodokmenu → osoba tohoto
    let mut ids: HashMap<PersonId, PersonId> = pairs.iter().map(|(o, t)| (*o, *t)).collect();
    // událost tohoto rodokmenu ← událost druhého (prameny a propojené osoby)
    let mut event_origins: Vec<(i64, i64)> = Vec::new();

    // shodné osoby
    for (merged, portrait) in plan_persons(&mut d, this, other, pairs, conn, other_conn)? {
        event_origins.extend(write_person_data(conn, &merged)?);
        if let Some(om) = portrait
            && let Some(m) = media.copy(conn, om)?
        {
            conn.execute(
                "UPDATE person SET portrait_media_id = ?2 WHERE id = ?1",
                params![merged.id, m],
            )?;
        }
        report.merged_persons += 1;
    }

    // nové osoby
    for p in other
        .persons
        .values()
        .filter(|p| !pairs.contains_key(&p.id))
    {
        conn.execute(
            "INSERT INTO person (sex, living, locked, created_at, changed_at, father_unknown) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![p.sex, p.living, p.locked, p.created, crate::edit::now_iso(), p.father_unknown],
        )?;
        let id = conn.last_insert_rowid();
        let ident = free_ident(conn, &p.ident, id)?;
        conn.execute(
            "UPDATE person SET legacy_id = ?2 WHERE id = ?1",
            params![id, ident],
        )?;
        let mut row = p.clone();
        row.id = id;
        for e in &mut row.events {
            e.id = 0;
        }
        event_origins.extend(write_person_data(conn, &row)?);
        if let Some(om) = p.portrait
            && let Some(m) = media.copy(conn, om)?
        {
            conn.execute(
                "UPDATE person SET portrait_media_id = ?2 WHERE id = ?1",
                params![id, m],
            )?;
        }
        ids.insert(p.id, id);
        report.added_persons += 1;
    }

    // fotky a soubory osob
    for p in other.persons.values() {
        let target = ids[&p.id];
        for &m in &p.media {
            if let Some(nm) = media.copy(conn, m)? {
                conn.execute(
                    "INSERT OR IGNORE INTO media_link (media_id, person_id, position)
                     VALUES (?1, ?2, (SELECT coalesce(max(position) + 1, 0) FROM media_link WHERE person_id = ?2))",
                    params![nm, target],
                )?;
                conn.execute(
                    "UPDATE media SET kind = 'photo' WHERE id = ?1 AND kind = 'portrait'",
                    [nm],
                )?;
            }
        }
    }
    // média, která v druhém rodokmenu nemá žádná osoba, se také převezmou
    let unused: Vec<MediaId> = other_conn
        .prepare(
            "SELECT id FROM media m WHERE NOT EXISTS (SELECT 1 FROM media_link WHERE media_id = m.id)
               AND NOT EXISTS (SELECT 1 FROM person WHERE portrait_media_id = m.id)",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for m in unused {
        media.copy(conn, m)?;
    }

    // rodiny
    let mut pd = Decider {
        choices,
        conflicts: Vec::new(),
        subject: String::new(),
        person: None,
    };
    for (of_id, plan) in plan_families(&mut pd, this, other, pairs) {
        let of = &other.families[&of_id];
        let add_children = |fam: FamilyId, skip: &[PersonId]| -> Result<(), StoreError> {
            for (child, relation) in of.children.iter().filter(|c| !skip.contains(&c.0)) {
                let c = ids[child];
                let added = conn.execute(
                    "INSERT OR IGNORE INTO family_child (family_id, person_id, relation, position)
                     VALUES (?1, ?2, ?3, (SELECT coalesce(max(position) + 1, 0) FROM family_child WHERE family_id = ?1))",
                    params![fam, c, relation],
                )?;
                // jiný vztah k jednomu z rodičů (vlastní matka, adoptivní otec)
                let other: Option<(PersonId, String)> = other_conn
                    .query_row(
                        "SELECT other_parent, other_relation FROM family_child
                         WHERE family_id = ?1 AND person_id = ?2
                           AND other_parent IS NOT NULL AND other_relation IS NOT NULL",
                        [of_id, *child],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                if let Some((parent, relation)) = other
                    && added > 0
                    && let Some(parent) = ids.get(&parent)
                {
                    conn.execute(
                        "UPDATE family_child SET other_parent = ?3, other_relation = ?4
                         WHERE family_id = ?1 AND person_id = ?2",
                        params![fam, c, parent, relation],
                    )?;
                }
            }
            Ok(())
        };
        match plan {
            FamilyPlan::Merge {
                this: tf,
                kind,
                events,
            } => {
                let fam = &this.families[&tf];
                conn.execute(
                    "UPDATE family SET kind = ?2 WHERE id = ?1",
                    params![tf, kind],
                )?;
                // doplnění chybějícího partnera
                let have: Vec<PersonId> = fam.partners().collect();
                for p in of.partners().map(|p| ids[&p]).filter(|p| !have.contains(p)) {
                    let pos = next_union_position(conn, p)?;
                    if fam.p1.is_none() {
                        conn.execute(
                            "UPDATE family SET partner1 = ?2, position1 = ?3 WHERE id = ?1 AND partner1 IS NULL",
                            params![tf, p, pos],
                        )?;
                    } else {
                        conn.execute(
                            "UPDATE family SET partner2 = ?2, position2 = ?3 WHERE id = ?1 AND partner2 IS NULL",
                            params![tf, p, pos],
                        )?;
                    }
                }
                event_origins.extend(write_events(conn, "family_id", tf, &events)?);
                add_children(tf, &[])?;
                report.merged_families += 1;
            }
            FamilyPlan::New { skip_children } => {
                let p1 = of.p1.map(|p| ids[&p]);
                let p2 = of.p2.map(|p| ids[&p]);
                let pos1 = p1.map(|p| next_union_position(conn, p)).transpose()?;
                let pos2 = p2.map(|p| next_union_position(conn, p)).transpose()?;
                conn.execute(
                    "INSERT INTO family (kind, partner1, partner2, position1, position2) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![of.kind, p1, p2, pos1.unwrap_or(0), pos2.unwrap_or(0)],
                )?;
                let fam = conn.last_insert_rowid();
                let mut events = of.events.clone();
                for e in &mut events {
                    e.id = 0;
                }
                event_origins.extend(write_events(conn, "family_id", fam, &events)?);
                // dítě převzaté k rodičům z druhého rodokmenu opustí původní rodinu
                for (child, relation) in &of.children {
                    if relation == "birth"
                        && !skip_children.contains(child)
                        && let Some(&tc) = pairs.get(child)
                        && let Some(old) = this.birth_family(tc)
                    {
                        conn.execute(
                            "DELETE FROM family_child WHERE family_id = ?1 AND person_id = ?2",
                            params![old.id, tc],
                        )?;
                    }
                }
                add_children(fam, &skip_children)?;
                report.added_families += 1;
            }
        }
    }
    // Rodiny, které tím zůstaly prázdné, zaniknou.
    conn.execute(
        "DELETE FROM family WHERE (partner1 IS NULL OR partner2 IS NULL)
           AND NOT EXISTS (SELECT 1 FROM family_child WHERE family_id = family.id)",
        [],
    )?;

    // názvy uživatelských polí, které tento rodokmen nemá
    let labels: Vec<(String, String)> = other_conn
        .prepare("SELECT key, value FROM meta WHERE key LIKE 'custom%_label' AND value <> ''")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (k, v) in labels {
        conn.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = CASE WHEN value = '' THEN excluded.value ELSE value END",
            [k, v],
        )?;
    }

    // prameny a osoby propojené u událostí (kmotři, svědci …)
    let mut sources = crate::sources::SourceCopier::new(other_conn);
    // obrázky u citací (výřezy z matrik) se převezmou s nimi
    let mut cited_media = |m: MediaId| media.copy(conn, m);
    for (target, origin) in event_origins {
        crate::sources::copy_event_links(
            conn,
            other_conn,
            target,
            origin,
            &ids,
            &mut sources,
            &mut cited_media,
        )?;
    }
    for (o, t) in &ids {
        crate::sources::copy_person_citations(
            conn,
            other_conn,
            *t,
            *o,
            &mut sources,
            &mut cited_media,
        )?;
    }
    sources.copy_unused(conn)?;
    // typ, souřadnice, jiné názvy a nadřazená místa míst
    crate::places::merge::copy_details(conn, other_conn)?;

    report.added_media = media.added;
    report.same_media = media.same;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folding_and_surnames() {
        assert_eq!(fold(" Dvořáková "), "dvorakova");
        assert_eq!(surname_base("novakova"), "novak");
        assert_eq!(surname_base("novotna"), "novotn");
        assert_eq!(surname_base("novotny"), "novotn");
        assert_eq!(year_in("asi 12. 3. 1890"), Some(1890));
        assert_eq!(year_in("12.3."), None);
    }
}
