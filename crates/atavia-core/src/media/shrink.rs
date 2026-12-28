//! Zmenšení obrázků uložených bez ztrát (PNG, BMP, TIFF) převodem na JPG a na přání i velkých JPG
//! uložených ve zbytečně vysoké kvalitě ([`recompress`]).
//!
//! Výřez obrazovky ze schránky je PNG, které fotku stránky matriky ukládá bez ztrát a zabere
//! i čtyřikrát víc místa než kvalitní JPG. Nové výřezy se proto rovnou ukládají jako JPG
//! a už vložené jde převést najednou. Rozlišení se nemění, takže rámečky i označené obličeje
//! (podíly rozměrů obrázku) zůstávají platné.
//!
//! Tabulka `media_original` drží velikost a otisk původního souboru, aby program poznal
//! i později znovu vložený stejný obrázek (viz `same.rs`).

use png::{BitDepth, ColorType, Transformations};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::print::tiff_orientation;
use crate::card::MediaId;
use crate::store::{Store, StoreError};

/// Kvalita, při které zůstane písmo ostré (barvy se od 90 výš ukládají v plném rozlišení).
pub(super) const QUALITY: u8 = 92;
/// Kvalita zmenšených JPG. Stejnou mají skeny, které vydávají archivy: strana matriky znovu uložená
/// ve vyšší kvalitě se vrátí na původní velikost skoro beze ztráty, vyšší hodnota by z ní ubrala víc.
const JPEG_QUALITY: u8 = 77;
/// Součet hodnot jasové kvantizační tabulky při [`JPEG_QUALITY`]; hrubší JPG má součet větší.
const JPEG_LUMA_SUM: u32 = 1692;
/// Menší JPG se nenabízejí.
const MIN_JPEG_SIZE: i64 = 1_000_000;
/// Nejdelší strana rodinné fotky zmenšené na rozumnou velikost, v bodech: na celou obrazovku
/// i na stránku A4 dost, tváře na skupinové fotce jdou přiblížit.
pub const FIT_SIDE: u32 = 2560;
/// Od jaké velikosti se zmenšení fotky v JPG nabízí.
const MIN_PHOTO_SIZE: u64 = 2_000_000;
/// Kvalita takové fotky.
const FIT_QUALITY: u8 = 85;
/// Nejvíc bajtů obrázku po rozbalení.
const MAX_DECODED: usize = 1 << 30;
/// Menší obrázky se do nabídky nepočítají, úspora by nebyla znát.
const MIN_SIZE: i64 = 20_000;
/// U souboru z disku se převod nabízí, až když ušetří aspoň tolik bajtů.
const MIN_FILE_SAVING: u64 = 500_000;
/// Přípony obrázků ukládaných bez ztrát.
const LOSSLESS: &[&str] = &["png", "bmp", "tif", "tiff"];
/// Kolik bajtů se převede jedním krokem: krok Zpět drží původní obsah v paměti.
pub(super) const MAX_STEP: u64 = 500_000_000;

/// Skupina obrázku v přehledu úspor; každý obrázek je právě v jedné.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShrinkGroup {
    /// Výřez vložený u pramene ze schránky.
    Clipping,
    /// Jiný obrázek u pramene: soubor z disku, nebo obrázek použitý i u osoby.
    Source,
    /// Obrázek, který u žádného pramene není.
    Other,
    /// Velké JPG u pramene.
    SourceJpeg,
    /// Velké JPG, které u žádného pramene není.
    OtherJpeg,
}

/// Obrázek uložený v rodokmenu, který by mohlo jít zmenšit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShrinkItem {
    pub id: MediaId,
    pub size: u64,
    pub group: ShrinkGroup,
}

/// Co jde v rodokmenu zmenšit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShrinkPlan {
    pub items: Vec<ShrinkItem>,
    /// Kolik fotek a souborů je v rodokmenu uložených a kolik zaberou bajtů (včetně `items`).
    pub stored: usize,
    pub stored_size: u64,
    /// Velikost rodokmenu v bajtech.
    pub total: u64,
    /// Místo po smazaných souborech, které v rodokmenu zůstalo prázdné.
    pub free: u64,
}

