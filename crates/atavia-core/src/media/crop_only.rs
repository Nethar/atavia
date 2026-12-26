//! „Nechat jen výřez“: zápis z pramene mívá snímek celé strany i výřez zápisu. Strana zabere
//! nejvíc místa a přitom jde kdykoli znovu stáhnout z archivu, proto ji jde odebrat. Je-li u zápisu
//! jen strana s červeným rámečkem, výřez se z ní vystřihne.

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use super::merge::read_tree;
use super::merge_images::{ImageUse, content, current, detach, drop_unused, touch, uses_of};
use super::print::{self, printable_size};
use super::shrink::{MAX_STEP, QUALITY, Raw, batch_size, decode_png, parallel};
use crate::card::MediaId;
use crate::numbers::NEW_MEDIA;
use crate::sources::{ImageFrame, is_strip, record, uploads};
use crate::store::{Store, StoreError};

/// Co je na snímku zápisu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageRole {
    /// Celá strana: odebere se, nebo se z ní vystřihne výřez.
    Page,
    /// Výřez, který zůstane.
    Crop,
    /// Nejde poznat.
    Unknown,
}

/// Jak u zápisu zůstane jen výřez.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CropWay {
    /// Výřez u zápisu už je, strana se odebere.
    Keep,
    /// Výřez se vystřihne podle rámečku.
    Cut,
    /// Není jisté, co je výřez: vybere uživatel.
    Unsure,
}

/// Snímek zápisu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CropImage {
    pub media: MediaId,
    pub title: String,
    /// Velikost uloženého obrázku v bajtech (u odkazu 0).
    pub size: u64,
    /// Jen odkaz na soubor na disku; ten se nikdy nemaže.
    pub linked: bool,
    pub role: ImageRole,
    pub frame: Option<ImageFrame>,
    /// Jde zobrazit; co nejde (PDF), není strana ani výřez a zůstane.
    pub shown: bool,
    /// Kde jinde se snímek používá.
    pub elsewhere: Vec<ImageUse>,
}

/// Zápis, u kterého může zůstat jen výřez.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CropRecord {
    pub record: i64,
    pub way: CropWay,
    /// Údaje, které zápis dokládá.
    pub uses: Vec<ImageUse>,
    pub images: Vec<CropImage>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CropPlan {
    pub records: Vec<CropRecord>,
    /// Zápisy s jedinou stranou bez rámečku: není z čeho výřez udělat.
    pub pages_only: Vec<ImageUse>,
    /// Kolik zápisů se vynechalo, protože patří uzamčené osobě.
    pub locked: usize,
}

/// Co se má u zápisu provést.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CropOrder {
    pub record: i64,
    /// Snímky, které se od zápisu odeberou.
    pub remove: Vec<MediaId>,
    /// Snímky, které nahradí výřez podle rámečku.
    pub cut: Vec<MediaId>,
}

/// Snímky rozepsaného zápisu, u kterého zůstal jen výřez.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CropDraft {
    pub images: Vec<MediaId>,
    pub frames: Vec<ImageFrame>,
}

/// Podoba snímku pro rozhodnutí: rozměry (`None` = nejde zobrazit) a jestli má rámeček.
type Shape = (Option<(u32, u32)>, bool);

/// Rozhodne, co je strana a co výřez. `None` = u zápisu není co dělat. Snímky, které nejde
/// zobrazit (PDF), se nepočítají a zůstanou. V pochybnosti se nic nerozhodne samo.
fn sort_out(shapes: &[Shape]) -> Option<(CropWay, Vec<ImageRole>)> {
    let shown = || shapes.iter().filter(|(size, _)| size.is_some());
    let crop = |&(size, framed): &Shape| !framed && size.is_some_and(is_strip);
    let crops = shown().filter(|s| crop(s)).count();
    let framed = shown().filter(|(_, framed)| *framed).count();
    let others = shown().count() - crops - framed;
    let way = match (crops, framed, others) {
        (_, 0, 0) | (0, 0, 1) => return None,
        (0, _, 0) => CropWay::Cut,
        // zápis může pokračovat na další straně, pak musí mít i další výřez
        (c, f, 0) if c >= f => CropWay::Keep,
        (_, 0, 1) => CropWay::Keep,
        _ => CropWay::Unsure,
    };
    let roles = shapes
        .iter()
        .map(|s| match (s.0.is_some(), crop(s), s.1) {
            (true, true, _) => ImageRole::Crop,
            (true, _, true) => ImageRole::Page,
            (true, ..) if way == CropWay::Keep => ImageRole::Page,
            _ => ImageRole::Unknown,
        })
        .collect();
    Some((way, roles))
}

