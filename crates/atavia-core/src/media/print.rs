//! Obrázky do PDF: zmenšení na rozlišení, které tisk využije, a otočení podle EXIF.
//!
//! Snímek matriky má i desítky megapixelů a obrázek vložený ze schránky je PNG, které by se
//! do PDF uložilo bez ztrát. Kniha se stovkami snímků by pak měla stovky megabajtů.

use imagesize::ImageType;
use resvg::tiny_skia::{IntRect, Pixmap, Transform};
use usvg::{ImageHrefResolver, ImageKind};

use crate::sources::ImageFrame;

/// Nejvíc obrazových bodů obrázku (šířka, výška) na stránce: plocha A4 bez okrajů asi 210 DPI.
const MAX_PIXELS: (u32, u32) = (1540, 2200);
/// Místo přes celou stránku: platí jen `MAX_PIXELS`.
pub const FULL_PAGE: (f32, f32) = (800.0, 1130.0);
const JPEG_QUALITY: u8 = 78;
/// Úsporná kvalita snímků v obří knize. Rozlišení zůstává: vyzkoušeno na skutečných matrikách,
/// že drobné písmo při menším rozlišení splývá, kdežto silnější komprese ho nechá čitelné.
const COMPACT_QUALITY: u8 = 50;
/// Od jaké šířky na stránce (v bodech stránky) se úsporně ukládá; portréty a fotky jsou menší.
const COMPACT_WIDTH: f32 = 300.0;

fn quality(place: (f32, f32), compact: bool) -> u8 {
    if compact && place.0 >= COMPACT_WIDTH {
        COMPACT_QUALITY
    } else {
        JPEG_QUALITY
    }
}

/// Rozměry obrázku tak, jak se zobrazí (po otočení podle EXIF). `None` u formátů, které se
/// do PDF nenakreslí (HEIC, TIFF, PDF …), a u poškozených souborů.
pub fn printable_size(data: &[u8]) -> Option<(u32, u32)> {
    match imagesize::image_type(data).ok()? {
        ImageType::Jpeg | ImageType::Png | ImageType::Gif | ImageType::Webp => {}
        _ => return None,
    }
    let size = imagesize::blob_size(data).ok()?;
    let (w, h) = (
        u32::try_from(size.width).ok()?,
        u32::try_from(size.height).ok()?,
    );
    if w == 0 || h == 0 {
        return None;
    }
    // hodnoty 5–8 obrázek pokládají na bok
    Some(if exif_orientation(data) >= 5 {
        (h, w)
    } else {
        (w, h)
    })
}

/// Nejvyšší rozlišení obrázku na papíře (DPI); velké snímky omezuje ještě `MAX_PIXELS`.
const DPI: f32 = 300.0;

/// Kolikrát obrázek `(w, h)` zmenšit pro místo `place` (v bodech stránky, 1/96 palce).
fn print_scale((w, h): (u32, u32), place: (f32, f32)) -> f32 {
    let limit = |px: f32, max: u32| (px * DPI / 96.0).min(max as f32).max(1.0);
    (limit(place.0, MAX_PIXELS.0) / w as f32)
        .min(limit(place.1, MAX_PIXELS.1) / h as f32)
        .min(1.0)
}

/// Kolik bajtů bude mít v PDF obrázek o velikosti `len` a rozměrech `size` (odhad).
pub(crate) fn printed_bytes(
    len: usize,
    size: (u32, u32),
    place: (f32, f32),
    compact: bool,
) -> usize {
    // průměr fotografií a snímků matrik
    let bytes_per_pixel = if quality(place, compact) == COMPACT_QUALITY {
        0.15
    } else {
        0.25
    };
    let scale = print_scale(size, place);
    let pixels = size.0 as f32 * size.1 as f32 * scale * scale;
    len.min((pixels * bytes_per_pixel) as usize)
}

/// WebP se do PDF vložit nedá: uložil by se bez ztrát, tedy mnohem větší než původní soubor.
pub(crate) fn is_webp(data: &[u8]) -> bool {
    matches!(imagesize::image_type(data), Ok(ImageType::Webp))
}

