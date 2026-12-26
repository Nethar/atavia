//! Poznání souboru, který už v rodokmenu je. Rozhoduje jen obsah, na názvu nezáleží.
//! Napřed se porovná velikost (tu databáze zná bez čtení obsahu), celý obsah jen
//! u stejně velkých souborů, takže je hledání rychlé i s mnoha velkými fotkami.
//! Zmenšený obrázek (`shrink.rs`) se pozná i podle souboru, ze kterého vznikl.

use std::cell::OnceCell;
use std::collections::HashMap;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::MediaItem;
use super::paths::path_key;
use super::shrink::originals_of_size;
use crate::card::{MediaId, PersonRef};
use crate::model::PersonId;
use crate::sources::uploads;
use crate::store::{Store, StoreError};

/// Médium, které už v rodokmenu je, a kde se používá.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SameMedia {
    pub item: MediaItem,
    /// Osoby, které ho mají mezi fotkami a dokumenty.
    pub persons: Vec<PersonRef>,
    /// Osoby, kterým slouží jako portrét.
    pub portraits: Vec<PersonRef>,
    /// Názvy pramenů, u kterých je jako snímek.
    pub sources: Vec<String>,
}

/// Co se o vybraném souboru ví před vložením.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FileCheck {
    /// Stejný soubor v rodokmenu; vložením se použije on.
    pub same: Option<SameMedia>,
    /// Stejný obsah má soubor s tímto pořadím dřív ve výběru (vloží se jen jednou).
    pub repeats: Option<usize>,
}

