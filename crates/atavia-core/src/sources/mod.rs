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
pub mod frame;
pub mod header;
pub mod image_name;
pub mod known;
pub(crate) mod main_event;
pub(crate) mod main_images;
pub mod record;
pub mod registry;
pub mod scope;
pub mod searches;
pub(crate) mod uploads;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::card::PersonRef;
use crate::media::shrink::{remember_original, to_jpeg};
use crate::model::PersonId;
use crate::numbers::{NEW_MEDIA, NEW_SOURCE};
use crate::store::{Store, StoreError};
pub use archive::{ArchiveRecord, parse_archive};
pub use entries::{CitationEntry, EntryUse, PickContext, PickKin};
pub use frame::ImageFrame;
pub use header::{CitationHeader, parse_header};
pub use image_name::{ImageName, parse_image_name};
pub use known::KnownBook;
pub(crate) use main_images::is_strip;
pub use record::{RecordGroup, RecordItem, RecordTarget};
pub use registry::{RegistryGroup, RegistryLine};
pub use scope::{EventQuery, SourceDefaults, SourceScope, Suggestions, guess_scope};
pub use searches::{SearchCount, SearchState, SearchUse, SourceSearch};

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
    /// Co to je, jde-li o samostatný dokument (rodný list, parte, dopis …); u knih prázdné.
    pub document: String,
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
    /// Místo pro zápisy, u kterých kniha zatím chybí (viz `unsorted_source`); není to pramen.
    pub unsorted: bool,
}

/// Citace pramene u události nebo osoby.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Citation {
    /// `None` u nové citace.
    pub id: Option<i64>,
    /// Pramen; při zápisu 0 = zatím bez knihy.
    pub source: SourceId,
    /// Strana, folio, číslo zápisu.
    pub page: String,
    /// Odkaz přímo na snímek se zápisem.
    pub url: String,
    pub note: String,
    /// Obrázky z fotek rodokmenu (výřezy z matriky, rodný list …), v pořadí stránek.
    pub images: Vec<i64>,
    /// Označené části obrázků: kde na snímku celé stránky zápis je. Obrázek bez rámečku
    /// tu není.
    pub frames: Vec<ImageFrame>,
    /// Sdílený zápis: citace se stejným číslem jsou tentýž zápis u víc údajů a oprava
    /// jedné se přenese do ostatních. `None` = samostatná citace (i po odpojení).
    pub share: Option<i64>,
    /// Kolik dalších údajů zápis sdílí (jen pro zobrazení, při zápisu se nečte).
    pub shared: usize,
    /// U sdíleného zápisu: událost této citace je hlavní, zápis je o ní. Při zápisu ji `true`
    /// zvolí, `false` nic nemění. Samostatný zápis je hlavní vždy.
    pub main: bool,
    /// Hlavní událost, je-li mimo upravovaný údaj.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_at: Option<i64>,
    /// Připojit ke sdílenému zápisu citace s tímto id („Použít zápis, který už máte“).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub share_with: Option<i64>,
    /// Další údaje, ke kterým se má zápis při uložení připojit („Zápis dokládá“).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub link: Vec<RecordTarget>,
    /// Údaje, od kterých se má zápis při uložení odpojit.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unlink: Vec<RecordTarget>,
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
    /// Odkaz přímo na snímek se zápisem.
    pub url: String,
    /// Obrázky u citace (výřezy z matriky) a označené části.
    pub images: Vec<i64>,
    pub frames: Vec<ImageFrame>,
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
                    share: r.get(6)?,
                    shared: r.get::<_, i64>(7)? as usize,
                    ..Default::default()
                },
                r.get::<_, Option<i64>>(5)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut result = Vec::with_capacity(out.len());
    for (mut c, first) in out {
        if let Some(cid) = c.id {
            (c.images, c.frames) = read_images(conn, cid, first)?;
            c.main = match c.share {
                Some(share) => main_event::main_of(conn, share)? == Some(cid),
                None => true,
            };
        }
        result.push(c);
    }
    Ok(result)
}