/// Obrázek připravený do PDF, kde se kreslí do místa `place` (v bodech stránky). Co je už dost
/// malé (nebo co přečíst nejde), vrátí beze změny. `compact` = velké snímky ukládat úsporně.
pub fn for_print(data: Vec<u8>, place: (f32, f32), compact: bool) -> Vec<u8> {
    let Some((w, h)) = printable_size(&data) else {
        return data;
    };
    let orientation = exif_orientation(&data);
    let scale = print_scale((w, h), place);
    let jpeg = matches!(imagesize::image_type(&data), Ok(ImageType::Jpeg));
    let quality = quality(place, compact);
    // co se nezmenšuje, uloží se znovu, jen když úsporná kvalita opravdu ušetří
    let recompress = jpeg && scale >= 1.0 && orientation == 1;
    if recompress && quality == JPEG_QUALITY {
        return data;
    }
    let limit = if recompress {
        data.len() / 5 * 4
    } else if is_webp(&data) {
        usize::MAX
    } else {
        data.len()
    };
    let target = (
        ((w as f32 * scale).round() as u32).max(1),
        ((h as f32 * scale).round() as u32).max(1),
    );
    match resample(&data, (w, h), target, orientation, quality) {
        // malý obrázek (kresba v PNG) může být v původním formátu úspornější
        Some(out) if orientation != 1 || out.len() < limit => out,
        _ => data,
    }
}

/// Jen označená část obrázku, připravená do PDF. `None`, když se obrázek přečíst nedá.
pub fn crop_for_print(
    data: &[u8],
    frame: ImageFrame,
    place: (f32, f32),
    compact: bool,
) -> Option<Vec<u8>> {
    let size = printable_size(data)?;
    let (left, top, w, h) = frame.to_pixels(size);
    let full = decode(data, size, exif_orientation(data))?;
    let rect = IntRect::from_xywh(i32::try_from(left).ok()?, i32::try_from(top).ok()?, w, h)?;
    let part = full.clone_rect(rect)?;
    let scale = print_scale((w, h), place);
    encode(
        &part,
        (
            ((w as f32 * scale).round() as u32).max(1),
            ((h as f32 * scale).round() as u32).max(1),
        ),
        quality(place, compact),
    )
}

/// Celý obrázek v plné velikosti jako RGB a jeho rozměry.
pub(crate) fn rgb(data: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let size = printable_size(data)?;
    let full = decode(data, size, exif_orientation(data))?;
    Some((shrink(&full, size), size.0, size.1))
}

fn resample(
    data: &[u8],
    (w, h): (u32, u32),
    target: (u32, u32),
    orientation: u16,
    quality: u8,
) -> Option<Vec<u8>> {
    encode(&decode(data, (w, h), orientation)?, target, quality)
}

fn encode(img: &Pixmap, target: (u32, u32), quality: u8) -> Option<Vec<u8>> {
    let rgb = shrink(img, target);
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, quality)
        .encode(
            &rgb,
            u16::try_from(target.0).ok()?,
            u16::try_from(target.1).ok()?,
            jpeg_encoder::ColorType::Rgb,
        )
        .ok()?;
    Some(out)
}

/// Obrázek v plné velikosti na bílém pozadí, otočený podle EXIF.
fn decode(data: &[u8], (w, h): (u32, u32), orientation: u16) -> Option<Pixmap> {
    // rozměry uložených dat, tedy před otočením
    let (iw, ih) = if orientation >= 5 { (h, w) } else { (w, h) };
    let bytes = std::sync::Arc::new(data.to_vec());
    let resolver = ImageHrefResolver::default_data_resolver();
    let opt = usvg::Options {
        image_href_resolver: ImageHrefResolver {
            resolve_string: Box::new(move |_, opts| {
                resolver("text/plain", bytes.clone(), opts)
                    .filter(|k| !matches!(k, ImageKind::SVG(_)))
            }),
            resolve_data: ImageHrefResolver::default_data_resolver(),
        },
        ..Default::default()
    };
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{iw}" height="{ih}"><image href="media:0" width="{iw}" height="{ih}" image-rendering="optimizeSpeed"/></svg>"#
    );
    let tree = usvg::Tree::from_str(&svg, &opt).ok()?;
    let mut pixmap = Pixmap::new(w, h)?;
    pixmap.fill(resvg::tiny_skia::Color::WHITE);
    let (w, h) = (w as f32, h as f32);
    let transform = match orientation {
        2 => Transform::from_row(-1.0, 0.0, 0.0, 1.0, w, 0.0),
        3 => Transform::from_row(-1.0, 0.0, 0.0, -1.0, w, h),
        4 => Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, h),
        5 => Transform::from_row(0.0, 1.0, 1.0, 0.0, 0.0, 0.0),
        6 => Transform::from_row(0.0, 1.0, -1.0, 0.0, w, 0.0),
        7 => Transform::from_row(0.0, -1.0, -1.0, 0.0, w, h),
        8 => Transform::from_row(0.0, -1.0, 1.0, 0.0, 0.0, h),
        _ => Transform::identity(),
    };
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(pixmap)
}