pub(crate) fn ensure_schema(conn: &Connection) -> Result<(), StoreError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS media_original (
             media_id INTEGER PRIMARY KEY REFERENCES media(id) ON DELETE CASCADE,
             size     INTEGER NOT NULL,
             sha256   TEXT NOT NULL
         )",
    )?;
    Ok(())
}

/// Rozbalený obrázek: osmibitová šedá nebo RGB bez průhlednosti.
pub(super) struct Raw {
    pub pixels: Vec<u8>,
    pub width: u16,
    pub height: u16,
    pub color: jpeg_encoder::ColorType,
    /// Barevný profil ICC.
    pub profile: Option<Vec<u8>>,
}

/// PNG, BMP nebo TIFF převedený na JPG ve stejném rozlišení, s bílým pozadím místo
/// průhlednosti a s barevným profilem. `None`, když to není takový obrázek, převod by ho
/// pokazil (animace, víc stránek, otočení, neobvyklé barvy) nebo by neušetřil aspoň pětinu
/// (kresby a texty jsou v PNG úsporné).
pub fn to_jpeg(data: &[u8]) -> Option<Vec<u8>> {
    let raw = if data.starts_with(b"\x89PNG") {
        decode_png(data)?
    } else {
        decode_other(data)?
    };
    let mut out = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut out, QUALITY);
    encoder.set_optimized_huffman_tables(true);
    if let Some(profile) = raw.profile {
        let space: &[u8] = match raw.color {
            jpeg_encoder::ColorType::Luma => b"GRAY",
            _ => b"RGB ",
        };
        // profil jiného barevného prostoru by se v JPG vyložil špatně
        if profile.get(16..20) != Some(space) {
            return None;
        }
        encoder.add_icc_profile(&profile).ok()?;
    }
    encoder
        .encode(&raw.pixels, raw.width, raw.height, raw.color)
        .ok()?;
    saves_enough(data, &out).then_some(out)
}

/// Ušetří převod aspoň pětinu?
fn saves_enough(data: &[u8], out: &[u8]) -> bool {
    out.len() as u64 * 10 <= data.len() as u64 * 8
}

/// Velké JPG uložené znovu v kvalitě [`JPEG_QUALITY`] ve stejném rozlišení, i s údaji o snímku
/// (natočení, datum, barevný profil). `None`, když už úsporné je, neušetřila by se aspoň pětina
/// nebo by se převodem něco ztratilo (poškozený soubor, tiskové barvy, další snímky či video
/// za obrázkem). Zmenšený obrázek se proto podruhé nezmenší.
pub fn recompress(data: &[u8]) -> Option<Vec<u8>> {
    let head = JpegHead::read(data)?;
    let end = data.iter().rposition(|&b| b != 0)? + 1;
    if head.more_images
        || (data.len() as i64) < MIN_JPEG_SIZE
        || head.luma_sum >= JPEG_LUMA_SUM
        || !data[..end].ends_with(&[0xff, 0xd9])
    {
        return None;
    }
    let out = encode_jpeg(&decode_jpeg(data)?, head.kept, JPEG_QUALITY)?;
    saves_enough(data, &out).then_some(out)
}

/// Fotka z fotoaparátu nebo telefonu (JPG) zmenšená na [`FIT_SIDE`] bodů, i s údaji o snímku.
/// Další snímky v souboru (mapa jasu HDR) se vynechají. `None`, když už tak malá je nebo by se
/// neušetřila aspoň pětina. Na snímky pramenů se nepoužívá, tam záleží na každém detailu.
pub fn fit_photo(data: &[u8]) -> Option<Vec<u8>> {
    fit(data, FIT_SIDE)
}

