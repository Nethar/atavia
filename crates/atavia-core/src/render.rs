//! Tisk a export: převod SVG (např. stromu z uživatelského rozhraní) do PDF
//! nebo PNG. Písmo Noto Sans je součástí programu, takže výsledek vypadá
//! stejně na všech systémech.
//!
//! Obrázky se v SVG odkazují jako `href="media:ID"` a jejich obsah dodá
//! volající (z rodokmenu); jiné soubory ani adresy se nenačítají.

use std::sync::Arc;

use krilla::Document;
use krilla::geom::{PathBuilder, Point, Rect, Size, Transform};
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule};
use krilla::text::{Font, TextDirection};
use krilla_svg::{SurfaceExt, SvgSettings};
use serde::{Deserialize, Serialize};
use usvg::{ImageHrefResolver, ImageKind};

const FONT_REGULAR: &[u8] = include_bytes!("../fonts/NotoSans-Regular.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../fonts/NotoSans-Bold.ttf");
/// Značky, které Noto Sans nemá (⚭ sňatek, ✝ úmrtí, ♂ ♀, ★ …): výběr z DejaVu Sans.
/// Text v SVG je dál v Noto Sans, chybějící znak se vezme odsud.
const FONT_SYMBOLS: &[u8] = include_bytes!("../fonts/AtaviaSymbols.ttf");
/// Rodina písma, kterou má SVG používat.
pub const FONT_FAMILY: &str = "Noto Sans";

/// Body (1/72 palce) na milimetr.
const PT_PER_MM: f32 = 72.0 / 25.4;
/// SVG pixel (1/96 palce) v bodech; měřítko 100 % odpovídá velikosti na obrazovce.
const PT_PER_PX: f32 = 0.75;
/// Největší strana PNG v pixelech, aby export nevyčerpal paměť.
const MAX_PNG_SIDE: f32 = 16_384.0;

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("Neplatné SVG: {0}")]
    Svg(String),
    #[error("PDF se nepodařilo vytvořit: {0}")]
    Pdf(String),
    #[error("Obrázek se nepodařilo vytvořit.")]
    Png,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Paper {
    #[default]
    A4,
    A3,
    A5,
    Letter,
}

