//! Fotky, dokumenty, soubory a portréty.
//!
//! Soubor je buď uložený přímo v rodokmenu (sloupec `data`), nebo jen odkazovaný
//! cestou na disku (`linked_path`). Jedno médium může mít víc osob (`media_link`),
//! portrét osoby je odkaz `person.portrait_media_id`. Všechny úpravy jdou přes
//! [`Store::edit`], takže je lze vrátit (Zpět/Znovu) a jsou v historii změn.

pub mod crop_only;
pub mod face_detect;
pub mod faces;
pub mod focus;
pub mod merge;
pub(crate) mod merge_ids;
pub mod merge_images;
mod merge_match;
mod merge_notes;
pub(crate) mod merge_verified;
pub mod paths;
pub mod place;
pub mod print;
pub mod same;
pub mod shrink;

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::card::{MediaId, PersonRef};
use crate::model::PersonId;
use crate::numbers::NEW_MEDIA;
use crate::store::{Store, StoreError};

/// Největší soubor, který jde vložit do rodokmenu (větší jen odkazem).
pub const MAX_EMBEDDED_SIZE: u64 = 512 * 1024 * 1024;

/// Médium se vším, co o něm potřebuje zobrazit seznam nebo detail.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaItem {
    pub id: MediaId,
    /// `photo`, `document`, `file` nebo `portrait`.
    pub kind: String,
    pub title: String,
    pub year: String,
    pub comment: String,
    /// Přípona souboru malými písmeny (`jpg`, `pdf` …).
    pub file_type: String,
    /// Cesta k odkazovanému souboru (u souborů, které nejsou uložené v rodokmenu).
    pub linked_path: Option<String>,
    /// Soubor je uložený přímo v rodokmenu.
    pub embedded: bool,
    /// Velikost v bajtech (u odkazovaného souboru jen, pokud existuje).
    pub size: Option<u64>,
    /// Odkazovaný soubor na disku chybí.
    pub missing: bool,
    /// Kolik osob má médium přiřazené (bez portrétů).
    pub persons: i64,
    /// Kolika osobám slouží jako portrét.
    pub portraits: i64,
    /// Kolik zápisů u pramenů ho má jako snímek.
    #[serde(default)]
    pub citations: i64,
}

/// Nový soubor k vložení.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NewMedia {
    pub path: String,
    /// `photo`, `document` nebo `file`; prázdné = podle přípony.
    #[serde(default)]
    pub kind: String,
    /// Prázdný název = název souboru bez přípony.
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub year: String,
    #[serde(default)]
    pub comment: String,
    /// Jen odkaz na soubor na disku (jinak se soubor uloží do rodokmenu).
    #[serde(default)]
    pub link: bool,
    /// Uložit úsporněji jako JPG, když to jde (viz `shrink.rs`). Soubor na disku se nemění.
    #[serde(default)]
    pub shrink: bool,
    /// Velkou rodinnou fotku uložit zmenšenou (viz `shrink::fit_photo`). Dokumentů se netýká,
    /// ty musí zůstat čitelné.
    #[serde(default)]
    pub fit: bool,
}

/// Popisné údaje média z formuláře.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MediaEdit {
    pub kind: String,
    pub title: String,
    pub year: String,
    pub comment: String,
}

/// Změna portrétu z formuláře osoby. Chybí-li, portrét zůstává.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortraitChange {
    /// Osoba nebude mít portrét.
    Remove,
    /// Portrétem bude už vložené médium (např. fotka osoby).
    Media(MediaId),
    /// Portrétem bude nový soubor z disku.
    File {
        path: String,
        link: bool,
        /// Uložit úsporněji jako JPG (viz `NewMedia::shrink`).
        #[serde(default)]
        shrink: bool,
    },
    /// Portrétem bude nový obrázek (výřez z fotky, JPG nebo PNG v base64) uložený v rodokmenu.
    Image { data: String, title: String },
}

/// Návrh hromadné opravy cest po přepojení jednoho souboru.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathFix {
    /// Část cesty, která se nahradí …
    pub from: String,
    /// … touto.
    pub to: String,
    /// Kolik dalších chybějících souborů by se tím našlo.
    pub found: usize,
}

const IMAGE_TYPES: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "bmp", "webp", "tif", "tiff", "heic", "avif", "svg",
];

/// Je přípona obrázek, který jde zobrazit?
pub fn is_image(file_type: &str) -> bool {
    IMAGE_TYPES.contains(&file_type.to_ascii_lowercase().as_str())
}