/// JPG zmenšené tak, aby delší strana měla nejvýš `side` bodů (viz [`fit_photo`]).
pub(super) fn fit(data: &[u8], side: u32) -> Option<Vec<u8>> {
    let head = JpegHead::read(data)?;
    // nedokončený soubor by se rozbalil jen zčásti
    if !data[head.scan..].windows(2).any(|w| w == [0xff, 0xd9]) {
        return None;
    }
    let image = decode_jpeg(data)?;
    if image.width().max(image.height()) <= side {
        return recompress(data);
    }
    let image = image.resize(side, side, image::imageops::FilterType::Lanczos3);
    let out = encode_jpeg(&image, head.kept, FIT_QUALITY)?;
    saves_enough(data, &out).then_some(out)
}

/// Rozbalí JPG; natočení z údajů o snímku se neuplatní, údaje se přenášejí celé.
fn decode_jpeg(data: &[u8]) -> Option<image::DynamicImage> {
    use image::ImageDecoder;
    let mut decoder = image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(data)).ok()?;
    if decoder.total_bytes() > MAX_DECODED as u64 {
        return None;
    }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_DECODED as u64);
    decoder.set_limits(limits).ok()?;
    image::DynamicImage::from_decoder(decoder).ok()
}

/// Uloží šedý nebo barevný obrázek jako JPG s danými údaji o snímku.
fn encode_jpeg(
    image: &image::DynamicImage,
    kept: Vec<(u8, &[u8])>,
    quality: u8,
) -> Option<Vec<u8>> {
    use image::DynamicImage;
    use jpeg_encoder::ColorType;
    let (pixels, color) = match image {
        DynamicImage::ImageLuma8(gray) => (gray.as_raw(), ColorType::Luma),
        DynamicImage::ImageRgb8(rgb) => (rgb.as_raw(), ColorType::Rgb),
        _ => return None,
    };
    let mut out = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut out, quality);
    encoder.set_optimized_huffman_tables(true);
    for (number, body) in kept {
        encoder.add_app_segment(number, body.to_vec()).ok()?;
    }
    let (width, height) = (
        u16::try_from(image.width()).ok()?,
        u16::try_from(image.height()).ok()?,
    );
    encoder.encode(pixels, width, height, color).ok()?;
    Some(out)
}

/// Co je potřeba vědět z hlaviček JPG před převodem.
struct JpegHead<'a> {
    /// Součet jasové kvantizační tabulky: čím menší, tím vyšší kvalita.
    luma_sum: u32,
    /// Údaje o snímku, které se přenesou: číslo bloku APP a obsah.
    kept: Vec<(u8, &'a [u8])>,
    /// V souboru je za obrázkem ještě další (mapa jasu HDR, hloubka, náhled).
    more_images: bool,
    /// Kde začínají obrazová data.
    scan: usize,
}

impl<'a> JpegHead<'a> {
    /// `None` = není to běžné osmibitové JPG (šedé nebo barevné).
    fn read(data: &'a [u8]) -> Option<Self> {
        let (mut luma_sum, mut kept, mut usual) = (0, Vec::new(), false);
        let mut more_images = false;
        let mut at = 2;
        if !data.starts_with(&[0xff, 0xd8]) {
            return None;
        }
        loop {
            let head = data.get(at..at + 4)?;
            if head[0] != 0xff {
                return None;
            }
            // výplň před značkou
            if head[1] == 0xff {
                at += 1;
                continue;
            }
            let len = usize::from(u16::from_be_bytes([head[2], head[3]]));
            let body = data.get(at + 4..at + 2 + len)?;
            match head[1] {
                // začátek obrazových dat
                0xda => break,
                0xdb => luma_sum = luma_table_sum(body)?.unwrap_or(luma_sum),
                // rozměry: osm bitů, jedna nebo tři složky
                0xc0..=0xc2 => {
                    usual = body.first() == Some(&8) && matches!(body.get(5), Some(1 | 3))
                }
                // několik snímků v jednom souboru
                0xe2 if body.starts_with(b"MPF\0") => more_images = true,
                // EXIF a XMP, barevný profil, popisky IPTC
                0xe1 | 0xe2 | 0xed => kept.push((head[1] & 0xf, body)),
                _ => {}
            }
            at += 2 + len;
        }
        (usual && luma_sum > 0).then_some(Self {
            luma_sum,
            kept,
            more_images,
            scan: at,
        })
    }
}

