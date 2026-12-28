//! Zmenšená kopie rodokmenu: samostatný soubor `.atavia` se všemi údaji, ve kterém jsou fotky
//! a snímky v menším rozlišení a na přání v něm nejsou snímky pramenů nebo dokumenty. Hodí se
//! k poslání e-mailem. Otevřený rodokmen se nemění.
//!
//! Vynechaný soubor zůstane v kopii jako záznam bez obsahu (i s názvem a tím, komu patří),
//! program ho ukáže jako chybějící. Kopie má v tabulce `meta` značku [`MARK`], podle které se
//! pozná, že v ní nejsou původní fotky.

use std::path::Path;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::is_image;
use super::shrink::{batch_size, fit, parallel, replace_with_jpeg, stored, to_jpeg};
use crate::card::MediaId;
use crate::progress::{Progress, Weighted};
use crate::safety::{apply_key, verify_file_with, write_atomic};
use crate::store::{Store, StoreError};

/// Klíč v tabulce `meta`: den, kdy zmenšená kopie vznikla (`2026-12-28`).
const MARK: &str = "small_copy";
/// Nejdelší strana fotky v bodech: na celou obrazovku stačí.
const PHOTO_SIDE: u32 = 1600;
/// Nejdelší strana snímku pramene a dokumentu: písmo musí zůstat čitelné.
const TEXT_SIDE: u32 = 2560;
/// Na kolik dílů se rozdělí obrázky jedné skupiny; z každého se na zkoušku zmenší jeden.
const SAMPLES: u64 = 16;

/// Skupina souborů; každý je právě v jedné.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyGroup {
    /// Fotky a portréty, v kopii jsou vždy.
    Photo,
    /// Snímky u pramenů, které nejsou zároveň fotkou osoby.
    Source,
    /// Dokumenty, videa, nahrávky a jiné soubory.
    File,
}

const GROUPS: [CopyGroup; 3] = [CopyGroup::Photo, CopyGroup::Source, CopyGroup::File];

/// Soubor uložený v rodokmenu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyItem {
    pub id: MediaId,
    pub size: u64,
    pub group: CopyGroup,
    image: bool,
}

/// Co se vejde do kopie.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CopyPlan {
    /// Od největšího.
    pub items: Vec<CopyItem>,
    /// Údaje rodokmenu bez uložených souborů.
    pub data: u64,
    /// Soubory, na které rodokmen jen odkazuje na disku; v kopii zůstane odkaz.
    pub linked: usize,
}

/// Skupina v přehledu: velikost teď a odhad po zmenšení.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CopySize {
    pub group: CopyGroup,
    pub count: usize,
    pub before: u64,
    pub after: u64,
}

/// Krok ukládání kopie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyStep {
    Copy,
    Shrink,
    Write,
}

impl CopyStep {
    pub const ALL: [CopyStep; 3] = [CopyStep::Copy, CopyStep::Shrink, CopyStep::Write];
}

impl Weighted for CopyStep {
    fn weight(self) -> f64 {
        match self {
            CopyStep::Shrink => 8.0,
            CopyStep::Copy | CopyStep::Write => 1.0,
        }
    }
}

/// Obrázek zmenšený pro kopii; `None` = zůstane, jak je.
fn smaller(data: &[u8], group: CopyGroup) -> Option<Vec<u8>> {
    let side = match group {
        CopyGroup::Photo => PHOTO_SIDE,
        CopyGroup::Source | CopyGroup::File => TEXT_SIDE,
    };
    if data.starts_with(&[0xff, 0xd8]) {
        return fit(data, side);
    }
    let jpeg = to_jpeg(data)?;
    Some(fit(&jpeg, side).unwrap_or(jpeg))
}