/// Přípona souboru malými písmeny.
pub fn extension(path: &str) -> String {
    let name = paths::file_name(path);
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => ext.to_ascii_lowercase(),
        _ => String::new(),
    }
}

fn stem(path: &str) -> String {
    let name = paths::file_name(path);
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_string(),
        _ => name.to_string(),
    }
}

/// Druh média v 2. pádě pro popis kroku v historii.
fn kind_genitive(kind: &str) -> String {
    match kind {
        "photo" => tr!("media.of_photo"),
        "document" => tr!("media.of_document"),
        "portrait" => tr!("media.of_portrait"),
        _ => tr!("media.of_file"),
    }
}

fn err(msg: impl Into<String>) -> StoreError {
    StoreError::Invalid(msg.into())
}

fn quoted(title: &str) -> String {
    if title.trim().is_empty() {
        String::new()
    } else {
        tr!("common.quoted", text = title.trim())
    }
}

fn normalized_kind(kind: &str, file_type: &str) -> String {
    match kind {
        "photo" | "document" | "file" | "portrait" => kind.to_string(),
        _ if is_image(file_type) => "photo".into(),
        _ => "file".into(),
    }
}

const ITEM_SQL: &str =
    "SELECT m.id, m.kind, m.title, m.year, m.comment, m.file_type, m.linked_path,
        m.data IS NOT NULL, length(m.data),
        (SELECT count(*) FROM media_link l WHERE l.media_id = m.id),
        (SELECT count(*) FROM person p WHERE p.portrait_media_id = m.id),
        (SELECT count(*) FROM (
            SELECT citation_id FROM citation_image WHERE media_id = m.id
            UNION SELECT id FROM citation WHERE media_id = m.id))
     FROM media m";

fn item_from_row(r: &rusqlite::Row) -> rusqlite::Result<MediaItem> {
    let linked_path: Option<String> = r.get(6)?;
    let embedded: bool = r.get(7)?;
    let mut size = r.get::<_, Option<i64>>(8)?.map(|s| s as u64);
    let mut missing = false;
    if !embedded {
        match linked_path
            .as_deref()
            .and_then(|p| std::fs::metadata(p).ok())
        {
            Some(m) => size = Some(m.len()),
            None => missing = true,
        }
    }
    let file_type: String = r.get(5)?;
    let file_type = if file_type.is_empty() {
        linked_path.as_deref().map(extension).unwrap_or_default()
    } else {
        file_type.to_ascii_lowercase()
    };
    Ok(MediaItem {
        id: r.get(0)?,
        kind: r.get(1)?,
        title: r.get(2)?,
        year: r.get(3)?,
        comment: r.get(4)?,
        file_type,
        linked_path,
        embedded,
        size,
        missing,
        persons: r.get(9)?,
        portraits: r.get(10)?,
        citations: r.get(11)?,
    })
}

/// Načte soubor z disku pro uložení do rodokmenu.
fn read_file(path: &str) -> Result<Vec<u8>, StoreError> {
    let meta = std::fs::metadata(path)
        .map_err(|e| err(tr!("media.cannot_read", path = path, error = e)))?;
    if !meta.is_file() {
        return Err(err(tr!("media.not_file", path = path)));
    }
    if meta.len() > MAX_EMBEDDED_SIZE {
        return Err(err(tr!("media.too_big", name = paths::file_name(path))));
    }
    std::fs::read(path).map_err(|e| err(tr!("media.cannot_read", path = path, error = e)))
}