/// Součet tabulky číslo 0 z bloku DQT (v jednom bloku jich může být víc); `Some(None)`, když v něm není.
fn luma_table_sum(mut body: &[u8]) -> Option<Option<u32>> {
    let mut found = None;
    while let Some((&kind, rest)) = body.split_first() {
        let wide = kind >> 4 != 0;
        let (table, next) = rest.split_at_checked(if wide { 128 } else { 64 })?;
        if kind & 0xf == 0 {
            found = Some(if wide {
                let values = table.as_chunks::<2>().0.iter();
                values.map(|&v| u32::from(u16::from_be_bytes(v))).sum()
            } else {
                table.iter().map(|&v| u32::from(v)).sum()
            });
        }
        body = next;
    }
    Some(found)
}

/// Zmenšený obrázek uložený v rodokmenu, ať je bez ztrát, nebo velké JPG.
fn smaller(data: &[u8]) -> Option<Vec<u8>> {
    if data.starts_with(&[0xff, 0xd8]) {
        recompress(data)
    } else {
        to_jpeg(data)
    }
}

/// Zmenší víc uložených obrázků najednou na všech jádrech procesoru.
pub fn smaller_all(images: &[Vec<u8>]) -> Vec<Option<Vec<u8>>> {
    parallel(images, batch_size(), |image| smaller(image))
}