fn items(conn: &Connection) -> Result<Vec<CopyItem>, StoreError> {
    Ok(conn
        .prepare(
            "SELECT m.id, length(m.data), m.kind, m.file_type,
                EXISTS (SELECT 1 FROM citation_image WHERE media_id = m.id)
                OR EXISTS (SELECT 1 FROM citation WHERE media_id = m.id),
                EXISTS (SELECT 1 FROM media_link WHERE media_id = m.id),
                EXISTS (SELECT 1 FROM person WHERE portrait_media_id = m.id)
             FROM media m WHERE m.data IS NOT NULL
             ORDER BY length(m.data) DESC, m.id",
        )?
        .query_map([], |r| {
            let photo_kind = matches!(r.get::<_, String>(2)?.as_str(), "photo" | "portrait");
            let image = is_image(&r.get::<_, String>(3)?);
            let (cited, linked, portrait): (bool, bool, bool) = (r.get(4)?, r.get(5)?, r.get(6)?);
            let group = if image && (portrait || photo_kind && (linked || !cited)) {
                CopyGroup::Photo
            } else if cited {
                CopyGroup::Source
            } else {
                CopyGroup::File
            };
            Ok(CopyItem {
                id: r.get(0)?,
                size: r.get::<_, i64>(1)? as u64,
                group,
                image,
            })
        })?
        .collect::<Result<_, _>>()?)
}

/// Rozdělí obrázky na díly zhruba stejně velké v bajtech a z každého vybere prostřední.
/// Vrací vybrané obrázky a velikost jejich dílu.
fn samples(images: &[&CopyItem]) -> Vec<(CopyItem, u64)> {
    let part = images.iter().map(|i| i.size).sum::<u64>() / SAMPLES;
    let (mut found, mut from, mut size) = (Vec::new(), 0, 0);
    for (i, item) in images.iter().enumerate() {
        size += item.size;
        if size >= part.max(1) || i + 1 == images.len() {
            found.push((*images[from + (i - from) / 2], size));
            (from, size) = (i + 1, 0);
        }
    }
    found
}

/// Odhad velikosti kopie po skupinách: několik obrázků z každé se opravdu zmenší a zbytek se
/// dopočítá. `read` čte obsah souborů z otevřeného rodokmenu.
pub fn sizes<E>(
    plan: &CopyPlan,
    read: impl Fn(&[MediaId]) -> Result<Vec<Vec<u8>>, E>,
) -> Result<Vec<CopySize>, E> {
    let mut found = Vec::new();
    for group in GROUPS {
        let items: Vec<&CopyItem> = plan.items.iter().filter(|i| i.group == group).collect();
        let images: Vec<&CopyItem> = items.iter().copied().filter(|i| i.image).collect();
        let before: u64 = items.iter().map(|i| i.size).sum();
        let mut saved = 0.0;
        for batch in samples(&images).chunks(batch_size()) {
            let data = read(&batch.iter().map(|(i, _)| i.id).collect::<Vec<_>>())?;
            let small = parallel(&data, batch_size(), |d| smaller(d, group));
            for (((_, part), data), small) in batch.iter().zip(&data).zip(small) {
                if let Some(small) = small {
                    saved += *part as f64 * (1.0 - small.len() as f64 / data.len() as f64);
                }
            }
        }
        found.push(CopySize {
            group,
            count: items.len(),
            before,
            after: before.saturating_sub(saved as u64),
        });
    }
    Ok(found)
}

/// Uloží zmenšenou kopii do `target`. `export` zapíše celý rodokmen do daného souboru; ostatní
/// práce už otevřený rodokmen nepotřebuje. Do hotové ověřené kopie se `target` nemění.
pub fn save(
    target: &Path,
    password: Option<&str>,
    leave_out: &[CopyGroup],
    date: &str,
    progress: &Progress<CopyStep>,
    export: impl FnOnce(&Path) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    write_atomic(target, |tmp| {
        progress.store(CopyStep::Copy, 0, 1)?;
        export(tmp)?;
        progress.store(CopyStep::Copy, 1, 1)?;
        let conn = crate::sqlite::open(tmp)?;
        if let Some(password) = password {
            apply_key(&conn, password)?;
        }
        // soubor je zatím dočasný: na disk se čekat nemusí a stačí jediný soubor
        conn.pragma_update(None, "synchronous", "OFF")?;
        conn.pragma_update_and_check(None, "journal_mode", "MEMORY", |_| Ok(()))?;
        shrink_all(&conn, leave_out, progress)?;
        conn.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [MARK, date],
        )?;
        progress.store(CopyStep::Write, 0, 1)?;
        conn.execute_batch("VACUUM")?;
        conn.close().map_err(|(_, e)| e)?;
        verify_file_with(tmp, password)
    })
}