/// Vloží nové médium (bez přiřazení osobě) a vrátí jeho id. Je-li stejný soubor už
/// v rodokmenu, použije se ten (i s názvem a popisem); přednost má médium osoby `person`.
fn insert_media(
    conn: &Connection,
    m: &NewMedia,
    person: Option<PersonId>,
) -> Result<MediaId, StoreError> {
    let path = m.path.trim();
    if path.is_empty() {
        return Err(err(tr!("media.no_path")));
    }
    let mut file_type = extension(path);
    let kind = normalized_kind(&m.kind, &file_type);
    let title = if m.title.trim().is_empty() {
        stem(path)
    } else {
        m.title.trim().to_string()
    };
    let mut original = None;
    let (linked, data) = if m.link {
        if !Path::new(path).exists() {
            return Err(err(format!("Soubor {path} neexistuje.")));
        }
        if let Some(id) = same::find_file(conn, path, true, person)? {
            return Ok(id);
        }
        (Some(path.to_string()), None)
    } else {
        let data = read_file(path)?;
        if let Some(id) = same::find_data(conn, &data, person)? {
            return Ok(id);
        }
        let fit = m.fit && kind == "photo";
        let smaller = fit.then(|| shrink::fit_photo(&data)).flatten();
        match smaller.or_else(|| m.shrink.then(|| shrink::to_jpeg(&data)).flatten()) {
            Some(jpeg) => {
                file_type = "jpg".into();
                original = Some(data);
                (None, Some(jpeg))
            }
            None => (None, Some(data)),
        }
    };
    conn.execute(
        &format!(
            "INSERT INTO media (id, kind, title, year, comment, file_type, linked_path, data)
         VALUES ({NEW_MEDIA}, ?1, ?2, ?3, ?4, ?5, ?6, ?7)"
        ),
        params![
            kind,
            title,
            m.year.trim(),
            m.comment.trim_end(),
            file_type,
            linked,
            data
        ],
    )?;
    let id = conn.last_insert_rowid();
    if let Some(original) = original {
        shrink::remember_original(conn, id, &original)?;
    }
    Ok(id)
}

fn check_person(conn: &Connection, id: PersonId) -> Result<(), StoreError> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM person WHERE id = ?1)",
        [id],
        |r| r.get(0),
    )?;
    if exists {
        Ok(())
    } else {
        Err(err("Osoba neexistuje."))
    }
}

/// Přiřadí médium osobě na konec jejího seznamu (pokud ho ještě nemá).
pub(crate) fn link(conn: &Connection, media: MediaId, person: PersonId) -> Result<(), StoreError> {
    check_person(conn, person)?;
    conn.execute(
        "INSERT OR IGNORE INTO media_link (media_id, person_id, position)
         VALUES (?1, ?2, (SELECT coalesce(max(position) + 1, 0) FROM media_link WHERE person_id = ?2))",
        params![media, person],
    )?;
    // Fotka přiřazená osobě už není jen portrét.
    conn.execute(
        "UPDATE media SET kind = 'photo' WHERE id = ?1 AND kind = 'portrait'",
        [media],
    )?;
    Ok(())
}

/// Smaže samostatný portrét, který už nikdo nepoužívá.
fn prune_portrait(conn: &Connection, media: Option<MediaId>) -> Result<(), StoreError> {
    if let Some(id) = media {
        conn.execute(
            "DELETE FROM media WHERE id = ?1 AND kind = 'portrait'
               AND NOT EXISTS (SELECT 1 FROM media_link WHERE media_id = ?1)
               AND NOT EXISTS (SELECT 1 FROM person WHERE portrait_media_id = ?1)
               AND NOT EXISTS (SELECT 1 FROM citation_image WHERE media_id = ?1)
               AND NOT EXISTS (SELECT 1 FROM citation WHERE media_id = ?1)",
            [id],
        )?;
    }
    Ok(())
}

/// Provede změnu portrétu (součást úpravy osoby).
pub(crate) fn apply_portrait(
    conn: &Connection,
    person: PersonId,
    change: &PortraitChange,
) -> Result<(), StoreError> {
    let old: Option<MediaId> = conn
        .query_row(
            "SELECT portrait_media_id FROM person WHERE id = ?1",
            [person],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let new = match change {
        PortraitChange::Remove => None,
        PortraitChange::Media(id) => {
            let exists: bool = conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM media WHERE id = ?1)",
                [id],
                |r| r.get(0),
            )?;
            if !exists {
                return Err(err(tr!("media.photo_gone")));
            }
            Some(*id)
        }
        PortraitChange::File { path, link, shrink } => {
            let file_type = extension(path);
            if !is_image(&file_type) {
                return Err(err(tr!("media.portrait_image")));
            }
            Some(insert_media(
                conn,
                &NewMedia {
                    path: path.clone(),
                    kind: "portrait".into(),
                    title: String::new(),
                    link: *link,
                    shrink: *shrink,
                    ..Default::default()
                },
                Some(person),
            )?)
        }
        PortraitChange::Image { data, title } => {
            let bytes = crate::questionnaire::answers::base64_decode(data).unwrap_or_default();
            let file_type = if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
                "jpg"
            } else if bytes.starts_with(b"\x89PNG") {
                "png"
            } else {
                return Err(err(tr!("media.portrait_image")));
            };
            conn.execute(
                &format!("INSERT INTO media (id, kind, title, year, comment, file_type, linked_path, data)
                 VALUES ({NEW_MEDIA}, 'portrait', ?1, '', '', ?2, NULL, ?3)"),
                params![title.trim(), file_type, bytes],
            )?;
            Some(conn.last_insert_rowid())
        }
    };
    if new == old {
        return Ok(());
    }
    conn.execute(
        "UPDATE person SET portrait_media_id = ?2 WHERE id = ?1",
        params![person, new],
    )?;
    prune_portrait(conn, old)
}

