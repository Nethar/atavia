//! Prameny a citace: odkud údaje v rodokmenu pocházejí (matrika, sčítání lidu,
//! kniha …), a osoby zapsané u události v jiné roli (kmotr, svědek, oddávající).
//!
//! Pramen (`source`) se zapíše jednou za rodokmen, citace (`citation`) ho připojí
//! k události nebo k osobě s upřesněním (strana, folio, odkaz na sken).

/// Tabulky pramenů a citací (schéma verze 4). Lze spustit i nad souborem,
/// kde už jsou (migrace se tak nezastaví na rozpracovaném souboru).
pub(crate) const SOURCES_SCHEMA: &str = r#"
-- Pramen: matrika, sčítací arch, kniha, web …
CREATE TABLE IF NOT EXISTS source (
    id          INTEGER PRIMARY KEY,
    title       TEXT NOT NULL,
    author      TEXT NOT NULL DEFAULT '',
    -- archiv nebo jiné místo uložení (SOA Třeboň …)
    repository  TEXT NOT NULL DEFAULT '',
    -- signatura, inventární číslo
    call_number TEXT NOT NULL DEFAULT '',
    url         TEXT NOT NULL DEFAULT '',
    note        TEXT NOT NULL DEFAULT ''
);

-- Citace: pramen u události (event_id) nebo u osoby obecně (person_id).
CREATE TABLE IF NOT EXISTS citation (
    id        INTEGER PRIMARY KEY,
    source_id INTEGER NOT NULL REFERENCES source(id) ON DELETE CASCADE,
    event_id  INTEGER REFERENCES event(id) ON DELETE CASCADE,
    person_id INTEGER REFERENCES person(id) ON DELETE CASCADE,
    position  INTEGER NOT NULL DEFAULT 0,
    -- strana, folio, číslo zápisu
    page      TEXT NOT NULL DEFAULT '',
    -- odkaz přímo na snímek se zápisem
    url       TEXT NOT NULL DEFAULT '',
    note      TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS citation_source ON citation(source_id);
CREATE INDEX IF NOT EXISTS citation_event ON citation(event_id);
CREATE INDEX IF NOT EXISTS citation_person ON citation(person_id);
"#;

pub mod archive;
pub mod entries;
pub mod header;
pub mod image_name;
pub mod registry;
pub mod scope;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::card::PersonRef;
use crate::model::PersonId;
use crate::store::{Store, StoreError};
pub use archive::{ArchiveRecord, parse_archive};
pub use entries::CitationEntry;
pub use header::{CitationHeader, parse_header};
pub use image_name::{ImageName, parse_image_name};
pub use registry::{RegistryGroup, RegistryLine};
pub use scope::{EventQuery, SourceScope, Suggestions, guess_scope};

pub type SourceId = i64;

/// Údaje pramene (formulář i seznam).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SourceData {
    pub title: String,
    pub author: String,
    pub repository: String,
    pub call_number: String,
    pub url: String,
    pub note: String,
    /// Co pramen zaznamenává: druhy zápisů, období a obce (GEDCOM `SOUR.DATA.EVEN`).
    pub scope: SourceScope,
}

/// Pramen v seznamu pramenů rodokmenu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceInfo {
    pub id: SourceId,
    #[serde(flatten)]
    pub data: SourceData,
    /// Kolikrát je pramen citovaný.
    pub citations: usize,
    /// Kolik různých zápisů to je (sdílený zápis u více údajů se počítá jednou).
    pub records: usize,
    /// Rozsah odhadnutý z citací (druhy, roky a obce citovaných událostí).
    pub inferred: SourceScope,
    /// Strana poslední citace (předvyplnění strany u další citace).
    pub last_page: String,
}

/// Citace pramene u události nebo osoby.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Citation {
    /// `None` u nové citace.
    pub id: Option<i64>,
    pub source: SourceId,
    /// Strana, folio, číslo zápisu.
    pub page: String,
    /// Odkaz přímo na snímek se zápisem.
    pub url: String,
    pub note: String,
    /// Obrázky z fotek rodokmenu (výřezy z matriky, rodný list …), v pořadí stránek.
    pub images: Vec<i64>,
    /// Sdílený zápis: citace se stejným číslem jsou tentýž zápis u víc údajů a oprava
    /// jedné se přenese do ostatních. `None` = samostatná citace (i po odpojení).
    pub share: Option<i64>,
    /// Kolik dalších údajů zápis sdílí (jen pro zobrazení, při zápisu se nečte).
    pub shared: usize,
    /// Připojit ke sdílenému zápisu citace s tímto id („Použít zápis, který už máte“).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub share_with: Option<i64>,
}