/// BMP a jednostránkový TIFF.
fn decode_other(data: &[u8]) -> Option<Raw> {
    use image::{DynamicImage, ImageDecoder, ImageFormat};
    let format = if data.starts_with(b"BM") {
        ImageFormat::Bmp
    } else if single_page_tiff(data) && tiff_orientation(data).is_none_or(|o| o == 1) {
        ImageFormat::Tiff
    } else {
        return None;
    };
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_DECODED as u64);
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(data), format);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let profile = decoder.icc_profile().ok()?;
    let (width, height) = decoder.dimensions();
    let (width, height) = (u16::try_from(width).ok()?, u16::try_from(height).ok()?);
    let (pixels, color) = match DynamicImage::from_decoder(decoder).ok()? {
        gray @ (DynamicImage::ImageLuma8(_) | DynamicImage::ImageLuma16(_)) => {
            (gray.into_luma8().into_raw(), jpeg_encoder::ColorType::Luma)
        }
        rgb @ (DynamicImage::ImageRgb8(_) | DynamicImage::ImageRgb16(_)) => {
            (rgb.into_rgb8().into_raw(), jpeg_encoder::ColorType::Rgb)
        }
        other @ (DynamicImage::ImageRgba8(_) | DynamicImage::ImageRgba16(_)) => (
            on_white::<4>(&other.into_rgba8()),
            jpeg_encoder::ColorType::Rgb,
        ),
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

/// Běžný TIFF s jedinou stránkou (další stránky by se převodem ztratily).
fn single_page_tiff(data: &[u8]) -> bool {
    let little = data.starts_with(b"II*\0");
    if !little && !data.starts_with(b"MM\0*") {
        return false;
    }
    let number = |at: usize, len: usize| -> Option<usize> {
        let bytes = data.get(at..at.checked_add(len)?)?;
        let join = |n: usize, &b: &u8| n << 8 | usize::from(b);
        Some(if little {
            bytes.iter().rev().fold(0, join)
        } else {
            bytes.iter().fold(0, join)
        })
    };
    (|| {
        let page = number(4, 4)?;
        let entries = number(page, 2)?;
        number(page.checked_add(2 + entries * 12)?, 4)
    })() == Some(0)
}

pub(super) fn decode_png(data: &[u8]) -> Option<Raw> {
    let mut decoder = png::Decoder::new_with_limits(
        std::io::Cursor::new(data),
        png::Limits { bytes: MAX_DECODED },
    );
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let info = reader.info();
    let turned = info
        .exif_metadata
        .as_deref()
        .and_then(tiff_orientation)
        .is_some_and(|o| (2..=8).contains(&o));
    let odd_gamma = info.srgb.is_none()
        && info.icc_profile.is_none()
        && info
            .gama_chunk
            .is_some_and(|g| (g.into_value() - 0.45455).abs() > 0.001);
    // Výřezy z macOS mají vedle profilu ICC i značku cICP, která říká totéž. Bez profilu by
    // se jiný prostor než sRGB ztratil a rozsah HDR (PQ, HLG) JPG neumí.
    let odd_space = info.coding_independent_code_points.is_some_and(|c| {
        matches!(c.transfer_function, 16 | 18)
            || (info.icc_profile.is_none() && (c.color_primaries, c.transfer_function) != (1, 13))
    });
    if turned || odd_space || odd_gamma || info.animation_control.is_some() {
        return None;
    }
    let (width, height) = (
        u16::try_from(info.width).ok()?,
        u16::try_from(info.height).ok()?,
    );
    let profile = info.icc_profile.as_deref().map(<[u8]>::to_vec);
    let size = reader.output_buffer_size().filter(|&n| n <= MAX_DECODED)?;
    let mut pixels = vec![0; size];
    let frame = reader.next_frame(&mut pixels).ok()?;
    pixels.truncate(frame.buffer_size());
    if frame.bit_depth != BitDepth::Eight {
        return None;
    }
    let (pixels, color) = match frame.color_type {
        ColorType::Grayscale => (pixels, jpeg_encoder::ColorType::Luma),
        ColorType::GrayscaleAlpha => (on_white::<2>(&pixels), jpeg_encoder::ColorType::Luma),
        ColorType::Rgb => (pixels, jpeg_encoder::ColorType::Rgb),
        ColorType::Rgba => (on_white::<4>(&pixels), jpeg_encoder::ColorType::Rgb),
        ColorType::Indexed => return None,
    };
    Some(Raw {
        pixels,
        width,
        height,
        color,
        profile,
    })
}

/// Velikost souboru vybraného na disku před převodem na JPG a po něm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileSaving {
    pub before: u64,
    pub after: u64,
}

/// Kolik by se ušetřilo převodem souboru z disku; `None`, když to za řeč nestojí (nejde
/// převést, není aspoň poloviční nebo ušetří málo).
///
/// U rodinné fotky (`photo`) i velké JPG; stránku matriky v JPG program zmenšit nenabízí.
pub fn file_saving(path: &str, photo: bool) -> Option<FileSaving> {
    let file_type = super::extension(path);
    let least = match file_type.as_str() {
        t if LOSSLESS.contains(&t) => MIN_FILE_SAVING,
        "jpg" | "jpeg" if photo => MIN_PHOTO_SIZE,
        _ => return None,
    };
    let before = std::fs::metadata(path).ok().filter(|m| m.is_file())?.len();
    if !(least..=super::MAX_EMBEDDED_SIZE).contains(&before) {
        return None;
    }
    let after = file_shrunk(&std::fs::read(path).ok()?, photo)?.len() as u64;
    worth_it(before, after).then_some(FileSaving { before, after })
}

/// Úspornější podoba vkládaného souboru.
pub(super) fn file_shrunk(data: &[u8], photo: bool) -> Option<Vec<u8>> {
    if data.starts_with(&[0xff, 0xd8]) {
        photo.then(|| fit_photo(data)).flatten()
    } else {
        to_jpeg(data)
    }
}

/// Stojí převod souboru z disku za řeč?
fn worth_it(before: u64, after: u64) -> bool {
    after * 2 <= before && before - after >= MIN_FILE_SAVING
}

