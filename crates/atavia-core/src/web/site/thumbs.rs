//! Zmenšené náhledy fotek: portréty a galerie by jinak stahovaly fotky v plné velikosti.
//! Celá fotka se načte, až když si ji návštěvník otevře.

use std::collections::HashMap;

use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder};

use crate::media::print;
use crate::store::{Store, StoreError};

use super::model::{MediaId, Model};
use super::{Progress, SiteFile, Step, media_bytes, pages};

/// Kratší strana náhledu: portrét i dlaždice galerie na jemném displeji telefonu.
const SHORT_SIDE: u32 = 360;
/// Delší strana (panorama a výřez z matriky jsou velmi protáhlé).
const LONG_SIDE: u32 = 1440;
const QUALITY: u8 = 78;
/// Malý obrázek do téhle velikosti souboru se použije sám.
const SMALL_FILE: usize = 150_000;
/// Nejvíc bajtů fotky po rozbalení.
const MAX_DECODED: u64 = 1 << 30;

/// Obsah médií a jejich náhledy.
pub(super) struct Media {
    pub files: Vec<SiteFile>,
    /// Kolik médií se načetlo (bez samotných portrétů).
    pub count: usize,
    /// Cesty náhledů; kdo tu není, je malý dost a použije se sám.
    pub thumbs: HashMap<MediaId, String>,
}

/// Náhled obrázku jako JPG. `None`, když je obrázek dost malý nebo přečíst nejde.
fn thumbnail(data: &[u8]) -> Option<Vec<u8>> {
    let (w, h) = print::printable_size(data)?;
    let scale = (f64::from(SHORT_SIDE) / f64::from(w.min(h)))
        .min(f64::from(LONG_SIDE) / f64::from(w.max(h)))
        .min(1.0);
    if scale == 1.0 && data.len() < SMALL_FILE {
        return None;
    }
    let side = |n: u32| ((f64::from(n) * scale).round() as u32).max(1);
    let (out, icc) = if data.starts_with(&[0xff, 0xd8]) {
        let mut decoder = image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(data)).ok()?;
        if decoder.total_bytes() > MAX_DECODED {
            return None;
        }
        let turn = Orientation::from_exif(print::exif_orientation(data) as u8)
            .unwrap_or(Orientation::NoTransforms);
        let icc = decoder.icc_profile().ok().flatten();
        let (dw, dh) = decoder.dimensions();
        let image = DynamicImage::from_decoder(decoder).ok()?;
        // zmenšuje se před otočením, je to mnohem rychlejší
        let mut small = image.thumbnail_exact(side(dw), side(dh));
        small.apply_orientation(turn);
        (small.to_rgb8(), icc)
    } else {
        let (rgb, w, h) = print::rgb(data)?;
        let image = image::RgbImage::from_raw(w, h, rgb)?;
        let small = if scale < 0.5 {
            image::imageops::thumbnail(&image, side(w), side(h))
        } else {
            image::imageops::resize(&image, side(w), side(h), FilterType::Triangle)
        };
        (small, None)
    };
    let mut jpg = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut jpg, QUALITY);
    encoder.set_optimized_huffman_tables(true);
    // bez profilu by barvy fotek z telefonu byly jiné než na celé fotce
    if let Some(icc) = icc.filter(|p| p.len() < 5000) {
        encoder.add_icc_profile(&icc).ok()?;
    }
    let (w, h) = (
        u16::try_from(out.width()).ok()?,
        u16::try_from(out.height()).ok()?,
    );
    encoder
        .encode(&out, w, h, jpeg_encoder::ColorType::Rgb)
        .ok()?;
    // kvůli pár bajtům další soubor nemá smysl
    (jpg.len() * 10 < data.len() * 8).then_some(jpg)
}

/// Média, která se pro web načtou: fotky a soubory webu a portréty.
pub(super) fn ids(m: &Model) -> Vec<MediaId> {
    m.media
        .keys()
        .chain(m.portraits.iter().filter(|p| !m.media.contains_key(p)))
        .copied()
        .collect()
}