impl Paper {
    /// Rozměry na výšku v milimetrech.
    fn size_mm(self) -> (f32, f32) {
        match self {
            Paper::A4 => (210.0, 297.0),
            Paper::A3 => (297.0, 420.0),
            Paper::A5 => (148.0, 210.0),
            Paper::Letter => (215.9, 279.4),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    /// Podle tvaru obsahu.
    #[default]
    Auto,
    Portrait,
    Landscape,
}

/// Jak obsah rozložit na stránky.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageLayout {
    /// Celý obsah zmenšený nebo zvětšený na jednu stránku.
    #[default]
    Fit,
    /// Obsah v daném měřítku (1.0 = jako na obrazovce) rozdělený na více stránek.
    Tiled { scale: f32 },
    /// Jedna stránka přesně velká jako obsah (pro tisk plakátu).
    Poster { scale: f32 },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PdfOptions {
    pub paper: Paper,
    pub orientation: Orientation,
    pub layout: PageLayout,
    /// Okraj stránky v milimetrech (u plakátu kolem obsahu).
    pub margin_mm: f32,
    /// Název dokumentu (metadata PDF).
    pub title: String,
}

/// Načte SVG s vestavěným písmem; obrázky `media:ID` dodá `images`.
fn parse_svg(
    svg: &str,
    images: &(dyn Fn(i64) -> Option<Vec<u8>> + Sync),
) -> Result<usvg::Tree, RenderError> {
    let mut opt = usvg::Options {
        font_family: FONT_FAMILY.to_owned(),
        ..Default::default()
    };
    {
        let db = opt.fontdb_mut();
        db.load_font_data(FONT_REGULAR.to_vec());
        db.load_font_data(FONT_BOLD.to_vec());
        db.load_font_data(FONT_SYMBOLS.to_vec());
        db.set_sans_serif_family(FONT_FAMILY);
        db.set_serif_family(FONT_FAMILY);
    }
    let data_resolver = ImageHrefResolver::default_data_resolver();
    opt.image_href_resolver = ImageHrefResolver {
        resolve_string: Box::new(move |href: &str, opts: &usvg::Options| {
            let id = href.strip_prefix("media:")?.parse().ok()?;
            let bytes = images(id)?;
            data_resolver("text/plain", Arc::new(bytes), opts)
                .filter(|k| !matches!(k, ImageKind::SVG(_)))
        }),
        resolve_data: ImageHrefResolver::default_data_resolver(),
    };
    usvg::Tree::from_str(svg, &opt).map_err(|e| RenderError::Svg(e.to_string()))
}

/// Převede SVG do PDF podle `options`.
pub fn svg_to_pdf(
    svg: &str,
    options: &PdfOptions,
    images: &(dyn Fn(i64) -> Option<Vec<u8>> + Sync),
) -> Result<Vec<u8>, RenderError> {
    let tree = parse_svg(svg, images)?;
    let content = (
        tree.size().width() * PT_PER_PX,
        tree.size().height() * PT_PER_PX,
    );
    // okraj nejvýš 40 % kratší strany papíru, aby na obsah zbylo místo
    let (short, _) = options.paper.size_mm();
    let margin = options.margin_mm.max(0.0).min(short * 0.4) * PT_PER_MM;
    let mut doc = Document::new();
    doc.set_metadata(
        krilla::metadata::Metadata::new()
            .title(options.title.clone())
            .creator("Atavia 2".to_owned()),
    );

    match options.layout {
        PageLayout::Poster { scale } => {
            let scale = scale.clamp(0.05, 20.0);
            let (w, h) = (
                content.0 * scale + 2.0 * margin,
                content.1 * scale + 2.0 * margin,
            );
            // PDF dovoluje stranu nejvýš 14 400 bodů (5 m).
            let fit = (14_400.0 / w.max(h)).min(1.0);
            let page = page_settings(w * fit, h * fit)?;
            let mut page = doc.start_page_with(page);
            let mut surface = page.surface();
            surface.push_transform(&Transform::from_scale(fit, fit));
            draw(
                &mut surface,
                &tree,
                margin,
                margin,
                content.0 * scale,
                content.1 * scale,
            );
            surface.pop();
            surface.finish();
            page.finish();
        }
        PageLayout::Fit => {
            let (pw, ph) = paper_points(options, content.0 > content.1);
            let (aw, ah) = (pw - 2.0 * margin, ph - 2.0 * margin);
            let scale = (aw / content.0).min(ah / content.1);
            let (w, h) = (content.0 * scale, content.1 * scale);
            let mut page = doc.start_page_with(page_settings(pw, ph)?);
            let mut surface = page.surface();
            draw(
                &mut surface,
                &tree,
                margin + (aw - w) / 2.0,
                margin + (ah - h) / 2.0,
                w,
                h,
            );
            surface.finish();
            page.finish();
        }
        PageLayout::Tiled { scale } => {
            let scale = scale.clamp(0.05, 20.0);
            let (w, h) = (content.0 * scale, content.1 * scale);
            let (pw, ph) = paper_points(options, w > h);
            // místo dole na číslo stránky
            let footer = 14.0;
            let (aw, ah) = (pw - 2.0 * margin, ph - 2.0 * margin - footer);
            let (cols, rows) = grid(w, h, aw, ah);
            // celý obsah vystředěný v mřížce stránek
            let off_x = (cols as f32 * aw - w) / 2.0;
            let off_y = (rows as f32 * ah - h) / 2.0;
            let font = Font::new(FONT_REGULAR.to_vec().into(), 0)
                .ok_or_else(|| RenderError::Pdf("písmo".into()))?;
            let total = cols * rows;
            for row in 0..rows {
                for col in 0..cols {
                    let mut page = doc.start_page_with(page_settings(pw, ph)?);
                    let mut surface = page.surface();
                    let mut clip = PathBuilder::new();
                    clip.push_rect(
                        Rect::from_xywh(margin, margin, aw, ah)
                            .ok_or_else(|| RenderError::Pdf("rozměr".into()))?,
                    );
                    let clip = clip
                        .finish()
                        .ok_or_else(|| RenderError::Pdf("rozměr".into()))?;
                    surface.push_clip_path(&clip, &FillRule::NonZero);
                    draw(
                        &mut surface,
                        &tree,
                        margin + off_x - col as f32 * aw,
                        margin + off_y - row as f32 * ah,
                        w,
                        h,
                    );
                    surface.pop();
                    if total > 1 {
                        let label = tr!(
                            "pdf.poster_page",
                            page = row * cols + col + 1,
                            total = total,
                            row = row + 1,
                            col = col + 1
                        );
                        surface.set_fill(Some(Fill {
                            paint: krilla::color::rgb::Color::new(120, 120, 120).into(),
                            ..Default::default()
                        }));
                        surface.draw_text(
                            Point::from_xy(margin, ph - margin - 2.0),
                            font.clone(),
                            8.0,
                            &label,
                            false,
                            TextDirection::Auto,
                        );
                        // ořezové značky rohů pro slepení stránek
                        crop_marks(&mut surface, margin, margin, aw, ah);
                    }
                    surface.finish();
                    page.finish();
                }
            }
        }
    }
    doc.finish().map_err(|e| RenderError::Pdf(format!("{e:?}")))
}

/// Spojí více SVG do jednoho PDF, každé na vlastní stránku přesně jeho
/// velikosti (např. formuláře osob ve velikosti A4).
pub fn svgs_to_pdf(
    pages: &[String],
    title: &str,
    images: &(dyn Fn(i64) -> Option<Vec<u8>> + Sync),
) -> Result<Vec<u8>, RenderError> {
    let mut doc = Document::new();
    doc.set_metadata(
        krilla::metadata::Metadata::new()
            .title(title.to_owned())
            .creator("Atavia 2".to_owned()),
    );
    for svg in pages {
        let tree = parse_svg(svg, images)?;
        let (w, h) = (
            tree.size().width() * PT_PER_PX,
            tree.size().height() * PT_PER_PX,
        );
        let mut page = doc.start_page_with(page_settings(w, h)?);
        let mut surface = page.surface();
        draw(&mut surface, &tree, 0.0, 0.0, w, h);
        surface.finish();
        page.finish();
    }
    doc.finish().map_err(|e| RenderError::Pdf(format!("{e:?}")))
}

/// Počet sloupců a řad stránek pro obsah `w`×`h` a tiskovou plochu `aw`×`ah`.
fn grid(w: f32, h: f32, aw: f32, ah: f32) -> (u32, u32) {
    // drobná tolerance, aby zaokrouhlení nepřidalo prázdnou stránku
    let n = |c: f32, a: f32| ((c - 0.5) / a).ceil().max(1.0) as u32;
    (n(w, aw), n(h, ah))
}

fn paper_points(options: &PdfOptions, wide: bool) -> (f32, f32) {
    let (w, h) = options.paper.size_mm();
    let landscape = match options.orientation {
        Orientation::Auto => wide,
        Orientation::Portrait => false,
        Orientation::Landscape => true,
    };
    let (w, h) = if landscape { (h, w) } else { (w, h) };
    (w * PT_PER_MM, h * PT_PER_MM)
}

fn page_settings(w: f32, h: f32) -> Result<PageSettings, RenderError> {
    let size = Size::from_wh(w, h).ok_or_else(|| RenderError::Pdf("prázdná stránka".into()))?;
    Ok(PageSettings::new(size))
}

fn draw(surface: &mut krilla::surface::Surface, tree: &usvg::Tree, x: f32, y: f32, w: f32, h: f32) {
    let Some(size) = Size::from_wh(w, h) else {
        return;
    };
    surface.push_transform(&Transform::from_translate(x, y));
    surface.draw_svg(tree, size, SvgSettings::default());
    surface.pop();
}

/// Krátké čáry v rozích tiskové plochy.
fn crop_marks(surface: &mut krilla::surface::Surface, x: f32, y: f32, w: f32, h: f32) {
    const LEN: f32 = 8.0;
    const T: f32 = 0.4;
    let mut pb = PathBuilder::new();
    for (cx, cy, dx, dy) in [
        (x, y, 1.0, 1.0),
        (x + w, y, -1.0, 1.0),
        (x, y + h, 1.0, -1.0),
        (x + w, y + h, -1.0, -1.0),
    ] {
        let (hx, hy) = (if dx > 0.0 { cx } else { cx - LEN }, cy - T / 2.0);
        let (vx, vy) = (cx - T / 2.0, if dy > 0.0 { cy } else { cy - LEN });
        if let Some(r) = Rect::from_xywh(hx, hy, LEN, T) {
            pb.push_rect(r);
        }
        if let Some(r) = Rect::from_xywh(vx, vy, T, LEN) {
            pb.push_rect(r);
        }
    }
    if let Some(path) = pb.finish() {
        surface.set_fill(Some(Fill {
            paint: krilla::color::rgb::Color::new(150, 150, 150).into(),
            ..Default::default()
        }));
        surface.draw_path(&path);
    }
}

/// Převede SVG do PNG; `scale` 1.0 = velikost na obrazovce, tj. 96 DPI (zmenší se, je-li
/// obrázek příliš velký). Rozlišení se zapíše do souboru, aby se obrázek tiskl ve správné velikosti.
pub fn svg_to_png(
    svg: &str,
    scale: f32,
    images: &(dyn Fn(i64) -> Option<Vec<u8>> + Sync),
) -> Result<Vec<u8>, RenderError> {
    let tree = parse_svg(svg, images)?;
    let size = tree.size();
    let scale = scale
        .clamp(0.05, 8.0)
        .min(MAX_PNG_SIDE / size.width().max(size.height()));
    let w = (size.width() * scale).ceil() as u32;
    let h = (size.height() * scale).ceil() as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w.max(1), h.max(1)).ok_or(RenderError::Png)?;
    pixmap.fill(resvg::tiny_skia::Color::WHITE);
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let png = pixmap.encode_png().map_err(|_| RenderError::Png)?;
    Ok(with_dpi(png, 96.0 * scale))
}

/// Vloží do PNG blok pHYs s rozlišením (hned za hlavičku IHDR).
fn with_dpi(png: Vec<u8>, dpi: f32) -> Vec<u8> {
    // podpis (8 bajtů) + IHDR (délka 4, typ 4, data 13, CRC 4)
    const AFTER_IHDR: usize = 8 + 25;
    if png.len() < AFTER_IHDR || &png[12..16] != b"IHDR" {
        return png;
    }
    let per_metre = (f64::from(dpi) / 0.0254).round() as u32;
    let mut chunk = Vec::with_capacity(21);
    chunk.extend_from_slice(&9u32.to_be_bytes());
    chunk.extend_from_slice(b"pHYs");
    chunk.extend_from_slice(&per_metre.to_be_bytes());
    chunk.extend_from_slice(&per_metre.to_be_bytes());
    chunk.push(1); // jednotka: metr
    let crc = crc32(&chunk[4..]);
    chunk.extend_from_slice(&crc.to_be_bytes());
    let mut out = Vec::with_capacity(png.len() + chunk.len());
    out.extend_from_slice(&png[..AFTER_IHDR]);
    out.extend_from_slice(&chunk);
    out.extend_from_slice(&png[AFTER_IHDR..]);
    out
}

/// CRC-32 podle specifikace PNG.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="2000" height="600" viewBox="0 0 2000 600">
        <rect x="10" y="10" width="176" height="66" rx="8" fill="#fff" stroke="#888"/>
        <text x="20" y="40" font-family="Noto Sans" font-size="14">Žluťoučký kůň Łódź</text>
        <image href="media:1" x="0" y="100" width="40" height="40"/>
    </svg>"##;

