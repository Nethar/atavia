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
//!
//! Druhým rodokmenem může být i soubor GEDCOM, třeba jen s novými a změněnými osobami. Co v něm
//! chybí, zůstává, jak je; opakované načtení téhož souboru nic nezmění.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::merge_ids;
use super::merge_images::{self, ImageReport};
use super::merge_match::{against, common_parent};
pub use super::merge_notes::{MergeChoice, NoteChoice};
use super::merge_notes::{merge_description, merge_person_notes, same_but_note};
use super::merge_verified::{self, Verified, ask_event};
use super::paths::path_key;
use super::same::Links;
use super::shrink::{
    LoadedImage, lossless_images, originals_of_size, remember_original, worth_shrinking,
};
use crate::card::MediaId;
use crate::model::{FamilyId, PersonId};
use crate::numbers::{NEW_EVENT, NEW_MEDIA, NEW_PERSON};
use crate::sources::ImageFrame;
use crate::store::{Store, StoreError};

/// Druhý rodokmen otevřený pro spojení. Soubor `.atavia` se otevírá z dočasné
/// kopie, takže se originál nijak nezmění; kopie se smaže se zavřením.
pub struct OtherTree {
    pub store: Store,
    temp: Option<std::path::PathBuf>,
    /// Osoby mají v souboru GEDCOM vlastní čísla (`REFN`), dají se tedy poznat podle ID.
    pub numbered: bool,
    /// Číslo rodokmenu, ze kterého soubor GEDCOM z Atavie pochází.
    tree: Option<String>,
    /// Co se ze souboru GEDCOM nepřevzalo.
    pub warnings: Vec<String>,
}

/// Údaj `meta` rodokmenu načteného z GEDCOM jen kvůli spojení: co v něm chybí, nic neznamená.
const FROM_GEDCOM: &str = "merge_from_gedcom";
/// Údaj `meta`: číslo rodokmenu, ze kterého GEDCOM vznikl (`HEAD._TREE`).
pub(crate) const FROM_TREE: &str = "merge_from_tree";
/// Údaj `meta`: fotky a soubory, na které GEDCOM odkazuje, se vloží do rodokmenu.
const EMBED_MEDIA: &str = "merge_embed_media";

fn has_mark(conn: &Connection, key: &str) -> Result<bool, StoreError> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM meta WHERE key = ?1)",
        [key],
        |r| r.get(0),
    )?)
}

/// Je to soubor GEDCOM (nebo balíček s ním)?
pub fn is_gedcom(path: &Path) -> bool {
    path.extension().is_some_and(|e| {
        ["ged", "gedcom", "gdz", "zip"]
            .iter()
            .any(|x| e.eq_ignore_ascii_case(x))
    })
}

/// Načte soubor GEDCOM pro spojení. Média zůstanou odkazy, aby se poznalo, že už v rodokmenu
/// jsou; vloží se až při spojení (`media_as_links` = nevkládat).
fn load_gedcom(path: &Path, media_as_links: bool) -> Result<OtherTree, StoreError> {
    let opts = crate::gedcom::GedcomImportOptions {
        media_as_links: true,
        keep_ids: true,
        guess_portrait: false,
        for_merge: true,
        // u známé osoby by doplněné příjmení vypadalo jako změna ze souboru
        married_surnames: false,
        female_forms: false,
    };
    let (store, report) = crate::gedcom::import_file(path, &opts)?;
    let tree = store.meta(FROM_TREE)?;
    store.conn.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, '1')",
        [FROM_GEDCOM],
    )?;
    let other = OtherTree {
        store,
        temp: None,
        numbered: report.numbered > 0,
        tree,
        warnings: report.warnings,
    };
    other.keep_links(media_as_links)?;
    Ok(other)
}

impl OtherTree {
    /// Zůstanou fotky a soubory ze souboru GEDCOM jen odkazy na disk, nebo se vloží?
    /// U rodokmenu Atavie volba nic nemění.
    pub fn keep_links(&self, links: bool) -> Result<(), StoreError> {
        let conn = &self.store.conn;
        if links || !has_mark(conn, FROM_GEDCOM)? {
            conn.execute("DELETE FROM meta WHERE key = ?1", [EMBED_MEDIA])?;
        } else {
            conn.execute(
                "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, '1')",
                [EMBED_MEDIA],
            )?;
        }
        Ok(())
    }

    /// Velké obrázky ze souboru GEDCOM, které by se vložily a vyplatí se převést na JPG. Ty, které
    /// v rodokmenu `this` už jsou, se nevkládají, a proto se nepočítají.
    pub fn shrinkable(&self, this: &Store) -> Result<Vec<LoadedImage>, StoreError> {
        let conn = &self.store.conn;
        if !has_mark(conn, FROM_GEDCOM)? {
            return Ok(Vec::new());
        }
        let images = lossless_images(conn, has_mark(conn, EMBED_MEDIA)?)?;
        let links = Links::new(&this.conn)?;
        worth_shrinking(&images, |id| {
            let (data, path): (Option<Vec<u8>>, Option<String>) = conn.query_row(
                "SELECT data, linked_path FROM media WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if path.as_deref().and_then(|p| links.path(p)).is_some() {
                return Ok(Vec::new());
            }
            let data = data
                .or_else(|| std::fs::read(path?).ok())
                .unwrap_or_default();
            Ok(match same_content(&this.conn, &links, &data)? {
                Some(_) => Vec::new(),
                None => data,
            })
        })
    }