/// Obrázky citace v pořadí a jejich rámečky. `first` je sloupec `media_id`: soubor ze
/// starší verze má jen ten.
fn read_images(
    conn: &Connection,
    citation: i64,
    first: Option<i64>,
) -> Result<(Vec<i64>, Vec<ImageFrame>), StoreError> {
    let rows: Vec<(i64, String)> = conn
        .prepare_cached(
            "SELECT media_id, frame FROM citation_image WHERE citation_id = ?1 ORDER BY position, id",
        )?
        .query_map([citation], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    if rows.is_empty() {
        return Ok((first.into_iter().collect(), Vec::new()));
    }
    let frames = rows
        .iter()
        .filter_map(|(m, frame)| ImageFrame::from_column(*m, frame))
        .collect();
    Ok((rows.into_iter().map(|(m, _)| m).collect(), frames))
}

/// Zapíše obrázky citace s rámečky: první i do sloupce `media_id` (ten čtou starší verze),
/// všechny do `citation_image`. Smazané obrázky se vynechají.
fn write_images(
    conn: &Connection,
    citation: i64,
    images: &[i64],
    frames: &[ImageFrame],
) -> Result<(), StoreError> {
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
        let frame = frames
            .iter()
            .find(|f| f.media == *m)
            .and_then(|f| f.cleaned())
            .map(ImageFrame::to_column)
            .unwrap_or_default();
        conn.execute(
            "INSERT INTO citation_image (citation_id, media_id, position, frame)
             VALUES (?1, ?2, ?3, ?4)",
            params![citation, m, pos as i64, frame],
        )?;
    }
    Ok(())
}

/// Obsah zápisu, který sdílené citace mají společný.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct RecordContent {
    source: SourceId,
    page: String,
    url: String,
    note: String,
    images: Vec<i64>,
    frames: Vec<ImageFrame>,
}

impl RecordContent {
    fn of(c: &Citation) -> Self {
        Self {
            source: c.source,
            page: c.page.clone(),
            url: c.url.clone(),
            note: c.note.clone(),
            images: c.images.clone(),
            frames: c.frames.clone(),
        }
    }

    fn read(conn: &Connection, citation: i64) -> Result<Self, StoreError> {
        let (mut content, first) = conn.query_row(
            "SELECT source_id, page, url, note, media_id FROM citation WHERE id = ?1",
            [citation],
            |r| {
                Ok((
                    Self {
                        source: r.get(0)?,
                        page: r.get(1)?,
                        url: r.get(2)?,
                        note: r.get(3)?,
                        images: Vec::new(),
                        frames: Vec::new(),
                    },
                    r.get(4)?,
                ))
            },
        )?;
        (content.images, content.frames) = read_images(conn, citation, first)?;
        Ok(content)
    }

    fn write(&self, conn: &Connection, citation: i64) -> Result<(), StoreError> {
        conn.execute(
            "UPDATE citation SET source_id = ?2, page = ?3, url = ?4, note = ?5 WHERE id = ?1",
            params![citation, self.source, self.page, self.url, self.note],
        )?;
        write_images(conn, citation, &self.images, &self.frames)
    }
}

/// Místo pro zápisy, u kterých kniha zatím chybí. Citace pramen mít musí (i kvůli starším
/// verzím), proto je to pramen s příznakem; založí se s prvním takovým zápisem.
pub(crate) fn unsorted_source(conn: &Connection) -> Result<SourceId, StoreError> {
    let found: Option<SourceId> = conn
        .query_row(
            "SELECT id FROM source WHERE unsorted <> 0 ORDER BY id LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = found {
        return Ok(id);
    }
    conn.execute(
        &format!("INSERT INTO source (id, title, unsorted) VALUES ({NEW_SOURCE}, ?1, 1)"),
        [tr!("sources.unsorted_title")],
    )?;
    Ok(conn.last_insert_rowid())
}