/// Načte média webu `ids` a připraví jejich náhledy; `before` je počet snímků pramenů, které se
/// v témže kroku načetly před nimi.
pub(super) fn load(
    store: &Store,
    m: &Model,
    ids: &[MediaId],
    before: usize,
    progress: &Progress,
) -> Result<Media, StoreError> {
    let mut out = Media {
        files: Vec::new(),
        count: 0,
        thumbs: HashMap::new(),
    };
    // náhledy se dělají ve víc vláknech, rozbalených fotek je v paměti najednou jen pár
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
    for (i, chunk) in ids.chunks(threads).enumerate() {
        progress.store(Step::Media, before + i * threads, before + ids.len())?;
        let mut loaded = Vec::new();
        for &id in chunk {
            if let Some(data) = media_bytes(store, id)? {
                loaded.push((id, data));
            }
        }
        let small: Vec<Option<Vec<u8>>> = std::thread::scope(|scope| {
            let jobs: Vec<_> = loaded
                .iter()
                .map(|(id, data)| {
                    let image = pages::is_image(m, *id);
                    scope.spawn(move || image.then(|| thumbnail(data)).flatten())
                })
                .collect();
            jobs.into_iter()
                .map(|job| job.join().ok().flatten())
                .collect()
        });
        for ((id, data), small) in loaded.into_iter().zip(small) {
            let shared = m.media.contains_key(&id);
            if shared {
                out.count += 1;
            }
            // celou fotku má stránka média; ze samotného portrétu je na webu jen náhled
            if shared || small.is_none() {
                out.files.push(SiteFile {
                    path: pages::media_file(m, id),
                    data,
                });
            }
            if let Some(data) = small {
                let path = format!("media/nahled-{id}.jpg");
                out.thumbs.insert(id, path.clone());
                out.files.push(SiteFile { path, data });
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fotka s levou polovinou červenou a pravou modrou.
    fn photo(w: u16, h: u16) -> Vec<u8> {
        let rgb: Vec<u8> = (0..h)
            .flat_map(|_| {
                (0..w).flat_map(move |x| if x < w / 2 { [220, 0, 0] } else { [0, 0, 220] })
            })
            .collect();
        let mut out = Vec::new();
        jpeg_encoder::Encoder::new(&mut out, 95)
            .encode(&rgb, w, h, jpeg_encoder::ColorType::Rgb)
            .unwrap();
        out
    }

    #[test]
    fn thumbnail_is_small_and_upright() {
        let plain = photo(2400, 1600);
        assert_eq!(
            print::printable_size(&thumbnail(&plain).unwrap()),
            Some((540, 360))
        );
        // na bok otočená fotka (EXIF 6) je v náhledu otočená doopravdy
        let mut turned = plain[..2].to_vec();
        turned.extend([0xff, 0xe1, 0, 34]);
        turned.extend(b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0");
        turned.extend(&plain[2..]);
        assert_eq!(print::printable_size(&turned), Some((1600, 2400)));
        let small = thumbnail(&turned).unwrap();
        assert_eq!(print::printable_size(&small), Some((360, 540)));
        let (rgb, w, h) = print::rgb(&small).unwrap();
        let at = |x: u32, y: u32| &rgb[((y * w + x) * 3) as usize..][..3];
        assert!(at(w / 2, 5)[0] > 150 && at(w / 2, h - 5)[2] > 150);
        // malá a poškozená fotka náhled nemá
        assert!(thumbnail(&photo(200, 150)).is_none());
        assert!(thumbnail(b"\xff\xd8 nic").is_none());
    }

    #[test]
    fn long_strip_keeps_long_side() {
        let small = thumbnail(&photo(6000, 500)).unwrap();
        assert_eq!(print::printable_size(&small), Some((1440, 120)));
    }
}