/// Zmenší obrázek průměrem všech bodů, které na výsledný bod připadnou (tenké tahy písma
/// tak nezmizí), a vrátí ho jako RGB. Pozadí je neprůhledné, alfa se vynechá.
fn shrink(img: &Pixmap, (tw, th): (u32, u32)) -> Vec<u8> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let (tw, th) = (tw as usize, th as usize);
    let data = img.data();
    let mut out = Vec::with_capacity(tw * th * 3);
    // hranice úseků zdrojových sloupců; aspoň jeden sloupec na bod
    let span = |i: usize, from: usize, to: usize| {
        let start = i * from / to;
        (start, ((i + 1) * from / to).max(start + 1))
    };
    let columns: Vec<(usize, usize)> = (0..tw).map(|x| span(x, w, tw)).collect();
    let mut sums = vec![[0u32; 3]; tw];
    for y in 0..th {
        let (y0, y1) = span(y, h, th);
        sums.fill([0; 3]);
        for row in y0..y1 {
            let line = &data[row * w * 4..(row + 1) * w * 4];
            for (sum, &(x0, x1)) in sums.iter_mut().zip(&columns) {
                for px in line[x0 * 4..x1 * 4].as_chunks::<4>().0 {
                    sum[0] += u32::from(px[0]);
                    sum[1] += u32::from(px[1]);
                    sum[2] += u32::from(px[2]);
                }
            }
        }
        for (sum, &(x0, x1)) in sums.iter().zip(&columns) {
            let n = ((x1 - x0) * (y1 - y0)) as u32;
            out.extend(sum.map(|s| ((s + n / 2) / n) as u8));
        }
    }
    out
}

/// Natočení fotky z hlavičky EXIF v JPEG (1–8); 1 = beze změny nebo neuvedené.
pub(crate) fn exif_orientation(data: &[u8]) -> u16 {
    find_orientation(data)
        .filter(|o| (1..=8).contains(o))
        .unwrap_or(1)
}

fn find_orientation(data: &[u8]) -> Option<u16> {
    if !data.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut at = 2;
    loop {
        let head = data.get(at..at + 4)?;
        // začátek obrazových dat: další hlavičky už nejsou
        if head[0] != 0xff || head[1] == 0xda {
            return None;
        }
        let len = usize::from(u16::from_be_bytes([head[2], head[3]]));
        let body = data.get(at + 4..at + 2 + len)?;
        if head[1] == 0xe1
            && let Some(tiff) = body.strip_prefix(b"Exif\0\0")
        {
            return tiff_orientation(tiff);
        }
        at += 2 + len;
    }
}