impl Store {
    pub(crate) fn media_label(&self, id: MediaId) -> Result<(String, String), StoreError> {
        let row: Option<(String, String)> = self
            .conn
            .query_row("SELECT kind, title FROM media WHERE id = ?1", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        let (kind, title) = row.ok_or_else(|| err(tr!("media.gone")))?;
        Ok((kind_genitive(&kind), quoted(&title)))
    }

    pub(crate) fn person_label(&self, id: PersonId) -> String {
        self.person_ref(id)
            .ok()
            .flatten()
            .map(|p| p.name)
            .unwrap_or_default()
    }

    /// Jedno médium.
    pub fn media_item(&self, id: MediaId) -> Result<Option<MediaItem>, StoreError> {
        Ok(self
            .conn
            .query_row(&format!("{ITEM_SQL} WHERE m.id = ?1"), [id], item_from_row)
            .optional()?)
    }

    /// Média osoby v jejím pořadí (bez portrétu).
    pub fn person_media(&self, person: PersonId) -> Result<Vec<MediaItem>, StoreError> {
        let mut stmt = self.conn.prepare(&format!(
            "{ITEM_SQL} JOIN media_link ml ON ml.media_id = m.id
             WHERE ml.person_id = ?1 ORDER BY ml.position, m.id"
        ))?;
        let items = stmt
            .query_map([person], item_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(items)
    }

    /// Všechna média rodokmenu (i samostatné portréty), seřazená podle názvu.
    pub fn all_media(&self) -> Result<Vec<MediaItem>, StoreError> {
        let mut stmt = self.conn.prepare(&format!(
            "{ITEM_SQL} ORDER BY m.title = '', m.title COLLATE NOCASE, m.id"
        ))?;
        let items = stmt
            .query_map([], item_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(items)
    }

    /// Osoby, kterým je médium přiřazené, a osoby, které ho mají jako portrét.
    pub fn media_people(
        &self,
        id: MediaId,
    ) -> Result<(Vec<PersonRef>, Vec<PersonRef>), StoreError> {
        let ids = |sql: &str| -> Result<Vec<PersonId>, StoreError> {
            let mut stmt = self.conn.prepare(sql)?;
            let ids = stmt
                .query_map([id], |r| r.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(ids)
        };
        let mut linked = self.refs(ids("SELECT person_id FROM media_link WHERE media_id = ?1")?)?;
        let mut portraits =
            self.refs(ids("SELECT id FROM person WHERE portrait_media_id = ?1")?)?;
        let by_name =
            |a: &PersonRef, b: &PersonRef| a.name.to_lowercase().cmp(&b.name.to_lowercase());
        linked.sort_by(by_name);
        portraits.sort_by(by_name);
        Ok((linked, portraits))
    }

    /// Vloží soubory z disku a přiřadí je osobě (nebo jen do rodokmenu). Soubor, který už
    /// v rodokmenu je, se podruhé neuloží a použije se ten dosavadní.
    pub fn add_media(
        &mut self,
        person: Option<PersonId>,
        files: &[NewMedia],
    ) -> Result<Vec<MediaId>, StoreError> {
        let what = match files {
            [] => return Ok(Vec::new()),
            [one] => {
                let ft = extension(&one.path);
                let title = if one.title.trim().is_empty() {
                    stem(&one.path)
                } else {
                    one.title.clone()
                };
                tr!(
                    "history.media_insert",
                    what = format!(
                        "{}{}",
                        kind_genitive(&normalized_kind(&one.kind, &ft)),
                        quoted(&title)
                    )
                )
            }
            many => trn!("history.media_insert_n", many.len()),
        };
        let label = match person {
            Some(p) => tr!(
                "history.to_person",
                step = what,
                name = self.person_label(p)
            ),
            None => what,
        };
        self.edit(label.trim(), |c| {
            let mut ids = Vec::new();
            for f in files {
                let id = insert_media(c, f, person)?;
                // vložený i mimo pramen: už se sám neuklízí
                crate::sources::uploads::unmark(c, id)?;
                if let Some(p) = person {
                    link(c, id, p)?;
                }
                ids.push(id);
            }
            Ok(ids)
        })
    }

    /// Změní název, rok, komentář nebo druh média.
    pub fn update_media(&mut self, id: MediaId, data: &MediaEdit) -> Result<(), StoreError> {
        let (old_kind, _) = self.media_label(id)?;
        let kind = match data.kind.as_str() {
            "photo" | "document" | "file" | "portrait" => kind_genitive(&data.kind),
            _ => old_kind,
        };
        let label = tr!(
            "history.media_edit",
            what = format!("{kind}{}", quoted(&data.title))
        );
        self.edit(&label, |c| {
            let file_type: String = c.query_row(
                "SELECT CASE WHEN file_type = '' THEN coalesce(linked_path, '') ELSE file_type END FROM media WHERE id = ?1",
                [id],
                |r| r.get(0),
            )?;
            let kind = normalized_kind(&data.kind, &extension(&format!("x.{file_type}")));
            c.execute(
                "UPDATE media SET kind = ?2, title = ?3, year = ?4, comment = ?5 WHERE id = ?1",
                params![
                    id,
                    kind,
                    data.title.trim(),
                    data.year.trim(),
                    data.comment.trim_end()
                ],
            )?;
            Ok(())
        })
    }

    /// Přiřadí už vložená média dalším osobám.
    pub fn assign_media(
        &mut self,
        media: &[MediaId],
        persons: &[PersonId],
    ) -> Result<(), StoreError> {
        let label = match (media, persons) {
            ([m], [p]) => {
                let (kind, title) = self.media_label(*m)?;
                tr!(
                    "history.media_assign",
                    what = format!("{kind}{title}"),
                    name = self.person_label(*p)
                )
            }
            (_, [p]) => trn!(
                "history.media_assign_n",
                media.len(),
                name = self.person_label(*p)
            ),
            ([m], _) => {
                let (kind, title) = self.media_label(*m)?;
                trn!(
                    "history.media_assign_persons",
                    persons.len(),
                    what = format!("{kind}{title}")
                )
            }
            _ => tr!("history.media_assign_many"),
        };
        self.edit(&label, |c| {
            for &m in media {
                for &p in persons {
                    link(c, m, p)?;
                }
            }
            Ok(())
        })
    }

    /// Změní portrét osoby (z karty osoby, bez ukládání ostatních údajů); jde vrátit Zpět.
    pub fn set_portrait(
        &mut self,
        person: PersonId,
        change: &PortraitChange,
    ) -> Result<(), StoreError> {
        let label = tr!("history.portrait", name = self.person_label(person));
        self.edit(&label, |c| apply_portrait(c, person, change))
    }

    /// Odebere médium osobě; v rodokmenu zůstane (i když ho už nikdo nemá).
    pub fn unassign_media(&mut self, media: MediaId, person: PersonId) -> Result<(), StoreError> {
        let (kind, title) = self.media_label(media)?;
        let label = tr!(
            "history.media_unassign",
            what = format!("{kind}{title}"),
            name = self.person_label(person)
        );
        self.edit(&label, |c| {
            c.execute(
                "DELETE FROM media_link WHERE media_id = ?1 AND person_id = ?2",
                params![media, person],
            )?;
            Ok(())
        })
    }

    /// Smaže médium z rodokmenu úplně (všem osobám, i jako portrét).
    pub fn delete_media(&mut self, ids: &[MediaId]) -> Result<(), StoreError> {
        let label = match ids {
            [] => return Ok(()),
            [one] => {
                let (kind, title) = self.media_label(*one)?;
                tr!("history.media_delete", what = format!("{kind}{title}"))
            }
            many => trn!("history.media_delete_n", many.len()),
        };
        self.edit(&label, |c| {
            for id in ids {
                c.execute("DELETE FROM media WHERE id = ?1", [id])?;
            }
            Ok(())
        })
    }

    /// Nové pořadí médií osoby (média, která v seznamu chybí, zůstanou na konci).
    pub fn reorder_media(&mut self, person: PersonId, order: &[MediaId]) -> Result<(), StoreError> {
        let label = tr!("history.media_reorder", name = self.person_label(person));
        self.edit(&label, |c| {
            let current: Vec<MediaId> = c
                .prepare("SELECT media_id FROM media_link WHERE person_id = ?1 ORDER BY position, media_id")?
                .query_map([person], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            let mut ordered: Vec<MediaId> = order
                .iter()
                .copied()
                .filter(|m| current.contains(m))
                .collect();
            ordered.extend(current.iter().filter(|m| !order.contains(m)));
            for (pos, m) in ordered.iter().enumerate() {
                c.execute(
                    "UPDATE media_link SET position = ?3 WHERE media_id = ?1 AND person_id = ?2",
                    params![m, person, pos as i64],
                )?;
            }
            Ok(())
        })
    }

    /// Přepojí odkazovaný soubor na novou cestu.
    pub fn relink_media(&mut self, id: MediaId, path: &str) -> Result<(), StoreError> {
        let (kind, title) = self.media_label(id)?;
        let label = tr!("history.media_relink", what = format!("{kind}{title}"));
        self.edit(&label, |c| {
            let n = c.execute(
                "UPDATE media SET linked_path = ?2, file_type = ?3 WHERE id = ?1 AND data IS NULL",
                params![id, path.trim(), extension(path)],
            )?;
            if n == 0 {
                return Err(err(tr!("media.embedded_no_path")));
            }
            Ok(())
        })
    }

    /// Uloží odkazovaný soubor přímo do rodokmenu (pak už na disku nemusí být).
    pub fn embed_media(&mut self, ids: &[MediaId]) -> Result<usize, StoreError> {
        let label = match ids {
            [] => return Ok(0),
            [one] => {
                let (kind, title) = self.media_label(*one)?;
                tr!("history.media_embed", what = format!("{kind}{title}"))
            }
            many => trn!("history.media_embed_n", many.len()),
        };
        self.edit(&label, |c| {
            let mut done = 0;
            for &id in ids {
                let path: Option<String> = c
                    .query_row(
                        "SELECT linked_path FROM media WHERE id = ?1 AND data IS NULL",
                        [id],
                        |r| r.get(0),
                    )
                    .optional()?
                    .flatten();
                let Some(path) = path else { continue };
                let data = read_file(&path)?;
                c.execute(
                    "UPDATE media SET data = ?2, linked_path = NULL,
                        file_type = CASE WHEN file_type = '' THEN ?3 ELSE file_type END
                     WHERE id = ?1",
                    params![id, data, extension(&path)],
                )?;
                done += 1;
            }
            Ok(done)
        })
    }

    /// Ve všech cestách k odkazovaným souborům nahradí začátek `from` za `to`.
    /// Vrací počet změněných cest.
    pub fn replace_media_paths(&mut self, from: &str, to: &str) -> Result<usize, StoreError> {
        if from.is_empty() {
            return Err(err(tr!("media.enter_path_part")));
        }
        let rows: Vec<(MediaId, String)> = self
            .conn
            .prepare(
                "SELECT id, linked_path FROM media WHERE linked_path IS NOT NULL AND data IS NULL",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let changes: Vec<(MediaId, String)> = rows
            .into_iter()
            .filter_map(|(id, p)| paths::replace_prefix(&p, from, to).map(|n| (id, n)))
            .collect();
        if changes.is_empty() {
            return Ok(0);
        }
        let label = trn!("history.media_paths", changes.len());
        self.edit(&label, |c| {
            for (id, path) in &changes {
                c.execute(
                    "UPDATE media SET linked_path = ?2 WHERE id = ?1",
                    params![id, path],
                )?;
            }
            Ok(changes.len())
        })
    }

    /// Po přepojení souboru z `old` na `new`: najde, jakou část cesty změnit,
    /// aby se našly i další chybějící soubory (např. po přesunu celé složky).
    pub fn suggest_path_fix(&self, old: &str, new: &str) -> Result<Option<PathFix>, StoreError> {
        let Some((from, to)) = paths::changed_prefix(old, new) else {
            return Ok(None);
        };
        let found = self
            .all_media()?
            .into_iter()
            .filter(|m| m.missing)
            .filter_map(|m| m.linked_path)
            .filter_map(|p| paths::replace_prefix(&p, &from, &to))
            .filter(|p| Path::new(p).exists())
            .count();
        Ok((found > 0).then_some(PathFix { from, to, found }))
    }
}