/// Rozměry snímku, jak se zobrazí.
fn size_of(conn: &Connection, media: MediaId) -> Result<Option<(u32, u32)>, StoreError> {
    crate::sources::frame::image_size(conn, media)
}

/// Vystřihne označenou část v plném rozlišení. `None`, když obrázek nejde přečíst.
fn cut(data: &[u8], frame: ImageFrame) -> Option<Vec<u8>> {
    let size = printable_size(data)?;
    let (left, top, w, h) = frame.to_pixels(size);
    let full = if data.starts_with(&[0xff, 0xd8]) {
        decode_jpeg(data)
    } else if data.starts_with(b"\x89PNG") {
        decode_png(data)
    } else {
        None
    };
    let full = match full {
        Some(raw) if (u32::from(raw.width), u32::from(raw.height)) == size => raw,
        // neobvyklé obrázky (GIF, WebP, paleta) přečte vykreslování do PDF
        _ => {
            let (pixels, width, height) = print::rgb(data)?;
            Raw {
                pixels,
                width: u16::try_from(width).ok()?,
                height: u16::try_from(height).ok()?,
                color: jpeg_encoder::ColorType::Rgb,
                profile: None,
            }
        }
    };
    let depth = match full.color {
        jpeg_encoder::ColorType::Luma => 1,
        _ => 3,
    };
    let line = usize::from(full.width) * depth;
    let (from, len) = (left as usize * depth, w as usize * depth);
    let part: Vec<u8> = full
        .pixels
        .chunks_exact(line)
        .skip(top as usize)
        .take(h as usize)
        .flat_map(|row| &row[from..from + len])
        .copied()
        .collect();
    let mut out = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut out, QUALITY);
    encoder.set_optimized_huffman_tables(true);
    let space: &[u8] = if depth == 1 { b"GRAY" } else { b"RGB " };
    if let Some(profile) = full.profile.filter(|p| p.get(16..20) == Some(space)) {
        encoder.add_icc_profile(&profile).ok()?;
    }
    encoder
        .encode(
            &part,
            u16::try_from(w).ok()?,
            u16::try_from(h).ok()?,
            full.color,
        )
        .ok()?;
    Some(out)
}

/// JPG otočený podle EXIF.
fn decode_jpeg(data: &[u8]) -> Option<Raw> {
    use image::{DynamicImage, ImageDecoder};
    let mut decoder = image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(data)).ok()?;
    let profile = decoder.icc_profile().ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    image.apply_orientation(orientation);
    let (width, height) = (
        u16::try_from(image.width()).ok()?,
        u16::try_from(image.height()).ok()?,
    );
    let (pixels, color) = match image {
        DynamicImage::ImageLuma8(gray) => (gray.into_raw(), jpeg_encoder::ColorType::Luma),
        DynamicImage::ImageRgb8(rgb) => (rgb.into_raw(), jpeg_encoder::ColorType::Rgb),
        _ => return None,
    };
    Some(Raw {
        pixels,
        width,
        height,
        color,
        profile,
    })
}

/// Vystřihne výřezy na všech jádrech procesoru; obsah stran se drží v paměti jen po částech.
fn cut_all(conn: &Connection, pages: &[(MediaId, ImageFrame)]) -> Result<Vec<Vec<u8>>, StoreError> {
    let mut out = Vec::with_capacity(pages.len());
    for pages in pages.chunks(batch_size()) {
        let data = pages
            .iter()
            .map(|&(id, frame)| Ok((content(conn, id)?.unwrap_or_default(), frame)))
            .collect::<Result<Vec<_>, StoreError>>()?;
        let parts = parallel(&data, batch_size(), |(data, frame)| cut(data, *frame));
        for (&(id, _), part) in pages.iter().zip(parts) {
            out.push(part.ok_or(()).or_else(|()| {
                Err(StoreError::Invalid(tr!(
                    "media.crop.unreadable",
                    title = current(conn, id)?.title
                )))
            })?);
        }
    }
    Ok(out)
}