pub(super) fn tiff_orientation(tiff: &[u8]) -> Option<u16> {
    let little = tiff.starts_with(b"II");
    let u16_at = |at: usize| {
        let b: [u8; 2] = tiff.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    };
    let b: [u8; 4] = tiff.get(4..8)?.try_into().ok()?;
    let ifd = if little {
        u32::from_le_bytes(b)
    } else {
        u32::from_be_bytes(b)
    } as usize;
    let count = usize::from(u16_at(ifd)?);
    (0..count)
        .map(|i| ifd + 2 + i * 12)
        .find(|&at| u16_at(at) == Some(0x0112))
        .and_then(|at| u16_at(at + 8))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Obrázek s levou polovinou červenou a pravou modrou.
    fn halves(w: u32, h: u32) -> Vec<u8> {
        (0..h)
            .flat_map(|_| {
                (0..w).flat_map(move |x| if x < w / 2 { [220, 0, 0] } else { [0, 0, 220] })
            })
            .collect()
    }

    fn jpeg(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        jpeg_encoder::Encoder::new(&mut out, 90)
            .encode(
                &halves(w, h),
                w as u16,
                h as u16,
                jpeg_encoder::ColorType::Rgb,
            )
            .unwrap();
        out
    }

    /// PNG se zrnem jako naskenovaný papír, takže se bez ztrát moc nezmenší.
    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut seed = 1u32;
        let grain: Vec<u8> = (0..w * h)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                200 + (seed >> 27) as u8
            })
            .collect();
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Grayscale);
        enc.write_header()
            .unwrap()
            .write_image_data(&grain)
            .unwrap();
        out
    }

    /// Vloží za začátek JPEG hlavičku EXIF s natočením.
    fn with_orientation(jpeg: &[u8], orientation: u8) -> Vec<u8> {
        let mut tiff = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
        tiff.extend([orientation, 0, 0, 0, 0, 0, 0]);
        let mut out = vec![0xff, 0xd8, 0xff, 0xe1, 0, tiff.len() as u8 + 2];
        out.extend(tiff);
        out.extend(&jpeg[2..]);
        out
    }

    #[test]
    fn large_images_shrink_and_small_jpeg_stays() {
        let small = jpeg(300, 200);
        assert_eq!(for_print(small.clone(), FULL_PAGE, false), small);
        let big = for_print(jpeg(4000, 3000), FULL_PAGE, false);
        assert_eq!(printable_size(&big), Some((1540, 1155)));
        let tall = for_print(png(1000, 4400), FULL_PAGE, false);
        assert_eq!(printable_size(&tall), Some((500, 2200)));
        // PNG se převede na JPEG i při stejných rozměrech, když se tím zmenší
        let scan = png(600, 400);
        let converted = for_print(scan.clone(), FULL_PAGE, false);
        assert!(converted.starts_with(&[0xff, 0xd8]) && converted.len() < scan.len());
        assert_eq!(printable_size(&converted), Some((600, 400)));
        let broken = b"neni obrazek".to_vec();
        assert_eq!(printable_size(&broken), None);
        assert_eq!(for_print(broken.clone(), FULL_PAGE, false), broken);
    }

    #[test]
    fn crop_takes_only_the_marked_part() {
        let frame = ImageFrame {
            media: 1,
            left: 500_000,
            top: 250_000,
            width: 400_000,
            height: 500_000,
        };
        // pravá polovina je modrá
        let part = crop_for_print(&jpeg(1000, 400), frame, FULL_PAGE, false).unwrap();
        assert_eq!(printable_size(&part), Some((400, 200)));
        let img = decode(&part, (400, 200), 1).unwrap();
        assert!(img.pixel(5, 100).unwrap().blue() > 150);
        // výsek se bere z obrázku tak, jak se zobrazuje (tady otočeného o 90°)
        let turned = with_orientation(&jpeg(1000, 400), 6);
        let part = crop_for_print(&turned, frame, FULL_PAGE, false).unwrap();
        assert_eq!(printable_size(&part), Some((160, 500)));
        assert_eq!(
            crop_for_print(b"neni obrazek", frame, FULL_PAGE, false),
            None
        );
    }

    #[test]
    fn photo_is_turned_by_exif() {
        let photo = jpeg(80, 40);
        // střed levého, horního, pravého a dolního okraje: červený?
        let edges = |data: &[u8]| {
            let (w, h) = printable_size(data).unwrap();
            let img = decode(data, (w, h), exif_orientation(data)).unwrap();
            [(2, h / 2), (w / 2, 2), (w - 3, h / 2), (w / 2, h - 3)]
                .map(|(x, y)| img.pixel(x, y).unwrap().red() > 110)
        };
        assert!(edges(&photo)[0] && !edges(&photo)[2]);
        // 3 = vzhůru nohama, 6 = otočit o 90° doprava, 8 = doleva
        for (orientation, size, red) in [
            (3, (80, 40), 2),
            (6, (40, 80), 1),
            (8, (40, 80), 3),
            (5, (40, 80), 1),
            (7, (40, 80), 3),
        ] {
            let turned = with_orientation(&photo, orientation);
            assert_eq!(printable_size(&turned), Some(size), "{orientation}");
            let out = for_print(turned, FULL_PAGE, false);
            // otočí se obrazová data, hlavička už natočení nemá
            assert_eq!(exif_orientation(&out), 1);
            assert_eq!(printable_size(&out), Some(size), "{orientation}");
            let edges = edges(&out);
            assert!(
                edges[red] && !edges[(red + 2) % 4],
                "{orientation}: {edges:?}"
            );
        }
    }

    #[test]
    fn image_fits_its_place_on_the_page() {
        // portrét 130 × 165 bodů při 300 DPI
        let small = for_print(jpeg(4000, 3000), (130.0, 165.0), false);
        assert_eq!(printable_size(&small), Some((406, 305)));
        // malý obrázek se nezvětšuje
        let data = jpeg(200, 100);
        assert_eq!(for_print(data.clone(), (130.0, 165.0), false), data);
        assert!(printed_bytes(9_000_000, (4000, 3000), (130.0, 165.0), false) < 40_000);
        assert_eq!(printed_bytes(900, (4000, 3000), FULL_PAGE, false), 900);
    }

    #[test]
    fn compact_scan_keeps_its_resolution() {
        let scan = png(2000, 1200);
        let (full, compact) = (
            for_print(scan.clone(), FULL_PAGE, false),
            for_print(scan, FULL_PAGE, true),
        );
        assert_eq!(printable_size(&compact), printable_size(&full));
        assert!(compact.len() * 4 < full.len() * 3);
        // snímek, který se nezmenšuje, se také uloží úsporně, ale podruhé už ne
        let again = for_print(full, FULL_PAGE, true);
        assert_eq!(printable_size(&again), Some((1540, 924)));
        assert_eq!(for_print(again.clone(), FULL_PAGE, true), again);
        // portrétů a fotek se úspora netýká
        let photo = png(300, 200);
        let place = (130.0, 165.0);
        assert_eq!(
            for_print(photo.clone(), place, true),
            for_print(photo, place, false)
        );
    }
}