pub(crate) fn is_unsorted(conn: &Connection, source: SourceId) -> Result<bool, StoreError> {
    Ok(conn
        .query_row(
            "SELECT unsorted <> 0 FROM source WHERE id = ?1",
            [source],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(false))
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

fn next_share(conn: &Connection) -> Result<i64, StoreError> {
    let share = conn.query_row(
        "SELECT coalesce(max(share_id), 0) + 1 FROM citation",
        [],
        |r| r.get(0),
    )?;
    main_event::forget(conn, share)?;
    Ok(share)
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
            let g = next_share(conn)?;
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
            None => match c.share {
                None if !c.link.is_empty() => Some(next_share(conn)?),
                share => share,
            },
        });
    }
    let mut before: std::collections::HashMap<i64, RecordContent> =
        std::collections::HashMap::new();
    {
        let old: Vec<(i64, i64)> = conn
            .prepare(&format!(
                "SELECT id, share_id FROM citation WHERE {column} = ?1{extra} AND share_id IS NOT NULL"
            ))?
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for (cid, g) in old {
            before.entry(g).or_insert(RecordContent::read(conn, cid)?);
        }
    }
    conn.execute(
        &format!("DELETE FROM citation WHERE {column} = ?1{extra}"),
        [id],
    )?;
    for (pos, (c, share)) in citations.iter().zip(joined).enumerate() {
        let source = match c.source {
            0 => unsorted_source(conn)?,
            s => s,
        };
        let exists: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM source WHERE id = ?1)",
            [source],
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
                source,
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
        write_images(conn, new_id, &c.images, &c.frames)?;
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
                    Some(other) => RecordContent::read(conn, other)?,
                    None => RecordContent::read(conn, new_id)?,
                },
            };
            let now = RecordContent::read(conn, new_id)?;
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
                    RecordContent::read(conn, other)?.write(conn, new_id)?;
                }
            } else if now != old {
                SHARE_DONE.with(|d| d.borrow_mut().insert(g));
                let others: Vec<i64> = conn
                    .prepare_cached("SELECT id FROM citation WHERE share_id = ?1 AND id <> ?2")?
                    .query_map(params![g, new_id], |r| r.get(0))?
                    .collect::<Result<_, _>>()?;
                for other in others {
                    now.write(conn, other)?;
                }
            }
            record::link(conn, new_id, g, &c.link)?;
            record::unlink(conn, g, &c.unlink)?;
            match c.main_at {
                Some(event) => main_event::set_main(conn, g, event)?,
                None if c.main => main_event::set_main_citation(conn, new_id)?,
                None => {}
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
        document: d.document.trim().to_string(),
    }
}

pub(crate) fn insert_source(conn: &Connection, d: &SourceData) -> Result<SourceId, StoreError> {
    let d = trimmed(d);
    conn.execute(
        &format!(
            "INSERT INTO source (id, title, author, repository, call_number, url, note,
            scope_kinds, scope_from, scope_to, scope_places, document, volume)
         VALUES ({NEW_SOURCE}, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)"
        ),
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
            d.scope.places_text(),
            d.document,
            d.scope.volume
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

/// Řádek citace: událost, osoba, strana, druh a datum události, id, poznámka, první
/// obrázek, sdílený zápis a odkaz.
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
    String,
);

/// Přepíše údaje pramene; vrací počet změněných řádků (0 = pramen není).
pub(crate) fn write_source(
    c: &Connection,
    id: SourceId,
    data: &SourceData,
) -> rusqlite::Result<usize> {
    let d = trimmed(data);
    c.execute(
        "UPDATE source SET title = ?2, author = ?3, repository = ?4, call_number = ?5,
                    url = ?6, note = ?7, scope_kinds = ?8, scope_from = ?9, scope_to = ?10,
                    scope_places = ?11, document = ?12, volume = ?13 WHERE id = ?1",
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
            d.scope.places_text(),
            d.document,
            d.scope.volume
        ],
    )
}

/// Údaje pramene po sloučení: prázdná políčka `kept` se doplní z `gone`, odlišná poznámka
/// a odkaz se připíšou do poznámky.
fn merged(kept: &SourceData, gone: &SourceData) -> SourceData {
    let mut d = kept.clone();
    let fill = |to: &mut String, from: &str| {
        if to.trim().is_empty() {
            *to = from.trim().to_string();
        }
    };
    fill(&mut d.author, &gone.author);
    fill(&mut d.repository, &gone.repository);
    fill(&mut d.call_number, &gone.call_number);
    fill(&mut d.url, &gone.url);
    fill(&mut d.scope.volume, &gone.scope.volume);
    if d.scope.kinds.is_empty() {
        d.scope.kinds = gone.scope.kinds.clone();
    }
    if d.scope.from.is_none() && d.scope.to.is_none() {
        (d.scope.from, d.scope.to) = (gone.scope.from, gone.scope.to);
    }
    if d.scope.places.is_empty() {
        d.scope.places = gone.scope.places.clone();
    }
    let link = if gone.url.trim() == d.url.trim() {
        ""
    } else {
        gone.url.trim()
    };
    for extra in [gone.note.trim(), link] {
        if !extra.is_empty() && !d.note.contains(extra) {
            let note = d.note.trim_end();
            d.note = if note.is_empty() {
                extra.to_string()
            } else {
                format!("{note}\n{extra}")
            };
        }
    }
    d
}