/// Uloží vystřižený výřez jako snímek, který patří jen k zápisu.
fn insert_crop(conn: &Connection, page: MediaId, data: &[u8]) -> Result<MediaId, StoreError> {
    let title = current(conn, page)?.title;
    let title = title.trim();
    let base = title
        .strip_suffix(tr!("media.crop.page_suffix").as_str())
        .unwrap_or(title)
        .trim_end_matches([',', ' ']);
    let title = match base {
        "" => tr!("media.crop.untitled"),
        base => tr!("media.crop.title", title = base),
    };
    conn.execute(
        &format!(
            "INSERT INTO media (id, kind, title, year, comment, file_type, linked_path, data)
             SELECT {NEW_MEDIA}, 'document', ?2, year, comment, 'jpg', NULL, ?3 FROM media WHERE id = ?1"
        ),
        params![page, title, data],
    )?;
    let id = conn.last_insert_rowid();
    uploads::mark(conn, id, false)?;
    Ok(id)
}

/// Snímky zápisu v pořadí s rámečky.
fn images_of(
    conn: &Connection,
    record: i64,
) -> Result<Vec<(MediaId, Option<ImageFrame>)>, StoreError> {
    Ok(conn
        .prepare_cached(
            "SELECT media_id, frame FROM citation_image WHERE citation_id = ?1 ORDER BY position",
        )?
        .query_map([record], |r| {
            let media = r.get(0)?;
            Ok((
                media,
                ImageFrame::from_column(media, &r.get::<_, String>(1)?),
            ))
        })?
        .collect::<Result<_, _>>()?)
}

impl Store {
    /// Zápisy, u kterých jde nechat jen výřez. Nic nemění.
    pub fn crop_plan(&self) -> Result<CropPlan, StoreError> {
        let conn = &self.conn;
        let mut out = CropPlan::default();
        let tree = read_tree(conn)?;
        let mut used: HashMap<MediaId, Vec<ImageUse>> = HashMap::new();
        let mut sizes: HashMap<MediaId, Option<(u32, u32)>> = HashMap::new();
        let records: Vec<i64> = conn
            .prepare(
                "SELECT min(id) FROM citation
                 WHERE id IN (SELECT citation_id FROM citation_image)
                 GROUP BY ifnull('s' || share_id, 'c' || id) ORDER BY min(id)",
            )?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        for record in records {
            let images = images_of(conn, record)?;
            let mut shapes = Vec::new();
            for (media, frame) in &images {
                let size = match sizes.get(media) {
                    Some(size) => *size,
                    None => {
                        let size = size_of(conn, *media)?;
                        sizes.insert(*media, size);
                        size
                    }
                };
                shapes.push((size, frame.is_some()));
            }
            let found = sort_out(&shapes);
            let page_only = matches!(shapes[..], [(Some(size), false)] if !is_strip(size));
            if found.is_none() && !page_only {
                continue;
            }
            for (media, _) in &images {
                if !used.contains_key(media) {
                    used.insert(*media, uses_of(conn, &tree, *media)?);
                }
            }
            let of = |media: &MediaId, here: bool| -> Vec<ImageUse> {
                used[media]
                    .iter()
                    .filter(|u| (u.record == Some(record)) == here)
                    .cloned()
                    .collect()
            };
            let uses = images
                .first()
                .map(|(media, _)| of(media, true))
                .unwrap_or_default();
            if self.any_locked(&uses)? {
                out.locked += usize::from(found.is_some());
                continue;
            }
            let Some((way, roles)) = found else {
                out.pages_only.extend(uses.into_iter().next());
                continue;
            };
            let images = images
                .iter()
                .zip(roles)
                .map(|((media, frame), role)| {
                    let now = current(conn, *media)?;
                    Ok(CropImage {
                        media: *media,
                        title: now.title,
                        size: now.size,
                        linked: now.linked,
                        role,
                        frame: *frame,
                        shown: sizes.get(media).is_some_and(Option::is_some),
                        elsewhere: of(media, false),
                    })
                })
                .collect::<Result<_, StoreError>>()?;
            out.records.push(CropRecord {
                record,
                way,
                uses,
                images,
            });
        }
        Ok(out)
    }