/// Velký obrázek ze souboru GEDCOM, který jde uložit jako úsporné JPG. Převod je hotový,
/// aby se po odpovědi uživatele nedělal znovu.
#[derive(Debug, Clone)]
pub struct LoadedImage {
    pub id: MediaId,
    /// Název fotky, nebo souboru na disku.
    pub name: String,
    pub saving: FileSaving,
    pub(super) jpeg: Vec<u8>,
}

/// Které z obrázků `(id, název)` se vyplatí převést; obsah čte `load`, najednou jen pár.
pub(super) fn worth_shrinking(
    images: &[(MediaId, String)],
    mut load: impl FnMut(MediaId) -> Result<Vec<u8>, StoreError>,
) -> Result<Vec<LoadedImage>, StoreError> {
    let mut out = Vec::new();
    for images in images.chunks(batch_size().min(3)) {
        let data = images
            .iter()
            .map(|(id, _)| load(*id))
            .collect::<Result<Vec<_>, _>>()?;
        for (((id, name), data), jpeg) in images.iter().zip(&data).zip(to_jpegs(&data)) {
            let Some(jpeg) = jpeg else { continue };
            let saving = FileSaving {
                before: data.len() as u64,
                after: jpeg.len() as u64,
            };
            if worth_it(saving.before, saving.after) {
                out.push(LoadedImage {
                    id: *id,
                    name: name.clone(),
                    saving,
                    jpeg,
                });
            }
        }
    }
    Ok(out)
}

/// Obrázky bez ztrát v rodokmenu načteném z GEDCOM: číslo a název. Odkazy na disk jen s `links`.
pub(super) fn lossless_images(
    conn: &Connection,
    links: bool,
) -> Result<Vec<(MediaId, String)>, StoreError> {
    let rows: Vec<(MediaId, String, Option<String>)> = conn
        .prepare(
            "SELECT id, title, linked_path FROM media
             WHERE lower(file_type) IN ('png', 'bmp', 'tif', 'tiff')
               AND (length(data) >= ?1 OR ?2 AND data IS NULL AND linked_path IS NOT NULL)
             ORDER BY id",
        )?
        .query_map(params![MIN_FILE_SAVING as i64, links], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows
        .into_iter()
        .map(|(id, title, path)| {
            let file = path
                .as_deref()
                .and_then(|p| p.rsplit(['/', '\\']).next())
                .unwrap_or_default();
            let name = [title.trim(), file].into_iter().find(|n| !n.is_empty());
            let name = name.map_or_else(|| crate::tr!("sources.image_title"), str::to_string);
            (id, name)
        })
        .collect())
}

/// Uloží převedený obrázek místo původního.
pub(super) fn replace_with_jpeg(
    conn: &Connection,
    id: MediaId,
    original: &[u8],
    jpeg: &[u8],
) -> Result<(), StoreError> {
    conn.prepare_cached("UPDATE media SET data = ?2, file_type = 'jpg' WHERE id = ?1")?
        .execute(params![id, jpeg])?;
    remember_original(conn, id, original)
}

/// Totéž pro víc souborů (cesta a zda je to rodinná fotka); najednou se jich v paměti drží
/// jen pár, mohou být velké.
pub fn file_savings(files: &[(String, bool)]) -> Vec<Option<FileSaving>> {
    parallel(files, batch_size().min(3), |(path, photo)| {
        file_saving(path.trim(), *photo)
    })
}

/// Body s průhledností (poslední z `N` složek) položené na bílé pozadí, bez ní.
fn on_white<const N: usize>(pixels: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixels.len() / N * (N - 1));
    for px in pixels.as_chunks::<N>().0 {
        let alpha = u32::from(px[N - 1]);
        out.extend(
            px[..N - 1]
                .iter()
                .map(|&c| ((u32::from(c) * alpha + 255 * (255 - alpha) + 127) / 255) as u8),
        );
    }
    out
}