fn shrink_all(
    conn: &Connection,
    leave_out: &[CopyGroup],
    progress: &Progress<CopyStep>,
) -> Result<(), StoreError> {
    let (gone, kept): (Vec<_>, Vec<_>) = items(conn)?
        .into_iter()
        .partition(|i| i.group != CopyGroup::Photo && leave_out.contains(&i.group));
    for item in &gone {
        conn.prepare_cached("UPDATE media SET data = NULL WHERE id = ?1")?
            .execute([item.id])?;
    }
    let images: Vec<CopyItem> = kept.into_iter().filter(|i| i.image).collect();
    // ukazatel podle bajtů, velké fotky trvají déle
    let total: u64 = images.iter().map(|i| i.size).sum();
    let mut done = 0;
    for batch in images.chunks(batch_size()) {
        progress.store(CopyStep::Shrink, done as usize, total as usize)?;
        let data = batch
            .iter()
            .map(|i| Ok((i.group, stored(conn, i.id)?)))
            .collect::<Result<Vec<_>, StoreError>>()?;
        let small = parallel(&data, batch_size(), |(group, d)| smaller(d, *group));
        for ((item, (_, original)), small) in batch.iter().zip(&data).zip(small) {
            done += item.size;
            let Some(small) = small else { continue };
            replace_with_jpeg(conn, item.id, original, &small)?;
            // nalezený střed obličeje platí dál, hledat se nemusí znovu (viz `focus.rs`)
            conn.prepare_cached(
                "UPDATE media_focus SET stamp = ?3 WHERE media_id = ?1 AND stamp = ?2",
            )?
            .execute(params![
                item.id,
                original.len().to_string(),
                small.len().to_string()
            ])?;
        }
    }
    Ok(())
}

impl Store {
    /// Co bude ve zmenšené kopii.
    pub fn small_copy_plan(&self) -> Result<CopyPlan, StoreError> {
        let items = items(&self.conn)?;
        let used = self.pages("page_count")? - self.pages("freelist_count")?;
        Ok(CopyPlan {
            data: used.saturating_sub(items.iter().map(|i| i.size).sum()),
            items,
            linked: self.conn.query_row(
                "SELECT count(*) FROM media WHERE data IS NULL AND linked_path IS NOT NULL",
                [],
                |r| r.get::<_, i64>(0),
            )? as usize,
        })
    }

    /// Celý rodokmen do nového souboru `target` se stejným heslem, bez ověření (viz [`save`]).
    pub fn export_whole(&self, target: &Path) -> Result<(), StoreError> {
        self.export_to(target, self.password())
    }

    /// Den, kdy tento soubor vznikl jako zmenšená kopie; `None` = zmenšená kopie to není.
    pub fn small_copy_date(&self) -> Result<Option<String>, StoreError> {
        self.meta(MARK)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_cover_all_bytes() {
        let items: Vec<CopyItem> = (0..100)
            .map(|i| CopyItem {
                id: i,
                size: 1000 - i as u64,
                group: CopyGroup::Photo,
                image: true,
            })
            .collect();
        let all: Vec<&CopyItem> = items.iter().collect();
        let found = samples(&all);
        assert!(found.len() as u64 <= SAMPLES + 1);
        assert_eq!(
            found.iter().map(|(_, size)| size).sum::<u64>(),
            items.iter().map(|i| i.size).sum::<u64>()
        );
        assert!(samples(&[]).is_empty());
    }
}