impl Store {
    /// Všechny prameny rodokmenu seřazené podle názvu.
    pub fn sources(&self) -> Result<Vec<SourceInfo>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.title, s.author, s.repository, s.call_number, s.url, s.note,
                    (SELECT count(*) FROM citation c WHERE c.source_id = s.id),
                    s.scope_kinds, s.scope_from, s.scope_to, s.scope_places,
                    (SELECT count(DISTINCT coalesce('s' || c.share_id, 'c' || c.id))
                     FROM citation c WHERE c.source_id = s.id),
                    s.unsorted <> 0, s.document, s.volume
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
                            r.get(15)?,
                        ),
                        document: r.get(14)?,
                    },
                    citations: r.get::<_, i64>(7)? as usize,
                    records: r.get::<_, i64>(12)? as usize,
                    inferred: SourceScope::default(),
                    last_page: String::new(),
                    unsorted: r.get(13)?,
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
            Some(e) => add_citation(c, "event_id", e, &citation).map(drop),
            None => add_citation(c, "person_id", person, &citation).map(drop),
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
        self.edit(&label, |c| {
            add_citation(c, "event_id", event, &citation).map(drop)
        })
    }

    /// Vloží vybraný nebo přetažený soubor (snímek matriky) do rodokmenu jako dokument;
    /// citace ho pak uvede v `images`. Vrátí číslo obrázku. Je-li stejný obrázek už
    /// v rodokmenu (u jiného zápisu nebo mezi fotkami), použije se ten.
    pub fn add_citation_image(
        &mut self,
        title: &str,
        file_type: &str,
        data: &[u8],
    ) -> Result<i64, StoreError> {
        self.insert_citation_image(title, file_type, data, true, false)
    }

    /// Totéž, ale obrázek se uloží jako JPG, když tím ušetří místo.
    pub fn add_shrunk_image(
        &mut self,
        title: &str,
        file_type: &str,
        data: &[u8],
    ) -> Result<i64, StoreError> {
        self.insert_citation_image(title, file_type, data, true, true)
    }

    /// Totéž pro obrázek ze schránky (výřez obrazovky). Bývá to PNG, které se uloží jako
    /// JPG, když tím ušetří místo (viz `media/shrink.rs`).
    pub fn add_pasted_image(
        &mut self,
        title: &str,
        file_type: &str,
        data: &[u8],
    ) -> Result<i64, StoreError> {
        self.insert_citation_image(title, file_type, data, false, true)
    }

    fn insert_citation_image(
        &mut self,
        title: &str,
        file_type: &str,
        data: &[u8],
        from_file: bool,
        shrink: bool,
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
            if let Some(id) = crate::media::same::find_data(c, data, None)? {
                if uploads::is_leftover(c, id)? {
                    c.execute(
                        "UPDATE media SET title = ?2 WHERE id = ?1",
                        params![id, title],
                    )?;
                }
                return Ok(id);
            }
            let jpeg = shrink.then(|| to_jpeg(data)).flatten();
            let (file_type, stored) = match &jpeg {
                Some(jpeg) => ("jpg", jpeg.as_slice()),
                None => (file_type.as_str(), data),
            };
            c.execute(
                &format!("INSERT INTO media (id, kind, title, year, comment, file_type, linked_path, data)
                 VALUES ({NEW_MEDIA}, 'document', ?1, '', '', ?2, NULL, ?3)"),
                params![title, file_type, stored],
            )?;
            let id = c.last_insert_rowid();
            if jpeg.is_some() {
                remember_original(c, id, data)?;
            }
            uploads::mark(c, id, from_file)?;
            Ok(id)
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
            let n = write_source(c, id, data)?;
            if n == 0 {
                return Err(StoreError::Invalid(tr!("sources.no_source")));
            }
            Ok(())
        })
    }

    /// Přejmenuje archiv u všech pramenů, které ho mají. Vrací jejich počet.
    pub fn rename_repository(&mut self, from: &str, to: &str) -> Result<usize, StoreError> {
        let (from, to) = (from.trim(), to.trim());
        if from.is_empty() || to.is_empty() || from == to {
            return Ok(0);
        }
        let label = tr!("history.repository_rename", name = from, to = to);
        self.edit(&label, |c| {
            Ok(c.execute(
                "UPDATE source SET repository = ?2 WHERE trim(repository) = ?1 AND unsorted = 0",
                [from, to],
            )?)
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

    /// Spojí pramen `other` do pramene `into`: citace přejdou, `other` zanikne. Co v `into`
    /// chybí, se doplní z `other` (viz `merged`).
    pub fn merge_sources(&mut self, into: SourceId, other: SourceId) -> Result<(), StoreError> {
        if into == other {
            return Ok(());
        }
        let sources = self.sources()?;
        let find = |id: SourceId| {
            sources
                .iter()
                .find(|s| s.id == id)
                .ok_or_else(|| StoreError::Invalid(tr!("sources.no_source")))
        };
        let (kept, gone) = (find(into)?, find(other)?);
        let label = tr!(
            "history.source_merge",
            name = gone.data.title,
            into = kept.data.title
        );
        let data = merged(&kept.data, &gone.data);
        self.edit(&label, |c| {
            c.execute(
                "UPDATE citation SET source_id = ?1 WHERE source_id = ?2",
                [into, other],
            )?;
            c.execute(
                "UPDATE source_search SET source_id = ?1 WHERE source_id = ?2",
                [into, other],
            )?;
            searches::dedupe_searches(c)?;
            if data != kept.data {
                write_source(c, into, &data)?;
            }
            c.execute("DELETE FROM source WHERE id = ?1", [other])?;
            Ok(())
        })
    }

    /// Kde všude je pramen citovaný.
    pub fn source_uses(&self, id: SourceId) -> Result<Vec<SourceUse>, StoreError> {
        let rows: Vec<UseRow> = {
            let mut stmt = self.conn.prepare(
                "SELECT c.event_id, c.person_id, c.page, e.kind, coalesce(e.date_text, ''),
                        c.id, c.note, c.media_id, c.share_id, c.url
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
                    r.get(9)?,
                ))
            })?
            .collect::<Result<_, _>>()?
        };
        let mut out = Vec::new();
        for (event, person, page, kind, date, cid, note, first, share, url) in rows {
            let (images, frames) = read_images(&self.conn, cid, first)?;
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
                url,
                images,
                frames,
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

/// Převzatý zápis: číslo v druhém rodokmenu, číslo tady a zda tu je nový.
type Copied = (i64, i64, bool);

/// Převádí prameny druhého rodokmenu do tohoto; stejný pramen (shodné údaje)
/// se nezakládá dvakrát.
pub(crate) struct SourceCopier<'a> {
    other: &'a Connection,
    map: std::collections::HashMap<SourceId, SourceId>,
    /// Zápis druhého rodokmenu → týž zápis tohoto podle čísla ze souboru GEDCOM.
    known: std::collections::HashMap<i64, i64>,
    /// Zápisy druhého rodokmenu, u kterých soubor GEDCOM uvádí hlavní událost.
    main: std::collections::HashSet<i64>,
    copied: Vec<Copied>,
}

/// Knihy načteného souboru GEDCOM, které podle čísla (`_UID`) už rodokmen `this` má.
pub(crate) fn known_sources(
    this: &Connection,
    other: &Connection,
) -> Result<std::collections::HashMap<SourceId, SourceId>, StoreError> {
    let mut known = crate::gedcom::uid::known(this, other, crate::gedcom::uid::UidKind::Source)?;
    let mut exists =
        this.prepare("SELECT EXISTS (SELECT 1 FROM source WHERE id = ?1 AND unsorted = 0)")?;
    let mut gone = Vec::new();
    for (theirs, ours) in &known {
        if !exists.query_row([ours], |r| r.get::<_, bool>(0))? {
            gone.push(*theirs);
        }
    }
    known.retain(|theirs, _| !gone.contains(theirs));
    Ok(known)
}

pub(crate) fn read_source(conn: &Connection, id: SourceId) -> Result<SourceData, StoreError> {
    Ok(conn.query_row(
        "SELECT title, author, repository, call_number, url, note,
                scope_kinds, scope_from, scope_to, scope_places, document, volume FROM source WHERE id = ?1",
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
                    r.get(11)?,
                ),
                document: r.get(10)?,
            })
        },
    )?)
}