    fn any_locked(&self, uses: &[ImageUse]) -> Result<bool, StoreError> {
        for person in uses.iter().filter_map(|u| u.person) {
            if self.is_locked(person)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Nechá u zápisů jen výřezy: strany odebere nebo z nich výřez vystřihne a smaže ty, které
    /// už nikdo nepoužívá. Vrátí počet hotových zápisů; najednou se kvůli paměti pro Zpět smaže
    /// jen omezené množství dat. U každého zápisu vždy nějaký snímek zůstane.
    pub fn keep_crops(&mut self, orders: &[CropOrder]) -> Result<usize, StoreError> {
        self.keep_crops_within(orders, MAX_STEP)
    }

    fn keep_crops_within(&mut self, orders: &[CropOrder], limit: u64) -> Result<usize, StoreError> {
        let conn = &self.conn;
        let (mut take, mut pages) = (Vec::new(), Vec::new());
        let (mut bytes, mut counted) = (0, HashSet::new());
        for order in orders {
            if bytes >= limit {
                break;
            }
            // zápis se mezitím mohl změnit
            let images = images_of(conn, order.record)?;
            let has = |id: &MediaId| images.iter().any(|(m, _)| m == id);
            let remove: Vec<MediaId> = order.remove.iter().copied().filter(has).collect();
            let cuts: Vec<(MediaId, ImageFrame)> = images
                .iter()
                .filter(|(m, _)| order.cut.contains(m) && !remove.contains(m))
                .filter_map(|(m, frame)| Some((*m, (*frame)?)))
                .collect();
            if (remove.is_empty() && cuts.is_empty())
                || images.iter().all(|(m, _)| remove.contains(m))
            {
                continue;
            }
            for media in remove.iter().chain(cuts.iter().map(|(m, _)| m)) {
                if counted.insert(*media) {
                    bytes += current(conn, *media)?.size;
                }
            }
            take.push((order.record, remove, cuts.len()));
            pages.extend(cuts);
        }
        if take.is_empty() {
            return Ok(0);
        }
        let mut crops = cut_all(conn, &pages)?.into_iter().zip(&pages);
        let tree = read_tree(conn)?;
        let mut uses: BTreeMap<i64, Vec<ImageUse>> = BTreeMap::new();
        for (record, remove, _) in &take {
            let media = remove.first().copied();
            let media = media.or_else(|| images_of(conn, *record).ok()?.first().map(|i| i.0));
            if let Some(media) = media {
                let mut found = uses_of(conn, &tree, media)?;
                found.retain(|u| u.record == Some(*record));
                uses.insert(*record, found);
            }
        }
        self.edit(&crate::trn!("history.keep_crops", take.len()), |c| {
            for (record, remove, cuts) in &take {
                for &media in remove {
                    detach(c, *record, media)?;
                }
                for (data, &(page, _)) in crops.by_ref().take(*cuts) {
                    let new = insert_crop(c, page, &data)?;
                    for citation in record::same_record(c, *record)? {
                        c.execute(
                            "UPDATE citation_image SET media_id = ?3, frame = ''
                             WHERE citation_id = ?1 AND media_id = ?2",
                            [citation, page, new],
                        )?;
                        c.execute(
                            "UPDATE citation SET media_id = ?3 WHERE id = ?1 AND media_id = ?2",
                            [citation, page, new],
                        )?;
                    }
                }
                touch(c, uses.get(record).map_or(&[], Vec::as_slice))?;
            }
            drop_unused(c, &counted)?;
            Ok(take.len())
        })
    }

    /// Jde u rozepsaného zápisu s těmito snímky nechat jen výřez?
    pub fn crop_possible(
        &self,
        images: &[MediaId],
        frames: &[ImageFrame],
    ) -> Result<bool, StoreError> {
        let shapes = self.shapes(images, frames)?;
        Ok(sort_out(&shapes).is_some_and(|(way, _)| way != CropWay::Unsure))
    }

    fn shapes(&self, images: &[MediaId], frames: &[ImageFrame]) -> Result<Vec<Shape>, StoreError> {
        images
            .iter()
            .map(|&id| {
                let framed = frames.iter().any(|f| f.media == id);
                Ok((size_of(&self.conn, id)?, framed))
            })
            .collect()
    }

    /// Snímky rozepsaného zápisu bez celých stran. Vystřižený výřez se hned uloží (jako snímek
    /// vložený ze schránky), zápis samotný uloží až okno. Strana, kterou nemá žádná osoba, pak
    /// odejde s posledním zápisem, který ji používá.
    pub fn crop_draft(
        &mut self,
        images: &[MediaId],
        frames: &[ImageFrame],
    ) -> Result<CropDraft, StoreError> {
        let unchanged = CropDraft {
            images: images.to_vec(),
            frames: frames.to_vec(),
        };
        let Some((way, roles)) = sort_out(&self.shapes(images, frames)?) else {
            return Ok(unchanged);
        };
        let pages: Vec<MediaId> = images
            .iter()
            .zip(&roles)
            .filter(|(_, role)| **role == ImageRole::Page)
            .map(|(id, _)| *id)
            .collect();
        let mut out = CropDraft {
            images: images.to_vec(),
            frames: frames
                .iter()
                .filter(|f| !pages.contains(&f.media))
                .copied()
                .collect(),
        };
        match way {
            CropWay::Unsure => return Ok(unchanged),
            CropWay::Keep => out.images.retain(|id| !pages.contains(id)),
            CropWay::Cut => {
                let cuts: Vec<(MediaId, ImageFrame)> = pages
                    .iter()
                    .filter_map(|id| Some((*id, *frames.iter().find(|f| f.media == *id)?)))
                    .collect();
                let crops = cut_all(&self.conn, &cuts)?;
                let new = self.edit(&tr!("history.crop_image"), |c| {
                    cuts.iter()
                        .zip(&crops)
                        .map(|((page, _), data)| Ok((*page, insert_crop(c, *page, data)?)))
                        .collect::<Result<HashMap<_, _>, StoreError>>()
                })?;
                for id in &mut out.images {
                    *id = new.get(id).copied().unwrap_or(*id);
                }
            }
        }
        self.write_aside(|c| {
            for page in &pages {
                uploads::mark_record_only(c, *page)?;
            }
            Ok(())
        })?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: Option<(u32, u32)> = Some((3000, 2000));
    const STRIP: Option<(u32, u32)> = Some((1500, 300));

    fn way(shapes: &[Shape]) -> Option<CropWay> {
        sort_out(shapes).map(|(way, _)| way)
    }

    #[test]
    fn page_and_crop_are_told_apart() {
        use CropWay::{Cut, Keep, Unsure};
        assert_eq!(way(&[(PAGE, true), (STRIP, false)]), Some(Keep));
        assert_eq!(way(&[(PAGE, false), (STRIP, false)]), Some(Keep));
        assert_eq!(
            sort_out(&[(STRIP, false), (PAGE, false)]).unwrap().1,
            [ImageRole::Crop, ImageRole::Page]
        );
        assert_eq!(way(&[(PAGE, true)]), Some(Cut));
        assert_eq!(way(&[(PAGE, true), (PAGE, true)]), Some(Cut));
        // jen strana, jen výřezy
        assert_eq!(way(&[(PAGE, false)]), None);
        assert_eq!(way(&[(STRIP, false), (STRIP, false)]), None);
        // dvě strany a jediný výřez, dvě strany bez rámečku, vysoký výřez
        assert_eq!(
            way(&[(PAGE, true), (PAGE, true), (STRIP, false)]),
            Some(Unsure)
        );
        assert_eq!(way(&[(PAGE, false), (PAGE, false)]), Some(Unsure));
        assert_eq!(way(&[(PAGE, true), (PAGE, false)]), Some(Unsure));
        assert_eq!(
            way(&[(PAGE, false), (PAGE, false), (STRIP, false)]),
            Some(Unsure)
        );
        // PDF se nepočítá
        assert_eq!(way(&[(None, false), (PAGE, false)]), None);
        assert_eq!(way(&[(None, false), (PAGE, true)]), Some(Cut));
        assert_eq!(way(&[]), None);
    }
}