    /// Které obrázky se při spojení uloží jako JPG (jen ty z posledního volání).
    pub fn shrink(&self, images: &[LoadedImage]) -> Result<(), StoreError> {
        let conn = &self.store.conn;
        conn.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS merge_jpeg (media_id INTEGER PRIMARY KEY, data BLOB NOT NULL);
             DELETE FROM merge_jpeg",
        )?;
        for image in images {
            conn.execute(
                "INSERT INTO merge_jpeg (media_id, data) VALUES (?1, ?2)",
                params![image.id, image.jpeg],
            )?;
        }
        Ok(())
    }

    /// Obrázky, které jsou jen na disku vedle souboru GEDCOM (balíček je má v sobě).
    pub fn has_links(&self) -> Result<bool, StoreError> {
        let conn = &self.store.conn;
        Ok(has_mark(conn, FROM_GEDCOM)?
            && conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM media WHERE linked_path IS NOT NULL AND data IS NULL)",
                [],
                |r| r.get(0),
            )?)
    }

    /// Dají se osoby poznat podle ID? Export jiného rodokmenu má táž čísla u jiných lidí.
    pub fn ids_match(&self, this: &Store) -> Result<bool, StoreError> {
        let own = crate::gedcom::uid::tree_text(&this.conn)?;
        Ok(self.numbered && (self.tree.is_none() || self.tree == own))
    }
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
/// (`.rodz`, `.rodx`, `.rod`) a GEDCOM převodem. `media_as_links` platí jen pro GEDCOM.
pub fn load_other(
    path: &Path,
    password: Option<&str>,
    media_as_links: bool,
) -> Result<OtherTree, crate::ImportError> {
    if is_gedcom(path) {
        return Ok(load_gedcom(path, media_as_links)?);
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !crate::is_tree_extension(&ext) {
        let store = crate::import_legacy_file(path, password)?.0;
        return Ok(OtherTree {
            store,
            temp: None,
            numbered: false,
            tree: None,
            warnings: Vec::new(),
        });
    }
    // pořadové číslo: dvě načtení v téže vteřině (souběžné testy) si kopii nepřepíšou
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let copy = std::env::temp_dir().join(format!(
        "atavia-spojeni-{}-{}-{}.atavia",
        std::process::id(),
        crate::edit::now_iso().replace(':', ""),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::copy(path, &copy).map_err(StoreError::from)?;
    // rodokmen chráněný heslem se otevře stejným heslem jako starý .rodz
    match Store::open_with_password(&copy, password) {
        Ok(store) => Ok(OtherTree {
            store,
            temp: Some(copy),
            numbered: false,
            tree: None,
            warnings: Vec::new(),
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
    /// Událost tohoto rodokmenu, kterou soubor GEDCOM opravuje (pozná se podle jejího čísla).
    pub(crate) known: Option<i64>,
    /// Soubor GEDCOM údaj potvrzuje (`_VERIFIED Y`).
    pub(crate) verified: Verified,
}

impl EventRow {
    fn same(&self, o: &EventRow) -> bool {
        self.kind == o.kind
            && self.same_date(o)
            && self.place.trim() == o.place.trim()
            && self.description.trim() == o.description.trim()
    }

    /// Stejné datum, i když je jinak zapsané („12.3.1890“ a „12. 3. 1890“).
    pub(crate) fn same_date(&self, o: &EventRow) -> bool {
        self.date_text.trim() == o.date_text.trim()
            || matches!((self.date(), o.date()), (Some(a), Some(b)) if a == b)
    }

    pub(crate) fn date(&self) -> Option<crate::date::GenDate> {
        self.date_json
            .as_deref()
            .and_then(|j| serde_json::from_str(j).ok())
    }

    /// Popis, datum a místo na jednom řádku.
    pub(super) fn short_text(&self) -> String {
        [&self.description, &self.date_text, &self.place]
            .into_iter()
            .map(|s| s.trim().replace('\n', " "))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Je událost po spojení v databázi už teď přesně taková?
    fn unchanged(&self, o: &EventRow) -> bool {
        self.id == o.id
            && self.kind == o.kind
            && self.date_text == o.date_text
            && self.date_json == o.date_json
            && self.sort_key == o.sort_key
            && self.place == o.place
            && self.description == o.description
            && self.unverified == o.unverified
            && self.verify_note == o.verify_note
            && self.details == o.details
    }
}

fn events_unchanged(a: &[EventRow], b: &[EventRow]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.unchanged(y))
}

/// Dvojice (událost tohoto rodokmenu, událost druhého) u událostí, které se nezapisují.
fn origins(events: &[EventRow]) -> Vec<(i64, i64)> {
    events
        .iter()
        .flat_map(|e| e.merged_from.iter().map(|o| (e.id, *o)))
        .collect()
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
    /// Je osoba po spojení v databázi už teď přesně taková? Pak se nezapisuje a nezmění se jí
    /// ani datum poslední změny.
    fn unchanged(&self, o: &PersonRow) -> bool {
        self.sex == o.sex
            && self.living == o.living
            && self.locked == o.locked
            && self.father_unknown == o.father_unknown
            && self.created == o.created
            && self.names == o.names
            && self.attributes == o.attributes
            && self.notes == o.notes
            && self.groups == o.groups
            && events_unchanged(&self.events, &o.events)
    }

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

    /// Osoba bez jména i příjmení (nebo jen s otazníky).
    fn nameless(&self) -> bool {
        self.names
            .iter()
            .flat_map(|n| [&n.given, &n.surname])
            .all(|s| matches!(s.trim(), "" | "?"))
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
        // „19xx“ se s žádným rokem neshoduje ani mu neodporuje
        if crate::date::unclear::year_text(&e.date_text).is_some() {
            return None;
        }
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
    pub(super) fn birth_family(&self, p: PersonId) -> Option<&FamilyRow> {
        self.families
            .values()
            .find(|f| f.children.iter().any(|c| c.0 == p && c.1 == "birth"))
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
                known: None,
                verified: Verified::No,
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
            if matches!(i - start, 3 | 4) {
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
    /// Co u navržené shodné osoby (poznané podle ID) nesouhlasí a je dobré zkontrolovat.
    #[serde(default)]
    pub doubt: String,
    /// Shodná osoba se poznala podle ID, ne jen podle jména, narození nebo příbuzných.
    #[serde(default)]
    pub by_id: bool,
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
        // co už je spojené, další dvojice nezpochybní
        let found: Vec<_> = found
            .into_iter()
            .filter(|(o, t)| !map.contains_key(o) && !taken.contains(t))
            .collect();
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
                    .filter(|t| {
                        names_match(t, o)
                            && compatible(t, o)
                            && against(this, t, other, o).is_none()
                    })
                    .collect()
            })
            .unwrap_or_default()
    };

    // 0. stejné ID i celé jméno; má přednost, protože datum narození může být opravené
    let by_ident: HashMap<&str, &PersonRow> = this
        .persons
        .values()
        .map(|p| (p.ident.as_str(), p))
        .collect();
    if opts.same_ident {
        let found: Vec<_> = other
            .persons
            .values()
            .filter_map(|o| {
                let t = by_ident.get(o.ident.as_str())?;
                (names_match(t, o) && sex_compatible(t, o)).then_some((o.id, t.id))
            })
            .collect();
        accept(&mut map, &mut taken, found, &tr!("merge.reason.same_id"));
    }
    // Soubor, který zná ID osob tohoto rodokmenu, dává neznámé ID osobám, které v něm nejsou.
    let knows_ids = !map.is_empty();
    let is_new = |o: &PersonRow| {
        knows_ids && !o.ident.is_empty() && !by_ident.contains_key(o.ident.as_str())
    };

    // 1. stejné jméno a celé datum narození
    let found: Vec<_> = other
        .persons
        .values()
        .flat_map(|o| {
            let birth = o.event("birth").filter(|e| !e.date_text.trim().is_empty());
            // „1856“ v obou rodokmenech je jen stejný rok
            let sure = !is_new(o) || birth.and_then(|b| b.date()?.exact_day()).is_some();
            candidates(o)
                .into_iter()
                .filter(move |t| match (birth, t.event("birth")) {
                    (Some(a), Some(b)) => a.same_date(b),
                    _ => false,
                })
                .filter(move |t| sure || common_parent(this, t, other, o))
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
                .filter(|t| o.year("birth").is_some() && t.year("birth") == o.year("birth"))
                .filter(|t| !is_new(o) || common_parent(this, t, other, o))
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
        let found: Vec<_> = other
            .persons
            .values()
            .filter(|o| !map.contains_key(&o.id))
            .filter_map(|o| {
                let t = by_ident.get(o.ident.as_str())?;
                let one_same = (!o.given_key().is_empty() && o.given_key() == t.given_key())
                    || !o.surname_keys().is_disjoint(&t.surname_keys());
                // osoba beze jména (nebo soubor, který ho neuvádí) ID neodporuje
                let nameless = (o.nameless() || t.nameless()) && compatible(t, o);
                ((one_same || nameless) && sex_compatible(t, o) && !taken.contains(&t.id))
                    .then_some((o.id, t.id))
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
                            && against(this, tp, other, op).is_none()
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
                let found = map.get(&p.id);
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
                    matched: found.map(|m| m.0),
                    by_id: found.is_some_and(|m| m.1 == tr!("merge.reason.same_id")),
                    reason: found.map(|m| m.1.clone()).unwrap_or_default(),
                    doubt: found
                        .and_then(|m| against(&this, this.persons.get(&m.0)?, &data, p))
                        .map(|a| a.warning())
                        .unwrap_or_default(),
                }
            })
            .collect();
        let media: i64 = other
            .conn
            .query_row("SELECT count(*) FROM media", [], |r| r.get(0))?;
        Ok(MergeProposal {
            persons,
            families: data.families.len(),
            media: media as usize - merge_images::replacements(&other.conn)?.len(),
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
    /// U poznámek: poznámky tohoto rodokmenu, které může nová (`other_value`) nahradit;
    /// volí se [`NoteChoice`]. U ostatních údajů prázdné.
    #[serde(default)]
    pub notes: Vec<String>,
    /// Poznámka rodiny, kterou mají oba partneři; volba platí pro oba.
    #[serde(default)]
    pub shared: bool,
    /// U rámečku na snímku: dosavadní a nový, oba na obrázku tohoto rodokmenu.
    #[serde(default)]
    pub frames: Option<(ImageFrame, ImageFrame)>,
    /// Hodnota druhého rodokmenu tuto jen zpřesňuje („1754“ a „3.11.1754“); okno ji předvybere.
    #[serde(default)]
    pub finer: bool,
    /// Zrušení „k ověření“ (`label` ho celé popisuje, `this_value` je poznámka, která zmizí).
    /// Soubor potvrzuje svoje hodnoty: jsou tu klíče rozdílů v datu a místě téže události
    /// a okno zrušení předvybere, jen když se z nich převezme ta nová.
    #[serde(default)]
    pub verifies: Option<Vec<String>>,
}

/// Volby u rozdílných údajů podle klíče rozdílu.
pub type MergeChoices = HashMap<String, MergeChoice>;

/// Výsledek spojení.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeReport {
    pub added_persons: usize,
    pub merged_persons: usize,
    pub added_families: usize,
    pub merged_families: usize,
    pub added_media: usize,
    pub same_media: usize,
    /// Změnilo se spojením něco? (Opakované načtení téhož souboru nic nemění.)
    pub changed: bool,
    /// Snímky odebrané od zápisů a vyměněné.
    #[serde(default)]
    pub images: ImageReport,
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
pub(super) fn event_field_label(field: &str, kind: &str) -> String {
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
    /// Ptát se na jinak znějící poznámky (načtení z GEDCOM); jinak zůstanou obě. Obsahuje
    /// partnery právě spojované osoby (poznámka rodiny je u obou).
    pub(crate) notes: Option<HashSet<PersonId>>,
}

impl<'a> Decider<'a> {
    pub(crate) fn new(choices: &'a MergeChoices) -> Self {
        Self {
            choices,
            conflicts: Vec::new(),
            subject: String::new(),
            person: None,
            notes: None,
        }
    }

    /// Pro spojení s rodokmenem `other`: u souboru GEDCOM se ptá i na poznámky.
    fn for_trees(choices: &'a MergeChoices, other: &Connection) -> Result<Self, StoreError> {
        let mut d = Self::new(choices);
        if has_mark(other, FROM_GEDCOM)? {
            d.notes = Some(HashSet::new());
        }
        Ok(d)
    }

    /// Je u rozdílu vybraná hodnota druhého rodokmenu?
    pub(crate) fn takes(&self, key: &str) -> bool {
        self.choices.get(key) == Some(&MergeChoice::Take(true))
    }

    /// Klíč otázky a zda už padla. Druhý rodokmen může mít k jednomu údaji víc hodnot (dva
    /// zápisy z téže strany, dvě jména téhož druhu); klíč musí být u každé jiný. Další hodnota
    /// ho odvodí ze svého znění, ne z pořadí, které by se mohlo podle voleb měnit.
    pub(super) fn question(
        &self,
        key: String,
        value: &str,
        same: impl Fn(&MergeConflict) -> bool,
    ) -> (String, bool) {
        let find = |key: &str| self.conflicts.iter().find(|c| c.key == key);
        match find(&key) {
            None => (key, false),
            Some(c) if same(c) => (key, true),
            Some(_) => {
                let key = format!("{key}#{value}");
                let asked = find(&key).is_some();
                (key, asked)
            }
        }
    }

    /// Vrací `true`, má-li se vzít hodnota druhého rodokmenu.
    pub(crate) fn pick(&mut self, key: String, label: &str, this: &str, other: &str) -> bool {
        let (t, o) = (this.trim(), other.trim());
        if t == o || o.is_empty() || o == "?" {
            return false;
        }
        if t.is_empty() || t == "?" {
            return true;
        }
        let (key, asked) = self.question(key, o, |c| c.other_value == o);
        let take = self.takes(&key);
        if asked {
            return take;
        }
        self.conflicts.push(MergeConflict {
            key,
            subject: self.subject.clone(),
            person: self.person,
            label: label.to_string(),
            this_value: t.to_string(),
            other_value: o.to_string(),
            this_media: None,
            other_media: None,
            notes: Vec::new(),
            shared: false,
            frames: None,
            finer: false,
            verifies: None,
        });
        take
    }
}

/// Je místo `new` podrobnější zápis místa `old` („Tábor“ a „Tábor 22“)?
fn refines_place(old: &str, new: &str) -> bool {
    new.trim()
        .strip_prefix(old.trim())
        .is_some_and(|rest| rest.starts_with([' ', ',']))
}

impl Decider<'_> {
    /// Právě zapsaný rozdíl `key` s hodnotou `other` jen zpřesňuje dosavadní hodnotu.
    fn mark_finer(&mut self, key: &str, other: &str, finer: bool) {
        let asked = |c: &&mut MergeConflict| {
            c.other_value == other.trim()
                && c.key
                    .strip_prefix(key)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('#'))
        };
        if let Some(c) = self.conflicts.last_mut().filter(asked) {
            c.finer = finer;
        }
    }

    /// Jiný rámeček na témž snímku; vrací `true`, má-li platit nový.
    fn pick_frame(&mut self, key: String, label: String, own: ImageFrame, new: ImageFrame) -> bool {
        let (key, _) = self.question(key, &format!("{new:?}"), |c| c.frames == Some((own, new)));
        let take = self.takes(&key);
        // sdílený zápis je u víc událostí, ptá se jednou
        if self.conflicts.iter().any(|c| c.frames == Some((own, new))) {
            return take;
        }
        self.conflicts.push(MergeConflict {
            key,
            subject: self.subject.clone(),
            person: self.person,
            label,
            this_value: String::new(),
            other_value: String::new(),
            this_media: Some(own.media),
            other_media: None,
            notes: Vec::new(),
            shared: false,
            frames: Some((own, new)),
            finer: false,
            verifies: None,
        });
        take
    }
}

/// Spojení jedné události jednoho druhu (narození, sňatek …): datum a místo zvlášť.
fn merge_single_event(d: &mut Decider, key: &str, this: &mut EventRow, other: &EventRow) {
    let asked = d.conflicts.len();
    let before = this.clone();
    let took_date = !this.same_date(other)
        && d.pick(
            format!("{key}:date"),
            &event_field_label("date", &this.kind),
            &this.date_text,
            &other.date_text,
        );
    if !this.same_date(other)
        && let (Some(a), Some(b)) = (this.date(), other.date())
    {
        // rozmezí z „28.4.19x5“ obsahuje i dny, které zápisu odporují
        let finer = b.refines(&a) && crate::date::unclear::allows(&this.date_text, &b);
        d.mark_finer(&format!("{key}:date"), &other.date_text, finer);
    }
    let mut took_other = false;
    if took_date {
        this.date_text = other.date_text.clone();
        this.date_json = other.date_json.clone();
        this.sort_key = other.sort_key;
    }
    let took_place = d.pick(
        format!("{key}:place"),
        &event_field_label("place", &this.kind),
        &this.place,
        &other.place,
    );
    d.mark_finer(
        &format!("{key}:place"),
        &other.place,
        refines_place(&this.place, &other.place),
    );
    if took_place {
        this.place = other.place.clone();
        took_other = true;
    }
    if d.notes.is_some() {
        took_other |= merge_description(d, key, this, other);
    } else if d.pick(
        format!("{key}:description"),
        &event_field_label("description", &this.kind),
        &this.description,
        &other.description,
    ) {
        this.description = other.description.clone();
        took_other = true;
    }
    // „k ověření“ jde s datem; převzaté neověřené místo nebo popis značku přidají
    let keeps = match ask_event(d, key, &before, other, asked) {
        Some(clear) => !clear,
        None => this.unverified && !took_date,
    };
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
    // příčina je u události jedna; rozdílnou volí uživatel
    let cause = |e: &EventRow| e.details.iter().position(|(k, _)| k == "cause");
    if let (Some(t), Some(o)) = (cause(this), cause(other))
        && d.pick(
            format!("{key}:cause"),
            &tr!("merge.cause"),
            &this.details[t].1,
            &other.details[o].1,
        )
    {
        this.details[t].1 = other.details[o].1.clone();
    }
    add_details(this, other);
    this.merged_from.push(other.origin);
}

/// Doplní k události kmotry, svědky a další údaje, které ještě nemá.
fn add_details(this: &mut EventRow, other: &EventRow) {
    for (kind, value) in &other.details {
        if crate::witness::is_witness(kind) {
            crate::witness::add(&mut this.details, kind, value);
            continue;
        }
        let known = this
            .details
            .iter()
            .any(|(k, v)| k == kind && (kind == "cause" || v.trim() == value.trim()));
        if !known {
            this.details.push((kind.clone(), value.clone()));
        }
    }
}

/// Spojí události: jednorázové po druzích, ostatní (bydliště, povolání …) sjednotí.
pub(crate) fn merge_events(
    d: &mut Decider,
    key: &str,
    this: &mut Vec<EventRow>,
    other: &[EventRow],
) {
    for kind in SINGLE_EVENTS {
        // číslo události má přednost, ať už je hlavní, nebo ne
        let mut by_number = false;
        for o in other.iter().filter(|e| e.kind == *kind) {
            if let Some(t) = this
                .iter_mut()
                .find(|t| t.kind == o.kind && o.known == Some(t.id))
            {
                let key = if t.primary {
                    format!("{key}:event:{kind}")
                } else {
                    format!("{key}:event:{}", t.id)
                };
                merge_single_event(d, &key, t, o);
                by_number = true;
            }
        }
        if by_number {
            continue;
        }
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
            None if o.verified == Verified::Only => {}
            None => this.push(EventRow { id: 0, ..o.clone() }),
        }
    }
    let mut rest = Vec::new();
    for o in other
        .iter()
        .filter(|e| !SINGLE_EVENTS.contains(&e.kind.as_str()))
    {
        // oprava údaje, kterých může být víc (bydliště, povolání …)
        if let Some(t) = this
            .iter_mut()
            .find(|t| o.known == Some(t.id) && t.kind == o.kind)
        {
            merge_single_event(d, &format!("{key}:event:{}", t.id), t, o);
            continue;
        }
        match this.iter_mut().find(|t| t.same(o)) {
            Some(t) => {
                merge_verified::confirm_event(d, &format!("{key}:event:{}", t.id), t, o);
                add_details(t, o);
                t.merged_from.push(o.origin);
            }
            None if o.verified == Verified::Only => {}
            None if d.notes.is_some() => rest.push(o),
            None => this.push(EventRow { id: 0, ..o.clone() }),
        }
    }
    // táž událost s jinou poznámkou; přesné shody už mají svou dvojici
    for o in rest {
        let similar = this
            .iter_mut()
            .find(|t| t.id != 0 && t.merged_from.is_empty() && same_but_note(t, o));
        match similar {
            Some(t) => {
                let key = format!("{key}:event:{}", t.id);
                merge_verified::confirm_event(d, &key, t, o);
                merge_description(d, &key, t, o);
                add_details(t, o);
                t.merged_from.push(o.origin);
            }
            None => this.push(EventRow { id: 0, ..o.clone() }),
        }
    }
}

/// Přidá poznámku, jen pokud ji osoba ještě nemá. Má-li osoba začátek delší poznámky, poznámka
/// se prodlouží; z ostatních se vynechají řádky, které už osoba má.
fn merge_note(notes: &mut Vec<(String, String)>, kind: &str, text: &str) {
    let t = text.trim();
    let own: Vec<usize> = (0..notes.len()).filter(|&i| notes[i].0 == kind).collect();
    let joined = own
        .iter()
        .map(|&i| notes[i].1.trim())
        .collect::<Vec<_>>()
        .join("\n");
    if t.is_empty() || joined.contains(t) {
        return;
    }
    if let [one] = own[..]
        && !joined.is_empty()
        && t.contains(&joined)
    {
        notes[one].1 = text.to_string();
        return;
    }
    let known: HashSet<&str> = joined.lines().map(str::trim).collect();
    let rest = t
        .lines()
        .filter(|l| l.trim().is_empty() || !known.contains(l.trim()))
        .collect::<Vec<_>>()
        .join("\n");
    if !rest.trim().is_empty() {
        notes.push((kind.to_string(), rest.trim().to_string()));
    }
}

/// Srovná vlastní údaje druhého rodokmenu (`custom1`–`custom5`) s tímto podle názvu: stejně
/// pojmenovaný může mít v každém jiné číslo. Údaj, na který už nezbylo místo, bude v poznámce.
/// Vrátí názvy, které tento rodokmen převezme (číslo údaje, název).
fn align_custom(
    this: &Store,
    other: &Store,
    tree: &TreeData,
    data: &mut TreeData,
) -> Result<Vec<(usize, String)>, StoreError> {
    let own = this.custom_labels()?;
    let theirs = other.custom_labels()?;
    let shown = |labels: &[String], i: usize| {
        if labels[i].trim().is_empty() {
            tr!("attr.custom", n = i + 1)
        } else {
            labels[i].trim().to_string()
        }
    };
    let kind_of = |i: usize| format!("custom{}", i + 1);
    let used = |t: &TreeData, i: usize| {
        let kind = kind_of(i);
        t.persons
            .values()
            .any(|p| p.attributes.iter().any(|a| a.0 == kind))
    };
    let mut taken: Vec<usize> = Vec::new();
    let mut new_labels = Vec::new();
    // číslo údaje v druhém rodokmenu → číslo v tomto (`None` = do poznámky) a název
    let mut map: HashMap<String, (Option<usize>, String)> = HashMap::new();
    for i in 0..theirs.len() {
        let named = !theirs[i].trim().is_empty();
        if !named && !used(data, i) {
            continue;
        }
        let label = shown(&theirs, i);
        let same = (0..own.len()).find(|&j| {
            !taken.contains(&j) && shown(&own, j).to_lowercase() == label.to_lowercase()
        });
        let target = same.or_else(|| {
            let free = |j: usize| {
                !taken.contains(&j)
                    && own[j].trim().is_empty()
                    && !used(tree, j)
                    // místo pro stejně pojmenovaný údaj, na který teprve dojde
                    && !(0..theirs.len()).any(|k| k > i && shown(&theirs, k) == shown(&own, j))
            };
            Some(i)
                .filter(|&j| free(j))
                .or_else(|| (0..own.len()).find(|&j| free(j)))
        });
        if let Some(j) = target {
            taken.push(j);
            if named && own[j].trim().is_empty() && shown(&own, j) != label {
                new_labels.push((j + 1, label.clone()));
            }
        }
        map.insert(kind_of(i), (target, label));
    }
    for p in data.persons.values_mut() {
        let mut left = Vec::new();
        for (kind, value) in std::mem::take(&mut p.attributes) {
            match map.get(&kind) {
                Some((Some(j), _)) => p.attributes.push((kind_of(*j), value)),
                Some((None, label)) => left.push(format!("{label}: {}", value.trim())),
                None => p.attributes.push((kind, value)),
            }
        }
        if !left.is_empty() {
            p.notes.push(("note".into(), left.join("\n")));
        }
    }
    Ok(new_labels)
}

/// Rozdíly v zápisech z pramenů (přepis, odkaz) a jejich nové znění podle voleb.
struct RecordPlan<'a> {
    conn: &'a Connection,
    sources: crate::sources::SourceCopier<'a>,
    /// citace tohoto rodokmenu, nový přepis, nový odkaz
    updates: Vec<(i64, Option<String>, Option<String>)>,
    /// citace tohoto rodokmenu a nový rámeček na jejím obrázku
    frames: Vec<(i64, ImageFrame)>,
    /// Na co už se u zápisu ptalo: zápis u víc událostí se opraví jednou.
    asked: HashSet<(i64, String, String)>,
}

impl<'a> RecordPlan<'a> {
    fn new(conn: &'a Connection, other: &'a Connection) -> Result<Self, StoreError> {
        Ok(Self {
            conn,
            sources: crate::sources::SourceCopier::new(conn, other)?,
            updates: Vec::new(),
            frames: Vec::new(),
            asked: HashSet::new(),
        })
    }

    fn compare(
        &mut self,
        d: &mut Decider,
        column: &str,
        target: i64,
        origin: i64,
    ) -> Result<(), StoreError> {
        for x in
            crate::sources::citation_differences(self.conn, &self.sources, column, target, origin)?
        {
            let record = crate::sources::record::first_of(self.conn, x.citation)?;
            let asked = &mut self.asked;
            let mut choose = |field: &str, label: String, values: Option<(String, String)>| {
                let (own, theirs) = values?;
                if !asked.insert((record, field.to_string(), theirs.clone())) {
                    return None;
                }
                d.pick(format!("s{}:{field}", x.citation), &label, &own, &theirs)
                    .then_some(theirs)
            };
            let note = choose("note", tr!("merge.record_note", source = x.source), x.note);
            let url = choose("url", tr!("merge.record_url", source = x.source), x.url);
            if note.is_some() || url.is_some() {
                self.updates.push((x.citation, note, url));
            }
            // u dvou celých rodokmenů zůstane rámeček tohoto, ptá se jen u souboru se změnami
            let frames = if d.notes.is_some() {
                x.frames
            } else {
                Vec::new()
            };
            for (own, new) in &frames {
                let new_frame = (record, format!("frame:{}", own.media), format!("{new:?}"));
                if !self.asked.insert(new_frame) {
                    continue;
                }
                let key = format!("s{}:frame:{}", x.citation, own.media);
                let label = tr!("merge.record_frame", source = x.source);
                if d.pick_frame(key, label, *own, *new) {
                    self.frames.push((x.citation, *new));
                }
            }
        }
        Ok(())
    }

    /// Porovná zápisy u událostí, které byly v obou rodokmenech.
    fn compare_events(&mut self, d: &mut Decider, events: &[EventRow]) -> Result<(), StoreError> {
        for e in events.iter().filter(|e| e.id != 0) {
            for &o in &e.merged_from {
                self.compare(d, "event_id", e.id, o)?;
            }
        }
        Ok(())
    }

    fn write(&self, conn: &Connection) -> Result<(), StoreError> {
        for (citation, note, url) in &self.updates {
            crate::sources::replace_record_text(conn, *citation, note.as_deref(), url.as_deref())?;
        }
        for (citation, frame) in &self.frames {
            crate::sources::replace_frame(conn, *citation, *frame)?;
        }
        Ok(())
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
    // GEDCOM 5.5.1 čas ukládá bez „Z“; tentýž čas osobu nemění
    let utc = |t: &str| t.trim_end_matches('Z').to_string();
    p.created = match (&this.created, &other.created) {
        (Some(a), Some(b)) if utc(a) == utc(b) => Some(a.clone()),
        (Some(a), Some(b)) => Some(a.min(b).clone()),
        (a, b) => a.clone().or(b.clone()),
    };
    for on in &other.names {
        // přezdívek může být víc; stejná se nepřidá, jiná přibude
        if on.kind == "nickname" {
            let same = |n: &NameRow| {
                n.kind == on.kind
                    && n.given.trim() == on.given.trim()
                    && n.surname.trim() == on.surname.trim()
            };
            if !p.names.iter().any(same) {
                p.names.push(on.clone());
            }
            continue;
        }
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
    if d.notes.is_some() {
        merge_person_notes(d, key, &mut p.notes, &other.notes);
    } else {
        for (kind, text) in &other.notes {
            merge_note(&mut p.notes, kind, text);
        }
    }
    for g in &other.groups {
        if !p.groups.contains(g) {
            p.groups.push(g.clone());
        }
    }
    p
}

/// Rodina tohoto rodokmenu, jejíž svatbu nebo rozvod soubor uvádí číslem z exportu. Partneři
/// si nesmí odporovat, číslo opsané k jinému páru nic neznamená.
fn known_family(this: &TreeData, other_fam: &FamilyRow, map: &MergePairs) -> Option<FamilyId> {
    let theirs: BTreeSet<PersonId> = other_fam
        .partners()
        .filter_map(|p| map.get(&p).copied())
        .collect();
    let new = other_fam.partners().count() - theirs.len();
    other_fam.events.iter().find_map(|o| {
        let id = o.known?;
        let f = this
            .families
            .values()
            .find(|f| f.events.iter().any(|t| t.id == id && t.kind == o.kind))?;
        let ours: BTreeSet<PersonId> = f.partners().collect();
        (!ours.is_disjoint(&theirs) && ours.union(&theirs).count() + new <= 2).then_some(f.id)
    })
}

/// Jak dobře rodina `of` druhého rodokmenu odpovídá rodině `f` tohoto (menší = lépe);
/// `None` = nemůže to být táž rodina.
fn family_rank(f: &FamilyRow, of: &FamilyRow, map: &MergePairs) -> Option<u8> {
    let ours: BTreeSet<PersonId> = f.partners().collect();
    let theirs: BTreeSet<PersonId> = of.partners().filter_map(|p| map.get(&p).copied()).collect();
    let new = of.partners().count() - theirs.len();
    if ours.union(&theirs).count() + new > 2 {
        return None;
    }
    if theirs.len() == 2 && ours == theirs {
        let wedding = |f: &FamilyRow| {
            f.events
                .iter()
                .find(|e| e.kind == "marriage" && !e.date_text.trim().is_empty())
                .cloned()
        };
        return Some(match (wedding(f), wedding(of)) {
            (Some(a), Some(b)) if a.same_date(&b) => 0,
            (Some(_), Some(_)) => 2,
            _ => 1,
        });
    }
    let share_child = of.children.iter().any(|(c, _)| {
        map.get(c)
            .is_some_and(|c| f.children.iter().any(|x| x.0 == *c))
    });
    // u úplné dvojice se doplní rodič, který v rodině dítěte zatím chybí
    let fits = theirs.is_subset(&ours) || theirs.len() == 2 && ours.is_subset(&theirs);
    if share_child && fits && (!theirs.is_empty() || ours.is_empty()) {
        return Some(3);
    }
    // jen týž jeden partner: nový partner není rodičem dětí, u kterých ho soubor neuvádí
    (!theirs.is_empty() && ours == theirs && (new == 0 || f.children.is_empty())).then_some(4)
}

/// Shodné rodiny: rodina druhého rodokmenu → rodina tohoto (podle čísla svatby, partnerů a dětí).
/// Rodina tohoto rodokmenu se použije nejvýš jednou, jinak by se slily různé svazky téže osoby;
/// dostane ji ta, která jí odpovídá nejlépe, bez ohledu na pořadí v souboru.
fn matching_families(
    this: &TreeData,
    other: &TreeData,
    map: &MergePairs,
) -> HashMap<FamilyId, FamilyId> {
    let mut found: HashMap<FamilyId, FamilyId> = HashMap::new();
    let mut used: HashSet<FamilyId> = HashSet::new();
    for of in other.families.values() {
        if let Some(f) = known_family(this, of, map).filter(|f| !used.contains(f)) {
            found.insert(of.id, f);
            used.insert(f);
        }
    }
    let mut of_person: HashMap<PersonId, Vec<FamilyId>> = HashMap::new();
    for f in this.families.values() {
        for p in f.partners().chain(f.children.iter().map(|c| c.0)) {
            of_person.entry(p).or_default().push(f.id);
        }
    }
    let mut candidates: BTreeSet<(u8, FamilyId, FamilyId)> = BTreeSet::new();
    for of in other.families.values() {
        let people = of.partners().chain(of.children.iter().map(|c| c.0));
        for f in people.filter_map(|p| of_person.get(map.get(&p)?)).flatten() {
            if let Some(rank) = family_rank(&this.families[f], of, map) {
                candidates.insert((rank, of.id, *f));
            }
        }
    }
    for (_, of, f) in candidates {
        if !found.contains_key(&of) && used.insert(f) {
            found.insert(of, f);
        }
    }
    found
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
                    "INSERT INTO event (id, kind, {owner}, date_text, date_json, sort_key, place_id, description, is_primary, position, unverified, verify_note)
                     VALUES ({NEW_EVENT}, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)"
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

/// Médium vložené v rodokmenu se stejným obsahem nebo zmenšené z tohoto obsahu, případně odkaz
/// na stejný soubor na disku.
fn same_content(
    conn: &Connection,
    links: &Links,
    bytes: &[u8],
) -> Result<Option<MediaId>, StoreError> {
    Ok(super::same::find_data(conn, bytes, None)?.or_else(|| links.content(bytes)))
}

/// Převod fotek a souborů: shodný obsah (nebo shodná cesta u odkazu) se nevkládá znovu.
struct MediaCopier<'a> {
    other: &'a Connection,
    map: HashMap<MediaId, MediaId>,
    added: usize,
    same: usize,
    /// Obsah odkazovaných souborů vložit do rodokmenu.
    embed: bool,
    /// Odkazy na disk v tomto rodokmenu.
    links: Links,
    /// Některé obrázky se mají uložit jako JPG (viz [`OtherTree::shrink`]).
    shrink: bool,
}

impl MediaCopier<'_> {
    /// Obrázek převedený na JPG, má-li se uložit místo původního.
    fn jpeg(&self, id: MediaId) -> Result<Option<Vec<u8>>, StoreError> {
        if !self.shrink {
            return Ok(None);
        }
        Ok(self
            .other
            .query_row(
                "SELECT data FROM merge_jpeg WHERE media_id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?)
    }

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
        let Some((kind, title, year, comment, file_type, mut linked, mut data)) = row else {
            return Ok(None);
        };
        let mut existing: Option<MediaId> = match (&data, &linked) {
            (None, Some(path)) => self.links.path(path),
            _ => None,
        };
        // soubor, na který GEDCOM odkazuje, už může být v rodokmenu vložený
        if existing.is_none()
            && data.is_none()
            && has_mark(self.other, FROM_GEDCOM)?
            && let Some(bytes) = linked.as_deref().and_then(|p| std::fs::read(p).ok())
        {
            existing = same_content(conn, &self.links, &bytes)?;
            if self.embed {
                data = Some(bytes);
                linked = None;
            }
        } else if let Some(bytes) = &data {
            existing = same_content(conn, &self.links, bytes)?;
        }
        let new_id = match existing {
            Some(m) => {
                self.same += 1;
                // doplní popis, pokud ho tento rodokmen nemá
                conn.execute(
                    "UPDATE media SET title = CASE WHEN title = '' THEN ?2 ELSE title END,
                        year = CASE WHEN year = '' THEN ?3 ELSE year END,
                        comment = CASE WHEN comment = '' THEN ?4 ELSE comment END,
                        kind = CASE WHEN kind = 'portrait' AND ?5 <> 'portrait' THEN ?5 ELSE kind END
                     WHERE id = ?1 AND (title = '' AND ?2 <> '' OR year = '' AND ?3 <> ''
                        OR comment = '' AND ?4 <> '' OR kind = 'portrait' AND ?5 <> 'portrait')",
                    params![m, title, year, comment, kind],
                )?;
                m
            }
            None => {
                let jpeg = match &data {
                    Some(_) => self.jpeg(id)?,
                    None => None,
                };
                let (file_type, stored) = match &jpeg {
                    Some(jpeg) => ("jpg", Some(jpeg)),
                    None => (file_type.as_str(), data.as_ref()),
                };
                conn.execute(
                    &format!(
                        "INSERT INTO media (id, kind, title, year, comment, file_type, linked_path, data)
                         VALUES ({NEW_MEDIA}, ?1, ?2, ?3, ?4, ?5, ?6, ?7)"
                    ),
                    params![kind, title, year, comment, file_type, linked, stored],
                )?;
                self.added += 1;
                let new = conn.last_insert_rowid();
                if let (None, Some(path)) = (&data, &linked) {
                    self.links.add(new, path);
                }
                if let (Some(_), Some(original)) = (&jpeg, &data) {
                    remember_original(conn, new, original)?;
                }
                crate::sources::uploads::copy_mark(conn, new, self.other, id)?;
                crate::gedcom::uid::copy_media(conn, new, self.other, id)?;
                new
            }
        };
        self.map.insert(id, new_id);
        Ok(Some(new_id))
    }
}

/// Jsou dvě média (v tomto a druhém rodokmenu) stejná?
pub(crate) fn same_media(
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
    // zmenšený obrázek je stále týž soubor, ze kterého vznikl
    let equal = |stored: &[u8], bytes: &[u8]| -> Result<bool, StoreError> {
        Ok(stored == bytes || {
            let originals = originals_of_size(this, bytes.len() as u64)?;
            originals.iter().any(|(id, _)| *id == a) && {
                let sha = crate::safety::sha256_hex(bytes);
                originals.iter().any(|(id, s)| *id == a && *s == sha)
            }
        })
    };
    Ok(match (get(this, a)?, get(other, b)?) {
        (Some((_, Some(x))), Some((_, Some(y)))) => equal(&x, &y)?,
        (Some((Some(x), None)), Some((Some(y), None))) => {
            path_key(&x) == path_key(&y)
                || matches!((std::fs::read(x), std::fs::read(y)), (Ok(a), Ok(b)) if a == b)
        }
        // jeden vložený, druhý jen odkaz: rozhodne obsah souboru
        (Some((Some(path), None)), Some((_, Some(data)))) => {
            std::fs::read(path).is_ok_and(|b| b == data)
        }
        (Some((_, Some(data))), Some((Some(path), None))) => match std::fs::read(path) {
            Ok(b) => equal(&data, &b)?,
            Err(_) => false,
        },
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
        let mut data = read_tree(&other.conn)?;
        align_custom(self, other, &this, &mut data)?;
        let empty = MergeChoices::new();
        let mut d = Decider::for_trees(&empty, &other.conn)?;
        let mut records = RecordPlan::new(&self.conn, &other.conn)?;
        merge_ids::mark_known_events(&self.conn, &other.conn, &mut data)?;
        merge_verified::mark_events(&other.conn, &mut data)?;
        merge_ids::plan_removals(&mut d, &self.conn, &other.conn, &this)?;
        merge_ids::plan_sources(&mut d, &self.conn, &other.conn)?;
        plan_persons(&mut d, &this, &data, pairs, &mut records)?;
        plan_families(&mut d, &this, &data, pairs, &mut records)?;
        merge_verified::plan_parents(&mut d, &self.conn, &other.conn, &this, pairs)?;
        merge_ids::plan_places(&mut d, &self.conn, &other.conn)?;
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
        let mut data = read_tree(&other.conn)?;
        let labels = align_custom(self, other, &this, &mut data)?;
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
        let before = self.last_step();
        merge_ids::mark_known_events(&self.conn, &other.conn, &mut data)?;
        merge_verified::mark_events(&other.conn, &mut data)?;
        let removed =
            merge_ids::plan_removals(&mut Decider::new(choices), &self.conn, &other.conn, &this)?;
        let (images, left) = merge_images::chosen(
            merge_images::plan(&self.conn, &other.conn, &this)?,
            choices,
            merge_images::LIMIT,
        );
        let mut report = self.edit(&label, |conn| {
            // zrušení jako první: spojení pak vychází z toho, co v rodokmenu zbylo
            let rest;
            let this = if removed.is_empty() {
                &this
            } else {
                merge_ids::apply_removals(conn, &removed)?;
                rest = read_tree(conn)?;
                &rest
            };
            let mut report = apply(
                conn,
                this,
                &data,
                pairs,
                choices,
                &other.conn,
                &labels,
                &images,
            )?;
            report.images.left = left;
            merge_images::remove(conn, &images, &mut report.images)?;
            Ok(report)
        })?;
        report.changed = self.last_step() != before;
        Ok(report)
    }
}

/// Spojené podoby shodných osob (a zjištěné rozdíly).
fn plan_persons(
    d: &mut Decider,
    this: &TreeData,
    other: &TreeData,
    pairs: &MergePairs,
    records: &mut RecordPlan,
) -> Result<Vec<(PersonRow, Option<MediaId>)>, StoreError> {
    let (this_conn, other_conn) = (records.conn, records.sources.other());
    let mut out = Vec::new();
    for (o, t) in pairs {
        let (tp, op) = (&this.persons[t], &other.persons[o]);
        d.subject = tp.display();
        d.person = Some(*t);
        if let Some(partners) = &mut d.notes {
            *partners = other
                .partners_of(*o)
                .iter()
                .filter_map(|p| pairs.get(p).copied())
                .collect();
        }
        let key = format!("p{t}");
        let merged = merge_person(d, &key, tp, op);
        records.compare_events(d, &merged.events)?;
        records.compare(d, "person_id", *t, *o)?;
        // Portrét: převezme se, když ho tento rodokmen nemá; různé portréty volí uživatel.
        let mut other_portrait = None;
        if let Some(om) = op.portrait {
            match tp.portrait {
                None => other_portrait = Some(om),
                Some(tm) if !same_media(this_conn, tm, other_conn, om)? => {
                    let k = format!("{key}:portrait");
                    if d.takes(&k) {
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
                        notes: Vec::new(),
                        shared: false,
                        frames: None,
                        finer: false,
                        verifies: None,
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
        skip_children: Vec<PersonId>,
    },
    /// Nová rodina; děti, které zůstanou u původních rodičů v tomto rodokmenu, se vynechají.
    New { skip_children: Vec<PersonId> },
}

fn plan_families(
    d: &mut Decider,
    this: &TreeData,
    other: &TreeData,
    pairs: &MergePairs,
    records: &mut RecordPlan,
) -> Result<Vec<(FamilyId, FamilyPlan)>, StoreError> {
    // GEDCOM jen se změnami nemusí druh svazku uvádět; svazek bez svatby pak nic neříká
    let partial = has_mark(records.sources.other(), FROM_GEDCOM)?;
    let rank = |kind: &str| match kind {
        "divorced" => 2,
        "married" => 1,
        _ => 0,
    };
    let name = |id: PersonId| {
        this.persons
            .get(&id)
            .map(|p| p.display())
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    let matched = matching_families(this, other, pairs);
    for of in other.families.values() {
        let target = matched.get(&of.id).copied();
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
            if Some(current.id) == target {
                continue;
            }
            let this_parents = crate::i18n::join_and(current.partners().map(name).collect());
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
        match target {
            Some(tf) => {
                let fam = &this.families[&tf];
                d.subject = crate::i18n::join_and(fam.partners().map(name).collect());
                d.person = fam.partners().next();
                let key = format!("f{tf}");
                let mut kind = fam.kind.clone();
                if !(partial && rank(&of.kind) < rank(&fam.kind))
                    && d.pick(
                        format!("{key}:kind"),
                        &tr!("merge.union_kind"),
                        union_label(&fam.kind),
                        union_label(&of.kind),
                    )
                {
                    kind = of.kind.clone();
                }
                let mut events = fam.events.clone();
                merge_events(d, &key, &mut events, &of.events);
                records.compare_events(d, &events)?;
                out.push((
                    of.id,
                    FamilyPlan::Merge {
                        this: tf,
                        kind,
                        events,
                        skip_children: skip,
                    },
                ));
            }
            None => {
                out.push((
                    of.id,
                    FamilyPlan::New {
                        skip_children: skip,
                    },
                ));
            }
        }
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn apply(
    conn: &Connection,
    this: &TreeData,
    other: &TreeData,
    pairs: &MergePairs,
    choices: &MergeChoices,
    other_conn: &Connection,
    labels: &[(usize, String)],
    images: &[merge_images::ImageChange],
) -> Result<MergeReport, StoreError> {
    let mut report = MergeReport::default();
    let mut d = Decider::for_trees(choices, other_conn)?;
    let mut media = MediaCopier {
        other: other_conn,
        map: HashMap::new(),
        added: 0,
        same: 0,
        embed: has_mark(other_conn, EMBED_MEDIA)?,
        links: Links::new(conn)?,
        shrink: other_conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_temp_master WHERE name = 'merge_jpeg')",
            [],
            |r| r.get(0),
        )?,
    };
    // výměna jako první, aby se nový obrázek u zápisu poznal a nevložil podruhé
    report.images.replaced =
        merge_images::replace(conn, other_conn, images, media.embed, |id| media.jpeg(id))?;
    let mut records = RecordPlan::new(conn, other_conn)?;
    // opravené knihy dřív než zápisy, aby se poznaly i podle nových údajů
    for (id, source) in merge_ids::plan_sources(&mut d, conn, other_conn)? {
        crate::sources::write_source(conn, id, &source)?;
    }
    let place_notes = merge_ids::plan_places(&mut d, conn, other_conn)?;
    // osoba druhého rodokmenu → osoba tohoto
    let mut ids: HashMap<PersonId, PersonId> = pairs.iter().map(|(o, t)| (*o, *t)).collect();
    // událost tohoto rodokmenu ← událost druhého (prameny a propojené osoby)
    let mut event_origins: Vec<(i64, i64)> = Vec::new();

    // shodné osoby
    for (merged, portrait) in plan_persons(&mut d, this, other, pairs, &mut records)? {
        if merged.unchanged(&this.persons[&merged.id]) {
            event_origins.extend(origins(&merged.events));
        } else {
            let birth = crate::edit::birth_key(conn, merged.id)?;
            event_origins.extend(write_person_data(conn, &merged)?);
            crate::edit::reorder_after_birth(conn, merged.id, birth)?;
        }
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
            &format!("INSERT INTO person (id, sex, living, locked, created_at, changed_at, father_unknown) VALUES ({NEW_PERSON}, ?1, ?2, ?3, ?4, ?5, ?6)"),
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
        row.events.retain(|e| e.verified != Verified::Only);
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
    let replacements = merge_images::replacements(other_conn)?;
    for m in unused.into_iter().filter(|m| !replacements.contains(m)) {
        media.copy(conn, m)?;
    }

    // rodiny
    for (of_id, plan) in plan_families(&mut d, this, other, pairs, &mut records)? {
        let of = &other.families[&of_id];
        // dítě převzaté k rodičům z druhého rodokmenu opustí původní rodinu
        let leave_family =
            |skip: &[PersonId], target: Option<FamilyId>| -> Result<(), StoreError> {
                for (child, relation) in &of.children {
                    if relation == "birth"
                        && !skip.contains(child)
                        && let Some(&tc) = pairs.get(child)
                        && let Some(old) = this.birth_family(tc)
                        && Some(old.id) != target
                    {
                        conn.execute(
                            "DELETE FROM family_child WHERE family_id = ?1 AND person_id = ?2",
                            params![old.id, tc],
                        )?;
                    }
                }
                Ok(())
            };
        let add_children = |fam: FamilyId, skip: &[PersonId]| -> Result<(), StoreError> {
            let mut any = false;
            for (child, relation) in of.children.iter().filter(|c| !skip.contains(&c.0)) {
                let c = ids[child];
                let added = conn.execute(
                    "INSERT OR IGNORE INTO family_child (family_id, person_id, relation, position)
                     VALUES (?1, ?2, ?3, (SELECT coalesce(max(position) + 1, 0) FROM family_child WHERE family_id = ?1))",
                    params![fam, c, relation],
                )?;
                any |= added > 0;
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
            // jen když dítě přibylo, jinak by opakované načtení něco změnilo
            if any {
                crate::edit::reorder_children(conn, fam)?;
            }
            Ok(())
        };
        match plan {
            FamilyPlan::Merge {
                this: tf,
                kind,
                events,
                skip_children,
            } => {
                let fam = &this.families[&tf];
                if kind != fam.kind {
                    conn.execute(
                        "UPDATE family SET kind = ?2 WHERE id = ?1",
                        params![tf, kind],
                    )?;
                }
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
                if events_unchanged(&events, &fam.events) {
                    event_origins.extend(origins(&events));
                } else {
                    event_origins.extend(write_events(conn, "family_id", tf, &events)?);
                }
                leave_family(&skip_children, Some(tf))?;
                add_children(tf, &skip_children)?;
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
                events.retain(|e| e.verified != Verified::Only);
                for e in &mut events {
                    e.id = 0;
                }
                event_origins.extend(write_events(conn, "family_id", fam, &events)?);
                leave_family(&skip_children, None)?;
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

    for (child, parent) in merge_verified::plan_parents(&mut d, conn, other_conn, this, pairs)? {
        crate::relation::unverified::unmark(conn, child, parent)?;
    }
    // Neověření rodiče: značka přijde jen s nově zapsaným rodičem, vazbu, kterou tento
    // rodokmen už má, nezpochybní.
    for (child, parent) in crate::relation::unverified::all(other_conn)? {
        if let (Some(&c), Some(&p)) = (ids.get(&child), ids.get(&parent))
            && !this.parents_of(c).contains(&p)
        {
            crate::relation::unverified::mark(conn, c, p)?;
        }
    }

    // názvy uživatelských polí, které tento rodokmen nemá
    for (i, label) in labels {
        conn.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [format!("custom{i}_label"), label.clone()],
        )?;
    }

    records.write(conn)?;
    // prameny a osoby propojené u událostí (kmotři, svědci …)
    let mut sources = crate::sources::SourceCopier::new(conn, other_conn)?;
    // osobě s novým nebo doplněným zápisem se posune datum poslední změny
    let touch = |persons: &str, id: i64| {
        conn.execute(
            &format!("UPDATE person SET changed_at = ?1 WHERE id IN ({persons})"),
            params![crate::edit::now_iso(), id],
        )
    };
    // obrázky u citací (výřezy z matrik) se převezmou s nimi
    let mut cited_media = |m: MediaId| media.copy(conn, m);
    for (target, origin) in event_origins {
        let before = conn.total_changes();
        crate::sources::copy_event_links(
            conn,
            other_conn,
            target,
            origin,
            &ids,
            &mut sources,
            &mut cited_media,
        )?;
        if conn.total_changes() != before {
            touch(
                "SELECT person_id FROM event WHERE id = ?2
                 UNION SELECT f.partner1 FROM event e JOIN family f ON f.id = e.family_id WHERE e.id = ?2
                 UNION SELECT f.partner2 FROM event e JOIN family f ON f.id = e.family_id WHERE e.id = ?2",
                target,
            )?;
        }
    }
    for (o, t) in &ids {
        let before = conn.total_changes();
        crate::sources::copy_person_citations(
            conn,
            other_conn,
            *t,
            *o,
            &mut sources,
            &mut cited_media,
        )?;
        crate::sources::searches::copy_searches(conn, *t, *o, &mut sources)?;
        if conn.total_changes() != before {
            touch("SELECT ?2", *t)?;
        }
    }
    sources.join_records(conn)?;
    sources.copy_unused(conn)?;
    // typ, souřadnice, jiné názvy a nadřazená místa míst
    crate::places::merge::copy_details(conn, other_conn)?;
    for (id, note) in place_notes {
        conn.execute(
            "UPDATE place SET note = ?2 WHERE id = ?1",
            params![id, note],
        )?;
    }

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
        assert_eq!(year_in("asi 2. 4. 748"), Some(748));
        assert_eq!(year_in("12.3."), None);
    }
}