/// Kde je pramen citovaný (seznam ve správě pramenů).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceUse {
    /// Osoba, u které citace je (u události svazku oba partneři).
    pub people: Vec<PersonRef>,
    /// Druh události; `None` = citace u osoby obecně.
    pub event_kind: Option<String>,
    pub date: String,
    pub page: String,
    /// Obrázky u citace (výřezy z matriky).
    pub images: Vec<i64>,
    /// Přepis zápisu nebo poznámka k citaci.
    pub note: String,
    /// Id citace (pro odpojení ze sdíleného zápisu).
    pub citation: i64,
    /// Sdílený zápis, do kterého citace patří; `None` = samostatný zápis.
    pub share: Option<i64>,
}

/// Osoba zapsaná u cizí události v roli (kmotr, svědek …), pro kartu osoby.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventRole {
    /// Kód role (`godparent`, `witness`, `officiant` …).
    pub role: String,
    /// Druh události (`baptism`, `marriage` …).
    pub event_kind: String,
    pub date: String,
    /// Osoba nebo partneři, ke kterým událost patří.
    pub people: Vec<PersonRef>,
}

/// Citace u události (`column` = `event_id`) nebo u osoby (`person_id`).
pub(crate) fn read_citations(
    conn: &Connection,
    column: &str,
    id: i64,
) -> Result<Vec<Citation>, StoreError> {
    let extra = if column == "person_id" {
        " AND event_id IS NULL"
    } else {
        ""
    };
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT c.id, c.source_id, c.page, c.url, c.note, c.media_id, c.share_id,
                (SELECT count(*) FROM citation x WHERE x.share_id = c.share_id AND x.id <> c.id)
         FROM citation c WHERE c.{column} = ?1{extra}
         ORDER BY c.position, c.id"
    ))?;
    let out = stmt
        .query_map([id], |r| {
            Ok((
                Citation {
                    id: Some(r.get(0)?),
                    source: r.get(1)?,
                    page: r.get(2)?,
                    url: r.get(3)?,
                    note: r.get(4)?,
                    images: Vec::new(),
                    share: r.get(6)?,
                    shared: r.get::<_, i64>(7)? as usize,
                    share_with: None,
                },
                r.get::<_, Option<i64>>(5)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut images = conn.prepare_cached(
        "SELECT media_id FROM citation_image WHERE citation_id = ?1 ORDER BY position, id",
    )?;
    let mut result = Vec::with_capacity(out.len());
    for (mut c, first) in out {
        c.images = images
            .query_map([c.id], |r| r.get(0))?
            .collect::<Result<Vec<i64>, _>>()?;
        // soubor ze starší verze (jen jeden obrázek ve sloupci media_id)
        if c.images.is_empty()
            && let Some(m) = first
        {
            c.images.push(m);
        }
        result.push(c);
    }
    Ok(result)
}

/// Zapíše obrázky citace: první i do sloupce `media_id` (ten čtou starší verze),
/// všechny do `citation_image`. Smazané obrázky se vynechají.
fn write_images(conn: &Connection, citation: i64, images: &[i64]) -> Result<(), StoreError> {
    let mut kept: Vec<i64> = Vec::new();
    for &m in images {
        if !kept.contains(&m) && existing_media(conn, Some(m))?.is_some() {
            kept.push(m);
        }
    }
    conn.execute(
        "UPDATE citation SET media_id = ?2 WHERE id = ?1",
        params![citation, kept.first()],
    )?;
    conn.execute(
        "DELETE FROM citation_image WHERE citation_id = ?1",
        [citation],
    )?;
    for (pos, m) in kept.iter().enumerate() {
        conn.execute(
            "INSERT INTO citation_image (citation_id, media_id, position) VALUES (?1, ?2, ?3)",
            params![citation, m, pos as i64],
        )?;
    }
    Ok(())
}

/// Obsah zápisu, který sdílené citace mají společný.
type ShareContent = (SourceId, String, String, String, Vec<i64>);

fn share_content(conn: &Connection, citation: i64) -> Result<ShareContent, StoreError> {
    let (source, page, url, note, first): (SourceId, String, String, String, Option<i64>) = conn
        .query_row(
            "SELECT source_id, page, url, note, media_id FROM citation WHERE id = ?1",
            [citation],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
    let mut images: Vec<i64> = conn
        .prepare_cached(
            "SELECT media_id FROM citation_image WHERE citation_id = ?1 ORDER BY position, id",
        )?
        .query_map([citation], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    if images.is_empty() {
        images.extend(first);
    }
    Ok((source, page, url, note, images))
}

thread_local! {
    /// Sdílené zápisy, jejichž oprava se v probíhající úpravě už přenesla. Další citace
    /// téhož zápisu ve stejném formuláři (s původním obsahem) ji pak nepřepíšou zpět.
    static SHARE_DONE: std::cell::RefCell<std::collections::HashSet<i64>> =
        std::cell::RefCell::new(std::collections::HashSet::new());
}

/// Začátek úpravy: žádná oprava sdíleného zápisu se zatím nepřenesla.
pub(crate) fn reset_share_propagation() {
    SHARE_DONE.with(|d| d.borrow_mut().clear());
}

/// Číslo sdíleného zápisu citace `with`; když ho ještě nemá, dostane nové.
fn share_of(conn: &Connection, with: i64) -> Result<Option<i64>, StoreError> {
    let current: Option<Option<i64>> = conn
        .query_row("SELECT share_id FROM citation WHERE id = ?1", [with], |r| {
            r.get(0)
        })
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            e => Err(e),
        })?;
    match current {
        None => Ok(None),
        Some(Some(g)) => Ok(Some(g)),
        Some(None) => {
            let g: i64 = conn.query_row(
                "SELECT coalesce(max(share_id), 0) + 1 FROM citation",
                [],
                |r| r.get(0),
            )?;
            conn.execute(
                "UPDATE citation SET share_id = ?2 WHERE id = ?1",
                params![with, g],
            )?;
            Ok(Some(g))
        }
    }
}

/// Nahradí citace události nebo osoby. Citace s neexistujícím pramenem se přeskočí.
/// Změna sdíleného zápisu (pramen, strana, odkaz, přepis, výřezy) se přenese do všech
/// citací téhož zápisu u jiných údajů.
pub(crate) fn write_citations(
    conn: &Connection,
    column: &str,
    id: i64,
    citations: &[Citation],
) -> Result<(), StoreError> {
    let extra = if column == "person_id" {
        " AND event_id IS NULL"
    } else {
        ""
    };
    // připojení ke sdílenému zápisu a dosavadní obsah sdílených zápisů (před smazáním)
    let mut joined: Vec<Option<i64>> = Vec::with_capacity(citations.len());
    for c in citations {
        joined.push(match c.share_with {
            // citace, ke které se připojuje, mohla být mezitím přepsaná (nové id)
            Some(with) => share_of(conn, with)?.or(c.share),
            None => c.share,
        });
    }
    let mut before: std::collections::HashMap<i64, ShareContent> = std::collections::HashMap::new();
    {
        let old: Vec<(i64, i64)> = conn
            .prepare(&format!(
                "SELECT id, share_id FROM citation WHERE {column} = ?1{extra} AND share_id IS NOT NULL"
            ))?
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for (cid, g) in old {
            before.entry(g).or_insert(share_content(conn, cid)?);
        }
    }
    conn.execute(
        &format!("DELETE FROM citation WHERE {column} = ?1{extra}"),
        [id],
    )?;
    for (pos, (c, share)) in citations.iter().zip(joined).enumerate() {
        let exists: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM source WHERE id = ?1)",
            [c.source],
            |r| r.get(0),
        )?;
        if !exists {
            continue;
        }
        // citace si nechá své id (pokud je volné), aby na ni šlo dál odkazovat
        // (připojení sdíleného zápisu z jiného údaje v téže úpravě)
        let keep_id = match c.id {
            Some(old) => !conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM citation WHERE id = ?1)",
                [old],
                |r| r.get::<_, bool>(0),
            )?,
            None => false,
        };
        conn.execute(
            &format!(
                "INSERT INTO citation (id, source_id, {column}, position, page, url, note, share_id)
                 VALUES (?8, ?1, ?2, ?3, ?4, ?5, ?6, ?7)"
            ),
            params![
                c.source,
                id,
                pos as i64,
                c.page.trim(),
                c.url.trim(),
                c.note.trim(),
                share,
                if keep_id { c.id } else { None }
            ],
        )?;
        let new_id = conn.last_insert_rowid();
        write_images(conn, new_id, &c.images)?;
        // oprava sdíleného zápisu platí všude (jen když se opravdu změnil)
        if let Some(g) = share {
            let old = match before.remove(&g) {
                Some(old) => old,
                // nově připojená citace: porovná se s ostatními citacemi zápisu
                None => match conn
                    .query_row(
                        "SELECT id FROM citation WHERE share_id = ?1 AND id <> ?2 LIMIT 1",
                        params![g, new_id],
                        |r| r.get::<_, i64>(0),
                    )
                    .map(Some)
                    .or_else(|e| match e {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        e => Err(e),
                    })? {
                    Some(other) => share_content(conn, other)?,
                    None => continue,
                },
            };
            let now = share_content(conn, new_id)?;
            if now != old && SHARE_DONE.with(|d| d.borrow().contains(&g)) {
                // oprava už přišla z jiné citace téhož zápisu v této úpravě: platí ta
                let other: Option<i64> = conn
                    .query_row(
                        "SELECT id FROM citation WHERE share_id = ?1 AND id <> ?2 LIMIT 1",
                        params![g, new_id],
                        |r| r.get(0),
                    )
                    .map(Some)
                    .or_else(|e| match e {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        e => Err(e),
                    })?;
                if let Some(other) = other {
                    let group = share_content(conn, other)?;
                    conn.execute(
                        "UPDATE citation SET source_id = ?2, page = ?3, url = ?4, note = ?5 WHERE id = ?1",
                        params![new_id, group.0, group.1, group.2, group.3],
                    )?;
                    write_images(conn, new_id, &group.4)?;
                }
            } else if now != old {
                SHARE_DONE.with(|d| d.borrow_mut().insert(g));
                let others: Vec<i64> = conn
                    .prepare_cached("SELECT id FROM citation WHERE share_id = ?1 AND id <> ?2")?
                    .query_map(params![g, new_id], |r| r.get(0))?
                    .collect::<Result<_, _>>()?;
                for other in others {
                    conn.execute(
                        "UPDATE citation SET source_id = ?2, page = ?3, url = ?4, note = ?5 WHERE id = ?1",
                        params![other, now.0, now.1, now.2, now.3],
                    )?;
                    write_images(conn, other, &now.4)?;
                }
            }
        }
    }
    Ok(())
}