/// Stejný pramen v rodokmenu: název, autor, archiv, signatura a svazek. Údaje, které `d` nemá,
/// nerozhodují, pokud je pramen toho názvu jen jeden.
fn find_source(conn: &Connection, d: &SourceData) -> Result<Option<SourceId>, StoreError> {
    let key = params![
        d.title,
        d.author,
        d.repository,
        d.call_number,
        d.scope.volume
    ];
    let exact: Option<SourceId> = conn
        .query_row(
            "SELECT id FROM source WHERE title = ?1 AND author = ?2 AND repository = ?3
               AND call_number = ?4 AND volume = ?5 ORDER BY id LIMIT 1",
            key,
            |r| r.get(0),
        )
        .optional()?;
    if exact.is_some() {
        return Ok(exact);
    }
    let close: Vec<SourceId> = conn
        .prepare_cached(
            "SELECT id FROM source WHERE title = ?1 AND unsorted = 0
               AND (?2 = '' OR author = ?2) AND (?3 = '' OR repository = ?3)
               AND (?4 = '' OR call_number = ?4) AND (?5 = '' OR volume = ?5) LIMIT 2",
        )?
        .query_map(key, |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(match close[..] {
        [one] => Some(one),
        _ => None,
    })
}

/// Zápisy, které jsou v obou rodokmenech (stejný pramen i strana) u `target` a `origin`, ale
/// liší se v přepisu nebo odkazu: číslo citace, pramen, a dvojice hodnot (náš, druhý).
pub(crate) struct CitationDifference {
    pub(crate) citation: i64,
    pub(crate) source: String,
    pub(crate) note: Option<(String, String)>,
    pub(crate) url: Option<(String, String)>,
    /// Jinak umístěný rámeček na témž obrázku (náš, druhý; oba s číslem našeho obrázku).
    pub(crate) frames: Vec<(ImageFrame, ImageFrame)>,
}

pub(crate) fn citation_differences(
    conn: &Connection,
    sources: &SourceCopier<'_>,
    column: &str,
    target: i64,
    origin: i64,
) -> Result<Vec<CitationDifference>, StoreError> {
    let theirs = read_citations(sources.other, column, origin)?;
    if theirs.is_empty() {
        return Ok(Vec::new());
    }
    let ours = read_citations(conn, column, target)?;
    let mut out = Vec::new();
    for c in theirs {
        let Some(source) = sources.find(conn, c.source)? else {
            continue;
        };
        let Some(own) = ours.iter().find(|o| o.source == source && o.page == c.page) else {
            continue;
        };
        let differ = |a: &str, b: &str| {
            let (x, y) = (a.trim(), b.trim());
            (!x.is_empty() && !y.is_empty() && x != y).then(|| (x.to_string(), y.to_string()))
        };
        let (note, url) = (differ(&own.note, &c.note), differ(&own.url, &c.url));
        let frames = frame_differences(conn, own, sources.other, &c)?;
        let any = note.is_some() || url.is_some() || !frames.is_empty();
        if let (Some(citation), true) = (own.id, any) {
            out.push(CitationDifference {
                citation,
                source: read_source(conn, source)?.title,
                note,
                url,
                frames,
            });
        }
    }
    Ok(out)
}

fn frame_differences(
    conn: &Connection,
    own: &Citation,
    other: &Connection,
    theirs: &Citation,
) -> Result<Vec<(ImageFrame, ImageFrame)>, StoreError> {
    let mut out = Vec::new();
    for new in &theirs.frames {
        for old in &own.frames {
            if !crate::media::merge::same_media(conn, old.media, other, new.media)? {
                continue;
            }
            let new = ImageFrame {
                media: old.media,
                ..*new
            };
            // v GEDCOM jsou celé body obrázku, takže se týž rámeček může lišit zaokrouhlením
            let same = *old == new
                || frame::image_size(conn, old.media)?
                    .is_some_and(|size| old.to_pixels(size) == new.to_pixels(size));
            if !same {
                out.push((*old, new));
            }
            break;
        }
    }
    Ok(out)
}

/// Posune rámeček na obrázku zápisu, i u ostatních událostí, které zápis sdílejí.
pub(crate) fn replace_frame(
    conn: &Connection,
    citation: i64,
    frame: ImageFrame,
) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE citation_image SET frame = ?3 WHERE media_id = ?2 AND citation_id IN (
            SELECT id FROM citation
            WHERE id = ?1 OR share_id = (SELECT share_id FROM citation WHERE id = ?1))",
        params![citation, frame.media, frame.to_column()],
    )?;
    Ok(())
}