    fn no_images(_: i64) -> Option<Vec<u8>> {
        None
    }

    /// Znaky textu, které písma nemají (vykreslí se jako prázdný obdélník).
    fn missing_glyphs(svg: &str) -> usize {
        fn walk(g: &usvg::Group, n: &mut usize) {
            for node in g.children() {
                match node {
                    usvg::Node::Group(g) => walk(g, n),
                    usvg::Node::Text(t) => {
                        for chunk in t.layouted() {
                            *n += chunk
                                .positioned_glyphs
                                .iter()
                                .filter(|g| g.id.0 == 0)
                                .count();
                        }
                    }
                    _ => {}
                }
            }
        }
        let tree = parse_svg(svg, &no_images).unwrap();
        let mut n = 0;
        walk(tree.root(), &mut n);
        n
    }

    #[test]
    fn genealogy_symbols_have_glyphs() {
        // ⚭ v exportu PDF a PNG býval prázdný obdélník (Noto Sans ho nemá)
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="60">
            <text x="10" y="30" font-family="Noto Sans" font-size="14">⚭ 1920 Praha ✝ 1960 * 1890 † ♂ ♀ ★</text>
            <text x="10" y="50" font-family="Noto Sans" font-weight="bold" font-size="14">Jan ⚭ Marie</text>
        </svg>"##;
        // bez písma AtaviaSymbols jich chybí 6
        assert_eq!(missing_glyphs(svg), 0);
    }