/// Převede víc obrázků najednou na všech jádrech procesoru.
pub fn to_jpegs(images: &[Vec<u8>]) -> Vec<Option<Vec<u8>>> {
    parallel(images, batch_size(), |image| to_jpeg(image))
}

/// Výsledky `f` pro všechny položky, spočítané v nejvýš `threads` vláknech.
pub(super) fn parallel<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    f: impl Fn(&T) -> Option<R> + Sync,
) -> Vec<Option<R>> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(items.iter().map(|_| None).collect::<Vec<_>>());
    std::thread::scope(|scope| {
        for _ in 0..threads.min(items.len()) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(item) = items.get(i) else { break };
                    let result = f(item);
                    done.lock().expect("zámek výsledků")[i] = result;
                }
            });
        }
    });
    done.into_inner().expect("zámek výsledků")
}

/// Kolik obrázků se drží v paměti a převádí současně.
pub(super) fn batch_size() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get().min(8))
}

pub(super) fn stored(conn: &Connection, id: MediaId) -> Result<Vec<u8>, StoreError> {
    Ok(conn
        .prepare_cached("SELECT data FROM media WHERE id = ?1 AND data IS NOT NULL")?
        .query_row([id], |r| r.get(0))
        .optional()?
        .unwrap_or_default())
}

/// Zapamatuje si, z jakého souboru zmenšený obrázek vznikl. Při dalším zmenšení platí dál
/// ten první: právě ho má uživatel na disku.
pub(crate) fn remember_original(
    conn: &Connection,
    id: MediaId,
    original: &[u8],
) -> Result<(), StoreError> {
    conn.prepare_cached(
        "INSERT OR IGNORE INTO media_original (media_id, size, sha256) VALUES (?1, ?2, ?3)",
    )?
    .execute(params![
        id,
        original.len() as i64,
        crate::safety::sha256_hex(original)
    ])?;
    Ok(())
}