/// Přepíše u zápisu `citation` přepis nebo odkaz, i u ostatních událostí, které zápis sdílejí.
pub(crate) fn replace_record_text(
    conn: &Connection,
    citation: i64,
    note: Option<&str>,
    url: Option<&str>,
) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE citation SET note = coalesce(?2, note), url = coalesce(?3, url)
         WHERE id = ?1 OR share_id = (SELECT share_id FROM citation WHERE id = ?1)",
        params![citation, note, url],
    )?;
    Ok(())
}

impl<'a> SourceCopier<'a> {
    pub(crate) fn new(this: &Connection, other: &'a Connection) -> Result<Self, StoreError> {
        Ok(Self {
            other,
            map: known_sources(this, other)?,
            known: record::known(this, other)?,
            main: crate::gedcom::uid::main_records(other)?,
            copied: Vec::new(),
        })
    }

    /// Číslo pramene `id` druhého rodokmenu v tomto rodokmenu.
    pub(crate) fn copy(&mut self, conn: &Connection, id: SourceId) -> Result<SourceId, StoreError> {
        if let Some(&t) = self.map.get(&id) {
            return Ok(t);
        }
        if is_unsorted(self.other, id)? {
            let t = unsorted_source(conn)?;
            self.map.insert(id, t);
            return Ok(t);
        }
        let d = read_source(self.other, id)?;
        let t = match find_source(conn, &d)? {
            Some(t) => t,
            None => insert_source(conn, &d)?,
        };
        self.map.insert(id, t);
        Ok(t)
    }