/// Obrázek citace, pokud v rodokmenu je (smazaný se zahodí).
fn existing_media(conn: &Connection, media: Option<i64>) -> Result<Option<i64>, StoreError> {
    let Some(m) = media else { return Ok(None) };
    let exists: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM media WHERE id = ?1)",
        [m],
        |r| r.get(0),
    )?;
    Ok(exists.then_some(m))
}

fn trimmed(d: &SourceData) -> SourceData {
    SourceData {
        title: d.title.trim().to_string(),
        author: d.author.trim().to_string(),
        repository: d.repository.trim().to_string(),
        call_number: d.call_number.trim().to_string(),
        url: d.url.trim().to_string(),
        note: d.note.trim_end().to_string(),
        scope: d.scope.cleaned(),
    }
}

pub(crate) fn insert_source(conn: &Connection, d: &SourceData) -> Result<SourceId, StoreError> {
    let d = trimmed(d);
    conn.execute(
        "INSERT INTO source (title, author, repository, call_number, url, note,
            scope_kinds, scope_from, scope_to, scope_places)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            d.title,
            d.author,
            d.repository,
            d.call_number,
            d.url,
            d.note,
            d.scope.kinds_text(),
            d.scope.from,
            d.scope.to,
            d.scope.places_text()
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Osoby, ke kterým patří událost (osoba sama, u svazku partneři).
fn event_people(store: &Store, event: i64) -> Result<Vec<PersonRef>, StoreError> {
    let ids: Vec<PersonId> = {
        let mut stmt = store.conn.prepare_cached(
            "SELECT e.person_id FROM event e WHERE e.id = ?1 AND e.person_id IS NOT NULL
             UNION ALL SELECT f.partner1 FROM event e JOIN family f ON f.id = e.family_id
               WHERE e.id = ?1 AND f.partner1 IS NOT NULL
             UNION ALL SELECT f.partner2 FROM event e JOIN family f ON f.id = e.family_id
               WHERE e.id = ?1 AND f.partner2 IS NOT NULL",
        )?;
        stmt.query_map([event], |r| r.get(0))?
            .collect::<Result<_, _>>()?
    };
    let mut out = Vec::new();
    for id in ids {
        if let Some(r) = store.person_ref(id)? {
            out.push(r);
        }
    }
    Ok(out)
}

/// Řádek citace: událost, osoba, strana, druh a datum události.
type UseRow = (
    Option<i64>,
    Option<PersonId>,
    String,
    Option<String>,
    String,
    i64,
    String,
    Option<i64>,
    Option<i64>,
);

/// Nepoužitý dokument (bez osoby, portrétu i citace) se stejným obsahem.
fn unused_copy(conn: &Connection, file_type: &str, data: &[u8]) -> Result<Option<i64>, StoreError> {
    Ok(conn
        .query_row(
            "SELECT id FROM media m
             WHERE kind = 'document' AND file_type = ?1 AND length(data) = ?2
               AND NOT EXISTS (SELECT 1 FROM media_link WHERE media_id = m.id)
               AND NOT EXISTS (SELECT 1 FROM person WHERE portrait_media_id = m.id)
               AND NOT EXISTS (SELECT 1 FROM citation_image WHERE media_id = m.id)
               AND NOT EXISTS (SELECT 1 FROM citation WHERE media_id = m.id)
               AND year = '' AND comment = '' AND data = ?3
             ORDER BY id LIMIT 1",
            params![file_type, data.len() as i64, data],
            |r| r.get(0),
        )
        .optional()?)
}

impl Store {
    /// Všechny prameny rodokmenu seřazené podle názvu.
    pub fn sources(&self) -> Result<Vec<SourceInfo>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.author, s.repository, s.call_number, s.url, s.note,
                    (SELECT count(*) FROM citation c WHERE c.source_id = s.id),
                    s.scope_kinds, s.scope_from, s.scope_to, s.scope_places,
                    (SELECT count(DISTINCT coalesce('s' || c.share_id, 'c' || c.id))
                     FROM citation c WHERE c.source_id = s.id)
             FROM source s",
        )?;
        let usage = scope::usages(&self.conn)?;
        let mut out = stmt
            .query_map([], |r| {
                Ok(SourceInfo {
                    id: r.get(0)?,
                    data: SourceData {
                        title: r.get(1)?,
                        author: r.get(2)?,
                        repository: r.get(3)?,
                        call_number: r.get(4)?,
                        url: r.get(5)?,
                        note: r.get(6)?,
                        scope: SourceScope::from_columns(
                            &r.get::<_, String>(8)?,
                            r.get(9)?,
                            r.get(10)?,
                            &r.get::<_, String>(11)?,
                        ),
                    },
                    citations: r.get::<_, i64>(7)? as usize,
                    records: r.get::<_, i64>(12)? as usize,
                    inferred: SourceScope::default(),
                    last_page: String::new(),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        for s in &mut out {
            if let Some(u) = usage.get(&s.id) {
                s.inferred = u.inferred.clone();
                s.last_page = u.last_page.clone();
            }
        }
        out.sort_by(|a, b| {
            crate::web::data::cmp_cs(&a.data.title, &b.data.title)
                .then_with(|| crate::web::data::cmp_cs(&a.data.repository, &b.data.repository))
                .then(a.id.cmp(&b.id))
        });
        Ok(out)
    }

    /// Připojí obrázek z fotek rodokmenu (výřez z matriky, rodný list …) jako pramen
    /// k události osoby (`event`), nebo k osobě obecně (`event` = `None`).
    /// Je-li tam už stejná citace (pramen a strana) bez obrázku, obrázek se doplní k ní.
    pub fn cite_with_media(
        &mut self,
        person: PersonId,
        event: Option<i64>,
        source: SourceId,
        page: &str,
        media: i64,
    ) -> Result<(), StoreError> {
        let exists = |sql: &str, id: i64| -> Result<bool, StoreError> {
            Ok(self.conn.query_row(sql, [id], |r| r.get(0))?)
        };
        if !exists("SELECT EXISTS (SELECT 1 FROM source WHERE id = ?1)", source)? {
            return Err(StoreError::Invalid(tr!("sources.no_source")));
        }
        if !exists("SELECT EXISTS (SELECT 1 FROM media WHERE id = ?1)", media)? {
            return Err(StoreError::Invalid(tr!("sources.no_media")));
        }
        let name = self
            .person_ref(person)?
            .ok_or_else(|| StoreError::Invalid(tr!("sources.no_event")))?
            .name;
        if let Some(e) = event
            && !event_people(self, e)?.iter().any(|p| p.id == person)
        {
            return Err(StoreError::Invalid(tr!("sources.no_event")));
        }
        let label = tr!("history.source_image", name = name);
        let citation = Citation {
            source,
            page: page.trim().to_string(),
            images: vec![media],
            ..Default::default()
        };
        self.edit(&label, |c| match event {
            Some(e) => add_citation(c, "event_id", e, &citation),
            None => add_citation(c, "person_id", person, &citation),
        })
    }

    /// Přidá k události pramen („Hledej v…“ na kartě osoby). Strana zůstane prázdná,
    /// doplní se při úpravě události.
    pub fn cite_event(&mut self, event: i64, source: SourceId) -> Result<(), StoreError> {
        let title: String = self
            .conn
            .query_row("SELECT title FROM source WHERE id = ?1", [source], |r| {
                r.get(0)
            })
            .map_err(|_| StoreError::Invalid(tr!("sources.no_source")))?;
        let people = event_people(self, event)?;
        if people.is_empty() {
            return Err(StoreError::Invalid(tr!("sources.no_event")));
        }
        let name = people
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let label = tr!("history.source_cite", source = title, name = name);
        let citation = Citation {
            source,
            ..Default::default()
        };
        self.edit(&label, |c| add_citation(c, "event_id", event, &citation))
    }

    /// Vloží obrázek ze schránky nebo přetažený soubor (výřez z matriky) do rodokmenu
    /// jako dokument; citace ho pak uvede v `images`. Vrátí číslo obrázku. Tentýž snímek,
    /// který zůstal nepoužitý po dřívějším vložení, se použije znovu, aby se nehromadily kopie.
    pub fn add_citation_image(
        &mut self,
        title: &str,
        file_type: &str,
        data: &[u8],
    ) -> Result<i64, StoreError> {
        if data.is_empty() {
            return Err(StoreError::Invalid(tr!("sources.no_media")));
        }
        let title = match title.trim() {
            "" => tr!("sources.image_title"),
            t => t.to_string(),
        };
        let file_type = file_type
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase();
        let label = tr!("history.citation_image", name = title.as_str());
        self.edit(&label, |c| {
            if let Some(id) = unused_copy(c, &file_type, data)? {
                c.execute(
                    "UPDATE media SET title = ?2 WHERE id = ?1",
                    params![id, title],
                )?;
                return Ok(id);
            }
            c.execute(
                "INSERT INTO media (kind, title, year, comment, file_type, linked_path, data)
                 VALUES ('document', ?1, '', '', ?2, NULL, ?3)",
                params![title, file_type, data],
            )?;
            Ok(c.last_insert_rowid())
        })
    }

    /// Nový pramen.
    pub fn create_source(&mut self, data: &SourceData) -> Result<SourceId, StoreError> {
        if data.title.trim().is_empty() {
            return Err(StoreError::Invalid(tr!("sources.title_required")));
        }
        let label = tr!("history.source_create", name = data.title.trim());
        self.edit(&label, |c| insert_source(c, data))
    }

    /// Uloží změněné údaje pramene.
    pub fn update_source(&mut self, id: SourceId, data: &SourceData) -> Result<(), StoreError> {
        if data.title.trim().is_empty() {
            return Err(StoreError::Invalid(tr!("sources.title_required")));
        }
        let label = tr!("history.source_edit", name = data.title.trim());
        self.edit(&label, |c| {
            let d = trimmed(data);
            let n = c.execute(
                "UPDATE source SET title = ?2, author = ?3, repository = ?4, call_number = ?5,
                    url = ?6, note = ?7, scope_kinds = ?8, scope_from = ?9, scope_to = ?10,
                    scope_places = ?11 WHERE id = ?1",
                params![
                    id,
                    d.title,
                    d.author,
                    d.repository,
                    d.call_number,
                    d.url,
                    d.note,
                    d.scope.kinds_text(),
                    d.scope.from,
                    d.scope.to,
                    d.scope.places_text()
                ],
            )?;
            if n == 0 {
                return Err(StoreError::Invalid(tr!("sources.no_source")));
            }
            Ok(())
        })
    }

    /// Smaže pramen i všechny jeho citace.
    pub fn delete_source(&mut self, id: SourceId) -> Result<(), StoreError> {
        let title: String = self
            .conn
            .query_row("SELECT title FROM source WHERE id = ?1", [id], |r| r.get(0))
            .map_err(|_| StoreError::Invalid(tr!("sources.no_source")))?;
        let label = tr!("history.source_delete", name = title);
        self.edit(&label, |c| {
            c.execute("DELETE FROM source WHERE id = ?1", [id])?;
            Ok(())
        })
    }

    /// Spojí pramen `other` do pramene `into`: citace přejdou, `other` zanikne.
    pub fn merge_sources(&mut self, into: SourceId, other: SourceId) -> Result<(), StoreError> {
        if into == other {
            return Ok(());
        }
        let title = |id: SourceId| -> Result<String, StoreError> {
            self.conn
                .query_row("SELECT title FROM source WHERE id = ?1", [id], |r| r.get(0))
                .map_err(|_| StoreError::Invalid(tr!("sources.no_source")))
        };
        let label = tr!(
            "history.source_merge",
            name = title(other)?,
            into = title(into)?
        );
        self.edit(&label, |c| {
            c.execute(
                "UPDATE citation SET source_id = ?1 WHERE source_id = ?2",
                [into, other],
            )?;
            c.execute("DELETE FROM source WHERE id = ?1", [other])?;
            Ok(())
        })
    }

    /// Kde všude je pramen citovaný.
    pub fn source_uses(&self, id: SourceId) -> Result<Vec<SourceUse>, StoreError> {
        let rows: Vec<UseRow> = {
            let mut stmt = self.conn.prepare(
                "SELECT c.event_id, c.person_id, c.page, e.kind, coalesce(e.date_text, ''),
                        c.id, c.note, c.media_id, c.share_id
                 FROM citation c LEFT JOIN event e ON e.id = c.event_id
                 WHERE c.source_id = ?1
                 ORDER BY e.sort_key IS NULL, e.sort_key, c.id",
            )?;
            stmt.query_map([id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                ))
            })?
            .collect::<Result<_, _>>()?
        };
        let mut images_of = self.conn.prepare_cached(
            "SELECT media_id FROM citation_image WHERE citation_id = ?1 ORDER BY position, id",
        )?;
        let mut out = Vec::new();
        for (event, person, page, kind, date, cid, note, first, share) in rows {
            let mut images: Vec<i64> = images_of
                .query_map([cid], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            if images.is_empty() {
                images.extend(first);
            }
            let people = match (event, person) {
                (Some(e), _) => event_people(self, e)?,
                (None, Some(p)) => self.person_ref(p)?.into_iter().collect(),
                (None, None) => Vec::new(),
            };
            out.push(SourceUse {
                people,
                event_kind: kind,
                date,
                page,
                images,
                note,
                citation: cid,
                share,
            });
        }
        Ok(out)
    }

    /// Odpojí citaci ze sdíleného zápisu: dál bude mít vlastní kopii obsahu.
    /// Zůstane-li ve skupině jediná citace, přestane být sdílená i ona.
    pub fn detach_citation(&mut self, citation: i64) -> Result<(), StoreError> {
        let (share, title): (Option<i64>, String) = self
            .conn
            .query_row(
                "SELECT c.share_id, s.title FROM citation c JOIN source s ON s.id = c.source_id
                 WHERE c.id = ?1",
                [citation],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| StoreError::Invalid(tr!("sources.no_citation")))?;
        let Some(share) = share else {
            return Ok(());
        };
        self.edit(&tr!("history.citation_detach", name = title), |c| {
            c.execute(
                "UPDATE citation SET share_id = NULL WHERE id = ?1",
                [citation],
            )?;
            let left: i64 = c.query_row(
                "SELECT count(*) FROM citation WHERE share_id = ?1",
                [share],
                |r| r.get(0),
            )?;
            if left < 2 {
                c.execute(
                    "UPDATE citation SET share_id = NULL WHERE share_id = ?1",
                    [share],
                )?;
            }
            Ok(())
        })
    }

    /// Události jiných osob, u kterých je osoba zapsaná v roli (kmotr, svědek …).
    pub fn event_roles(&self, person: PersonId) -> Result<Vec<EventRole>, StoreError> {
        let rows: Vec<(i64, String, String, String)> = {
            let mut stmt = self.conn.prepare_cached(
                "SELECT e.id, d.kind, e.kind, e.date_text
                 FROM event_detail d JOIN event e ON e.id = d.event_id
                 WHERE d.person_id = ?1
                 ORDER BY e.sort_key IS NULL, e.sort_key, e.id, d.id",
            )?;
            stmt.query_map([person], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<Result<_, _>>()?
        };
        let mut out = Vec::new();
        for (event, role, event_kind, date) in rows {
            out.push(EventRole {
                role,
                event_kind,
                date,
                people: event_people(self, event)?,
            });
        }
        Ok(out)
    }
}

// ───────────────────── spojování rodokmenů ─────────────────────

/// Převádí prameny druhého rodokmenu do tohoto; stejný pramen (shodné údaje)
/// se nezakládá dvakrát.
pub(crate) struct SourceCopier<'a> {
    other: &'a Connection,
    map: std::collections::HashMap<SourceId, SourceId>,
}

fn read_source(conn: &Connection, id: SourceId) -> Result<SourceData, StoreError> {
    Ok(conn.query_row(
        "SELECT title, author, repository, call_number, url, note,
                scope_kinds, scope_from, scope_to, scope_places FROM source WHERE id = ?1",
        [id],
        |r| {
            Ok(SourceData {
                title: r.get(0)?,
                author: r.get(1)?,
                repository: r.get(2)?,
                call_number: r.get(3)?,
                url: r.get(4)?,
                note: r.get(5)?,
                scope: SourceScope::from_columns(
                    &r.get::<_, String>(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    &r.get::<_, String>(9)?,
                ),
            })
        },
    )?)
}

impl<'a> SourceCopier<'a> {
    pub(crate) fn new(other: &'a Connection) -> Self {
        Self {
            other,
            map: Default::default(),
        }
    }

    /// Číslo pramene `id` druhého rodokmenu v tomto rodokmenu.
    pub(crate) fn copy(&mut self, conn: &Connection, id: SourceId) -> Result<SourceId, StoreError> {
        if let Some(&t) = self.map.get(&id) {
            return Ok(t);
        }
        let d = read_source(self.other, id)?;
        let found: Option<SourceId> = {
            conn.query_row(
                "SELECT id FROM source WHERE title = ?1 AND author = ?2 AND repository = ?3
                   AND call_number = ?4 ORDER BY id LIMIT 1",
                params![d.title, d.author, d.repository, d.call_number],
                |r| r.get(0),
            )
            .optional()?
        };
        let t = match found {
            Some(t) => t,
            None => insert_source(conn, &d)?,
        };
        self.map.insert(id, t);
        Ok(t)
    }

    /// Převezme i prameny, které druhý rodokmen nikde necituje.
    pub(crate) fn copy_unused(&mut self, conn: &Connection) -> Result<(), StoreError> {
        let ids: Vec<SourceId> = self
            .other
            .prepare("SELECT id FROM source ORDER BY id")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        for id in ids {
            self.copy(conn, id)?;
        }
        Ok(())
    }
}

/// Přidá citaci, pokud stejná (pramen a strana) u cíle ještě není; u stejné citace
/// jen doplní obrázky, které ještě nemá.
pub(crate) fn add_citation(
    conn: &Connection,
    column: &str,
    id: i64,
    c: &Citation,
) -> Result<(), StoreError> {
    let extra = if column == "person_id" {
        " AND event_id IS NULL"
    } else {
        ""
    };
    let present: Option<i64> = {
        conn.query_row(
            &format!(
                "SELECT id FROM citation WHERE {column} = ?1{extra}
                   AND source_id = ?2 AND page = ?3 ORDER BY id LIMIT 1"
            ),
            params![id, c.source, c.page],
            |r| r.get(0),
        )
        .optional()?
    };
    match present {
        Some(cid) => {
            if c.images.is_empty() {
                return Ok(());
            }
            let mut images: Vec<i64> = {
                let mut stmt = conn.prepare(
                    "SELECT media_id FROM citation_image WHERE citation_id = ?1 ORDER BY position, id",
                )?;
                stmt.query_map([cid], |r| r.get(0))?
                    .collect::<Result<_, _>>()?
            };
            if images.is_empty() {
                let first: Option<i64> =
                    conn.query_row("SELECT media_id FROM citation WHERE id = ?1", [cid], |r| {
                        r.get(0)
                    })?;
                images.extend(first);
            }
            for m in &c.images {
                if !images.contains(m) {
                    images.push(*m);
                }
            }
            write_images(conn, cid, &images)?;
        }
        None => {
            conn.execute(
                &format!(
                    "INSERT INTO citation (source_id, {column}, position, page, url, note)
                     VALUES (?1, ?2, (SELECT coalesce(max(position) + 1, 0) FROM citation WHERE {column} = ?2{extra}), ?3, ?4, ?5)"
                ),
                params![c.source, id, c.page, c.url, c.note],
            )?;
            write_images(conn, conn.last_insert_rowid(), &c.images)?;
        }
    }
    Ok(())
}

/// Převod čísla obrázku druhého rodokmenu na obrázek tohoto rodokmenu (případně ho převezme).
pub(crate) type MediaMap<'a> = dyn FnMut(i64) -> Result<Option<i64>, StoreError> + 'a;

/// Převezme k události `target` prameny a propojené osoby události `origin`
/// druhého rodokmenu (`ids` převádí osoby druhého rodokmenu na osoby tohoto).
pub(crate) fn copy_event_links(
    conn: &Connection,
    other: &Connection,
    target: i64,
    origin: i64,
    ids: &std::collections::HashMap<PersonId, PersonId>,
    sources: &mut SourceCopier<'_>,
    media: &mut MediaMap<'_>,
) -> Result<(), StoreError> {
    for mut c in read_citations(other, "event_id", origin)? {
        c.source = sources.copy(conn, c.source)?;
        // obrázek je v druhém rodokmenu pod jiným číslem
        let mut images = Vec::new();
        for m in &c.images {
            images.extend(media(*m)?);
        }
        c.images = images;
        add_citation(conn, "event_id", target, &c)?;
    }
    let linked: Vec<(String, String, PersonId)> = other
        .prepare_cached(
            "SELECT kind, value, person_id FROM event_detail
             WHERE event_id = ?1 AND person_id IS NOT NULL",
        )?
        .query_map([origin], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (kind, value, person) in linked {
        if let Some(p) = ids.get(&person) {
            conn.execute(
                "UPDATE event_detail SET person_id = ?4
                 WHERE event_id = ?1 AND kind = ?2 AND value = ?3 AND person_id IS NULL",
                params![target, kind, value, p],
            )?;
        }
    }
    Ok(())
}

/// Převezme prameny k osobě obecně z osoby `origin` druhého rodokmenu.
pub(crate) fn copy_person_citations(
    conn: &Connection,
    other: &Connection,
    target: PersonId,
    origin: PersonId,
    sources: &mut SourceCopier<'_>,
    media: &mut MediaMap<'_>,
) -> Result<(), StoreError> {
    for mut c in read_citations(other, "person_id", origin)? {
        c.source = sources.copy(conn, c.source)?;
        let mut images = Vec::new();
        for m in &c.images {
            images.extend(media(*m)?);
        }
        c.images = images;
        add_citation(conn, "person_id", target, &c)?;
    }
    Ok(())
}