/// Zmenšené obrázky, jejichž původní soubor měl danou velikost, a jeho otisk.
pub(super) fn originals_of_size(
    conn: &Connection,
    size: u64,
) -> Result<Vec<(MediaId, String)>, StoreError> {
    Ok(conn
        .prepare_cached("SELECT media_id, sha256 FROM media_original WHERE size = ?1")?
        .query_map([size as i64], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?)
}

impl Store {
    pub(super) fn pages(&self, pragma: &str) -> Result<u64, StoreError> {
        let count: i64 = self.conn.pragma_query_value(None, pragma, |r| r.get(0))?;
        let size: i64 = self
            .conn
            .pragma_query_value(None, "page_size", |r| r.get(0))?;
        Ok((count * size).max(0) as u64)
    }

    /// Obrázky uložené v rodokmenu bez ztrát, velké JPG a prázdné místo v něm. Kolik se ušetří, řekne
    /// až převod ([`Self::stored_media`] a [`smaller_all`]).
    pub fn shrink_plan(&self) -> Result<ShrinkPlan, StoreError> {
        // Starší verze si u snímku nepamatovaly, jestli je ze schránky, nebo z disku; za výřez
        // se bere dokument u pramene, který si uživatel nepřidal i k osobě.
        let items = self
            .conn
            .prepare(
                "SELECT m.id, length(m.data),
                    EXISTS (SELECT 1 FROM citation_image WHERE media_id = m.id)
                    OR EXISTS (SELECT 1 FROM citation WHERE media_id = m.id),
                    m.kind = 'document' AND coalesce(u.from_file, 0) = 0
                    AND (u.media_id IS NOT NULL
                         OR NOT EXISTS (SELECT 1 FROM media_link WHERE media_id = m.id)),
                    lower(m.file_type) IN ('jpg', 'jpeg')
                 FROM media m LEFT JOIN citation_upload u ON u.media_id = m.id
                 WHERE lower(m.file_type) IN ('png', 'bmp', 'tif', 'tiff') AND length(m.data) >= ?1
                    OR lower(m.file_type) IN ('jpg', 'jpeg') AND length(m.data) >= ?2
                 ORDER BY length(m.data) DESC, m.id",
            )?
            .query_map([MIN_SIZE, MIN_JPEG_SIZE], |r| {
                Ok(ShrinkItem {
                    id: r.get(0)?,
                    size: r.get::<_, i64>(1)? as u64,
                    group: match (r.get(4)?, r.get(2)?, r.get(3)?) {
                        (true, true, _) => ShrinkGroup::SourceJpeg,
                        (true, false, _) => ShrinkGroup::OtherJpeg,
                        (false, true, true) => ShrinkGroup::Clipping,
                        (false, true, false) => ShrinkGroup::Source,
                        (false, false, _) => ShrinkGroup::Other,
                    },
                })
            })?
            .collect::<Result<_, _>>()?;
        let (stored, stored_size) = self.conn.query_row(
            "SELECT count(*), coalesce(sum(length(data)), 0) FROM media WHERE data IS NOT NULL",
            [],
            |r| Ok((r.get::<_, i64>(0)? as usize, r.get::<_, i64>(1)? as u64)),
        )?;
        Ok(ShrinkPlan {
            items,
            stored,
            stored_size,
            total: self.pages("page_count")?,
            free: self.pages("freelist_count")?,
        })
    }

    /// Obsah médií (u chybějícího nebo odkazovaného prázdný).
    pub fn stored_media(&self, ids: &[MediaId]) -> Result<Vec<Vec<u8>>, StoreError> {
        ids.iter().map(|&id| stored(&self.conn, id)).collect()
    }

    /// Velké obrázky v právě načteném, ještě neuloženém rodokmenu, které se vyplatí převést na JPG.
    pub fn loaded_images(&self) -> Result<Vec<LoadedImage>, StoreError> {
        worth_shrinking(&lossless_images(&self.conn, false)?, |id| {
            stored(&self.conn, id)
        })
    }

    /// Převede obrázky v právě načteném, ještě neuloženém rodokmenu. Není to krok historie.
    pub fn shrink_loaded(&self, images: &[LoadedImage]) -> Result<(), StoreError> {
        for image in images {
            let original = stored(&self.conn, image.id)?;
            replace_with_jpeg(&self.conn, image.id, &original, &image.jpeg)?;
        }
        if !images.is_empty() {
            self.conn.execute_batch("VACUUM")?;
        }
        Ok(())
    }

    /// Zmenší obrázky (převede na JPG, velká JPG uloží úsporněji) jedním krokem, který jde vrátit Zpět. Co převodem neušetří, zůstane.
    /// Vrátí počet převedených; nad [`MAX_STEP`] zbytek zůstane na další krok. Soubor
    /// rodokmenu se zmenší až po [`Self::compact`].
    pub fn shrink_media(&mut self, ids: &[MediaId]) -> Result<usize, StoreError> {
        if ids.is_empty() {
            return Ok(0);
        }
        self.edit(&trn!("history.media_shrink", ids.len()), |c| {
            let (mut done, mut bytes) = (0, 0);
            for ids in ids.chunks(batch_size()) {
                if bytes >= MAX_STEP {
                    break;
                }
                let images = ids
                    .iter()
                    .map(|&id| stored(c, id))
                    .collect::<Result<Vec<_>, _>>()?;
                for ((&id, image), jpeg) in ids.iter().zip(&images).zip(smaller_all(&images)) {
                    let Some(jpeg) = jpeg else { continue };
                    replace_with_jpeg(c, id, image, &jpeg)?;
                    done += 1;
                    bytes += image.len() as u64;
                }
            }
            Ok(done)
        })
    }

    /// Vrátí disku prázdné místo v souboru rodokmenu. Obsah ani historie se nemění;
    /// po přerušení (pád, plný disk) zůstane soubor, jaký byl.
    pub fn compact(&self) -> Result<(), StoreError> {
        self.ensure_writable()?;
        self.conn.execute_batch("VACUUM")?;
        crate::outside::settle(&self.conn, None)
    }
}