    /// Přidá k údaji zápis druhého rodokmenu (pramen a obrázky už mají čísla tohoto).
    fn add_record(
        &mut self,
        conn: &Connection,
        column: &str,
        target: i64,
        mut c: Citation,
    ) -> Result<(), StoreError> {
        let Some(origin) = c.id else {
            return Ok(());
        };
        // odkaz na zápis, který už tu je, stranu uvádět nemusí
        if c.page.is_empty()
            && let Some(&own) = self.known.get(&origin)
        {
            let own = RecordContent::read(conn, own)?;
            if own.source == c.source {
                c.page = own.page;
            }
        }
        let (id, new) = add_citation(conn, column, target, &c)?;
        self.copied.push((origin, id, new));
        Ok(())
    }

    /// Zápisy, které jsou v druhém rodokmenu jedním zápisem u víc údajů nebo podle čísla
    /// patří k zápisu tohoto rodokmenu, budou jedním i tady.
    pub(crate) fn join_records(&self, conn: &Connection) -> Result<(), StoreError> {
        let mut groups: std::collections::BTreeMap<(bool, i64), Vec<Copied>> =
            std::collections::BTreeMap::new();
        for &copy in &self.copied {
            let share: Option<i64> = self.other.query_row(
                "SELECT share_id FROM citation WHERE id = ?1",
                [copy.0],
                |r| r.get(0),
            )?;
            let key = share.map_or((false, copy.0), |s| (true, s));
            groups.entry(key).or_default().push(copy);
        }
        for ((shared, key), group) in groups {
            let share = shared.then_some(key);
            let anchor = group.iter().find_map(|c| self.known.get(&c.0)).copied();
            let (new, own): (Vec<_>, Vec<_>) = group.iter().partition(|c| c.2);
            let ids = |list: Vec<&Copied>| list.iter().map(|c| c.1).collect::<Vec<_>>();
            let first = own.is_empty() && anchor.is_none();
            record::join(conn, &ids(own), &ids(new), anchor)?;
            // zápis, který tu je celý nový, si hlavní událost přinese; u známého ji změní jen
            // soubor GEDCOM, který ji uvádí
            let marked = group.iter().map(|c| c.0).find(|id| self.main.contains(id));
            let main = match share {
                Some(share) if first && marked.is_none() => main_event::main_of(self.other, share)?,
                _ => marked,
            };
            if let Some(c) = group.iter().find(|c| Some(c.0) == main) {
                main_event::set_main_citation(conn, c.1)?;
            }
        }
        Ok(())
    }