/// Uložená média dané velikosti: nejdřív ta, která má osoba, pak používaná a ne portréty.
fn of_size(
    conn: &Connection,
    size: u64,
    person: Option<PersonId>,
) -> Result<Vec<MediaId>, StoreError> {
    if size == 0 {
        return Ok(Vec::new());
    }
    let ids = conn
        .prepare_cached(&format!(
            "SELECT m.id FROM media m WHERE length(m.data) = ?1
             ORDER BY EXISTS (SELECT 1 FROM media_link WHERE media_id = m.id AND person_id = ?2) DESC,
                      ({}), m.kind = 'portrait', m.id",
            uploads::UNUSED
        ))?
        .query_map(params![size as i64, person], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(ids)
}

/// Odkazy na soubory na disku; nejdřív ty, které má osoba.
fn linked(
    conn: &Connection,
    person: Option<PersonId>,
) -> Result<Vec<(MediaId, String)>, StoreError> {
    Ok(conn
        .prepare_cached(
            "SELECT id, linked_path FROM media m WHERE data IS NULL AND linked_path IS NOT NULL
             ORDER BY EXISTS (SELECT 1 FROM media_link WHERE media_id = m.id AND person_id = ?1) DESC, id",
        )?
        .query_map([person], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?)
}

/// Odkazy na disk připravené k hledání mnoha souborů při spojování rodokmenů.
#[derive(Default)]
pub(crate) struct Links {
    all: Vec<(MediaId, String)>,
    by_path: HashMap<String, MediaId>,
    /// Podle velikosti souboru; zjistí se z disku až při prvním hledání podle obsahu.
    by_size: OnceCell<HashMap<u64, Vec<usize>>>,
}

impl Links {
    pub fn new(conn: &Connection) -> Result<Self, StoreError> {
        let mut links = Self {
            all: linked(conn, None)?,
            ..Self::default()
        };
        for i in 0..links.all.len() {
            let (id, path) = &links.all[i];
            links.by_path.entry(path_key(path)).or_insert(*id);
        }
        Ok(links)
    }

    /// Přidá odkaz vložený během spojování; najde se už jen podle cesty, ne podle obsahu.
    pub fn add(&mut self, id: MediaId, path: &str) {
        self.by_path.entry(path_key(path)).or_insert(id);
    }

    /// Odkaz na stejnou cestu, i když je jinak zapsaná.
    pub fn path(&self, path: &str) -> Option<MediaId> {
        self.by_path.get(&path_key(path)).copied()
    }

    /// Odkaz na soubor se stejným obsahem.
    pub fn content(&self, data: &[u8]) -> Option<MediaId> {
        let by_size = self.by_size.get_or_init(|| {
            let mut out: HashMap<u64, Vec<usize>> = HashMap::new();
            for (i, (_, path)) in self.all.iter().enumerate() {
                if let Ok(m) = std::fs::metadata(path)
                    && m.is_file()
                    && m.len() > 0
                {
                    out.entry(m.len()).or_default().push(i);
                }
            }
            out
        });
        by_size
            .get(&(data.len() as u64))?
            .iter()
            .map(|&i| &self.all[i])
            .find(|(_, path)| std::fs::read(path).is_ok_and(|d| d == data))
            .map(|(id, _)| *id)
    }
}

/// Odkazy na soubory dané velikosti, které na disku jsou; nejdřív ty, které má osoba.
fn linked_of_size(
    conn: &Connection,
    size: u64,
    person: Option<PersonId>,
) -> Result<Vec<(MediaId, String)>, StoreError> {
    if size == 0 {
        return Ok(Vec::new());
    }
    Ok(linked(conn, person)?
        .into_iter()
        .filter(|(_, p)| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() == size))
        .collect())
}

fn matching(
    conn: &Connection,
    candidates: &[MediaId],
    data: &[u8],
) -> Result<Option<MediaId>, StoreError> {
    let mut equal = conn.prepare_cached("SELECT data = ?2 FROM media WHERE id = ?1")?;
    for &id in candidates {
        if equal.query_row(params![id, data], |r| r.get(0))? {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// Médium uložené v rodokmenu se stejným obsahem.
pub(crate) fn find_data(
    conn: &Connection,
    data: &[u8],
    person: Option<PersonId>,
) -> Result<Option<MediaId>, StoreError> {
    if let Some(id) = matching(conn, &of_size(conn, data.len() as u64, person)?, data)? {
        return Ok(Some(id));
    }
    Ok(shrunk_from(
        &originals_of_size(conn, data.len() as u64)?,
        data,
    ))
}

/// Zmenšený obrázek, který vznikl z tohoto obsahu.
fn shrunk_from(originals: &[(MediaId, String)], data: &[u8]) -> Option<MediaId> {
    if originals.is_empty() {
        return None;
    }
    let sha = crate::safety::sha256_hex(data);
    originals.iter().find(|(_, s)| *s == sha).map(|(id, _)| *id)
}

/// Totéž pro soubor na disku; přečte se, jen když je v rodokmenu něco stejně velkého.
/// Vkládá-li se odkazem (`link`), hledá se i odkaz na stejný soubor. Při vložení do rodokmenu
/// se odkaz za stejný soubor nepovažuje: obsah by dál závisel na disku.
pub(crate) fn find_file(
    conn: &Connection,
    path: &str,
    link: bool,
    person: Option<PersonId>,
) -> Result<Option<MediaId>, StoreError> {
    if link {
        let key = path_key(path);
        let same = linked(conn, person)?
            .into_iter()
            .find(|(_, p)| path_key(p) == key);
        if let Some((id, _)) = same {
            return Ok(Some(id));
        }
    }
    let Ok(meta) = std::fs::metadata(path) else {
        return Ok(None);
    };
    if !meta.is_file() {
        return Ok(None);
    }
    let stored = of_size(conn, meta.len(), person)?;
    let linked = if link {
        linked_of_size(conn, meta.len(), person)?
    } else {
        Vec::new()
    };
    let originals = originals_of_size(conn, meta.len())?;
    if stored.is_empty() && linked.is_empty() && originals.is_empty() {
        return Ok(None);
    }
    let Ok(data) = std::fs::read(path) else {
        return Ok(None);
    };
    if let Some(id) = matching(conn, &stored, &data)? {
        return Ok(Some(id));
    }
    if let Some(id) = shrunk_from(&originals, &data) {
        return Ok(Some(id));
    }
    Ok(linked
        .into_iter()
        .find(|(_, other)| std::fs::read(other).is_ok_and(|d| d == data))
        .map(|(id, _)| id))
}

/// U každého souboru pořadí dřívějšího souboru se stejným obsahem.
fn repeated(paths: &[String]) -> Vec<Option<usize>> {
    let mut by_size: HashMap<u64, Vec<usize>> = HashMap::new();
    let mut out = vec![None; paths.len()];
    for (i, path) in paths.iter().enumerate() {
        let size = match std::fs::metadata(path.trim()) {
            Ok(m) if m.is_file() && m.len() > 0 => m.len(),
            _ => continue,
        };
        let earlier = by_size.entry(size).or_default();
        if !earlier.is_empty()
            && let Ok(data) = std::fs::read(path.trim())
        {
            out[i] = earlier
                .iter()
                .copied()
                .find(|&j| std::fs::read(paths[j].trim()).is_ok_and(|d| d == data));
        }
        if out[i].is_none() {
            earlier.push(i);
        }
    }
    out
}

impl Store {
    fn same_media(&self, id: MediaId) -> Result<Option<SameMedia>, StoreError> {
        let Some(item) = self.media_item(id)? else {
            return Ok(None);
        };
        let (persons, portraits) = self.media_people(id)?;
        let sources = self
            .conn
            .prepare_cached(
                "SELECT DISTINCT s.title FROM source s JOIN citation c ON c.source_id = s.id
                 WHERE c.media_id = ?1
                    OR EXISTS (SELECT 1 FROM citation_image i WHERE i.citation_id = c.id AND i.media_id = ?1)
                 ORDER BY s.title",
            )?
            .query_map([id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(Some(SameMedia {
            item,
            persons,
            portraits,
            sources,
        }))
    }

    /// Které ze souborů vybraných k vložení (osobě `person`) už v rodokmenu jsou.
    pub fn check_files(
        &self,
        paths: &[String],
        link: bool,
        person: Option<PersonId>,
    ) -> Result<Vec<FileCheck>, StoreError> {
        paths
            .iter()
            .zip(repeated(paths))
            .map(|(path, repeats)| {
                let same = match find_file(&self.conn, path.trim(), link, person)? {
                    Some(id) => self.same_media(id)?,
                    None => None,
                };
                Ok(FileCheck { same, repeats })
            })
            .collect()
    }

    /// Médium, které se použije místo snímku vkládaného u pramene. Zbytek po vložení, které
    /// se k žádnému zápisu nepřipojilo, se nehlásí: uživatel o něm neví.
    pub fn check_citation_image(&self, data: &[u8]) -> Result<Option<SameMedia>, StoreError> {
        match find_data(&self.conn, data, None)? {
            Some(id) if !uploads::is_leftover(&self.conn, id)? => self.same_media(id),
            _ => Ok(None),
        }
    }
}