    #[test]
    fn pdf_layouts() {
        let fit = svg_to_pdf(SVG, &PdfOptions::default(), &no_images).unwrap();
        assert!(fit.starts_with(b"%PDF"));
        let tiled = svg_to_pdf(
            SVG,
            &PdfOptions {
                layout: PageLayout::Tiled { scale: 1.0 },
                margin_mm: 10.0,
                ..Default::default()
            },
            &no_images,
        )
        .unwrap();
        assert!(tiled.starts_with(b"%PDF"));
        // 2000 px = 1500 pt; A4 na šířku má tiskovou plochu ~785 pt -> 2 sloupce
        assert_eq!(grid(1500.0, 450.0, 785.0, 500.0), (2, 1));
        assert_eq!(grid(785.0, 500.0, 785.0, 500.0), (1, 1));
        let poster = svg_to_pdf(
            SVG,
            &PdfOptions {
                layout: PageLayout::Poster { scale: 1.0 },
                ..Default::default()
            },
            &no_images,
        )
        .unwrap();
        assert!(poster.starts_with(b"%PDF"));
    }

    #[test]
    fn oversized_margin_still_prints() {
        // okraj větší než polovina papíru (napsaný ručně) nesmí dát prázdnou stránku ani chybu
        let blank = svg_to_pdf(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"/>"#,
            &PdfOptions::default(),
            &no_images,
        )
        .unwrap()
        .len();
        for layout in [PageLayout::Fit, PageLayout::Tiled { scale: 1.0 }] {
            let pdf = svg_to_pdf(
                SVG,
                &PdfOptions {
                    paper: Paper::A5,
                    margin_mm: 120.0,
                    layout,
                    ..Default::default()
                },
                &no_images,
            )
            .unwrap();
            assert!(pdf.len() > blank + 1000, "{layout:?}: obsah chybí");
        }
    }

    #[test]
    fn png_export() {
        let png = svg_to_png(SVG, 1.0, &no_images).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        // 300 DPI: 2000 px na obrazovce = 6250 bodů, rozlišení zapsané v souboru
        let png = svg_to_png(SVG, 300.0 / 96.0, &no_images).unwrap();
        let img = resvg::tiny_skia::Pixmap::decode_png(&png).unwrap();
        assert_eq!((img.width(), img.height()), (6250, 1875));
        let at = png.windows(4).position(|w| w == b"pHYs").unwrap();
        let ppm = u32::from_be_bytes(png[at + 4..at + 8].try_into().unwrap());
        assert_eq!(ppm, 11811); // 300 DPI
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
        assert!(matches!(
            svg_to_pdf("nesmysl", &PdfOptions::default(), &no_images),
            Err(RenderError::Svg(_))
        ));
    }
}