    /// Druhý rodokmen, ze kterého se prameny přebírají.
    pub(crate) fn other(&self) -> &'a Connection {
        self.other
    }

    /// Pramen tohoto rodokmenu stejný jako pramen `id` druhého; nic nezakládá.
    /// Zápisy bez knihy stejné nejsou, i když jsou pod společným pramenem.
    pub(crate) fn find(
        &self,
        conn: &Connection,
        id: SourceId,
    ) -> Result<Option<SourceId>, StoreError> {
        if let Some(&t) = self.map.get(&id) {
            return Ok(Some(t));
        }
        if is_unsorted(self.other, id)? {
            return Ok(None);
        }
        find_source(conn, &read_source(self.other, id)?)
    }

    /// Převezme i prameny, které druhý rodokmen nikde necituje.
    pub(crate) fn copy_unused(&mut self, conn: &Connection) -> Result<(), StoreError> {
        let ids: Vec<SourceId> = self
            .other
            .prepare("SELECT id FROM source WHERE unsorted = 0 ORDER BY id")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        for id in ids {
            self.copy(conn, id)?;
        }
        Ok(())
    }
}

/// Přidá citaci, pokud stejná (pramen a strana) u cíle ještě není; u stejné citace
/// jen doplní obrázky, které ještě nemá. Zápisy bez knihy pramen a strana nerozliší,
/// stejné jsou jen s týmž textem a odkazem. Vrátí číslo citace a zda je nová.
pub(crate) fn add_citation(
    conn: &Connection,
    column: &str,
    id: i64,
    c: &Citation,
) -> Result<(i64, bool), StoreError> {
    let extra = if column == "person_id" {
        " AND event_id IS NULL"
    } else {
        ""
    };
    let source = match c.source {
        0 => unsorted_source(conn)?,
        s => s,
    };
    let present: Option<i64> = conn
        .query_row(
            &format!(
                "SELECT id FROM citation WHERE {column} = ?1{extra}
                   AND source_id = ?2 AND page = ?3
                   AND (?4 = 0 OR (note = ?5 AND url = ?6)) ORDER BY id LIMIT 1"
            ),
            params![
                id,
                source,
                c.page,
                is_unsorted(conn, source)?,
                c.note,
                c.url
            ],
            |r| r.get(0),
        )
        .optional()?;
    match present {
        Some(cid) => {
            let mut content = RecordContent::read(conn, cid)?;
            let before = content.clone();
            // odkaz a přepis se jen doplní; rozdílné volí uživatel při spojení
            if content.url.trim().is_empty() {
                content.url = c.url.clone();
            }
            if content.note.trim().is_empty() {
                content.note = c.note.clone();
            }
            for m in &c.images {
                if !content.images.contains(m) {
                    content.images.push(*m);
                }
            }
            for f in &c.frames {
                if !content.frames.iter().any(|x| x.media == f.media) {
                    content.frames.push(*f);
                }
            }
            if content != before {
                for x in record::same_record(conn, cid)? {
                    content.write(conn, x)?;
                }
            }
            Ok((cid, false))
        }
        None => {
            conn.execute(
                &format!(
                    "INSERT INTO citation (source_id, {column}, position, page, url, note)
                     VALUES (?1, ?2, (SELECT coalesce(max(position) + 1, 0) FROM citation WHERE {column} = ?2{extra}), ?3, ?4, ?5)"
                ),
                params![source, id, c.page, c.url, c.note],
            )?;
            let cid = conn.last_insert_rowid();
            write_images(conn, cid, &c.images, &c.frames)?;
            Ok((cid, true))
        }
    }
}

/// Obrázky citace z druhého rodokmenu jsou v tomto pod jinými čísly.
fn map_images(c: &mut Citation, media: &mut MediaMap<'_>) -> Result<(), StoreError> {
    let mut frames = Vec::new();
    let mut images = Vec::new();
    for m in &c.images {
        if let Some(new) = media(*m)? {
            images.push(new);
            frames.extend(
                c.frames
                    .iter()
                    .filter(|f| f.media == *m)
                    .map(|f| ImageFrame { media: new, ..*f }),
            );
        }
    }
    c.images = images;
    c.frames = frames;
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
        map_images(&mut c, media)?;
        sources.add_record(conn, "event_id", target, c)?;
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
                 WHERE event_id = ?1 AND value = ?3 AND person_id IS NULL
                   AND (kind = ?2 OR (?2 IN ('witness', 'witnesses') AND kind IN ('witness', 'witnesses')))",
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
        map_images(&mut c, media)?;
        sources.add_record(conn, "person_id", target, c)?;
    }
    Ok(())
}
