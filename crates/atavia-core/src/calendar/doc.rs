//! Jednoduché vícestránkové dokumenty do PDF (seznamy, tabulky, grafy):
//! obsah se rozloží na stránky A4 tak, aby se řádky nedělily, každá stránka se
//! vykreslí jako SVG stejným písmem jako stromy a sloučí do jednoho PDF.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use krilla::Document;
use krilla::geom::Size;
use krilla::page::PageSettings;
use krilla_svg::{SurfaceExt, SvgSettings};
use serde::{Deserialize, Serialize};

use crate::sources::ImageFrame;

use crate::render::{FONT_FAMILY, RenderError};

use super::metrics;

const FONT_REGULAR: &[u8] = include_bytes!("../../fonts/NotoSans-Regular.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../../fonts/NotoSans-Bold.ttf");

/// A4 v pixelech SVG (1/96 palce).
const A4: (f32, f32) = (793.7, 1122.5);
const MARGIN: f32 = 48.0;
const FOOTER: f32 = 26.0;
const LINE: f32 = 1.35;
const PAD: f32 = 4.0;
/// Kolikrát je větší písmo textu ke čtení (`PdfDocument::reading`): z 10 px (7,5 bodu) na 10 bodů.
const READING: f32 = 4.0 / 3.0;
/// Velikost písma menšího nadpisu a poznámky.
const SUBHEADING: f32 = 10.5;
const SUBHEADING_GAP: f32 = 5.0;
const NOTE: f32 = 8.5;
/// Malý výřez se zvětší nejvýš na 72 DPI, ať není rozmazaný.
const MAX_SCAN_SCALE: f32 = 4.0 / 3.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Column {
    pub title: String,
    /// Poměrná šířka sloupce.
    #[serde(default = "one")]
    pub width: f32,
    /// Zarovnat doprava (čísla).
    #[serde(default)]
    pub right: bool,
}

fn one() -> f32 {
    1.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bar {
    pub label: String,
    pub value: f64,
    /// Popisek hodnoty (např. „12 (8 %)“).
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Heading {
        text: String,
    },
    Text {
        text: String,
    },
    /// Menší šedý text (poznámka).
    Note {
        text: String,
    },
    Gap,
    Table {
        columns: Vec<Column>,
        rows: Vec<Vec<String>>,
    },
    /// Vodorovný sloupcový graf.
    Bars {
        bars: Vec<Bar>,
        /// Hodnota pruhu přes celou šířku; bez ní nejvyšší z hodnot.
        #[serde(default)]
        max: Option<f64>,
    },
    /// Místo v dokumentu, na jehož stránku odkazují značky [`page_mark`]; patří před nadpis.
    Anchor {
        id: i64,
    },
    /// Velký nadpis oddílu s čarou (písmeno abecedy).
    Section {
        text: String,
    },
    /// Konec stránky.
    PageBreak,
    /// Řada obrázků z rodokmenu (`media:ID`) ve čtvercích o straně `size` px,
    /// zarovnaných vlevo; co se nevejde na řádek, pokračuje na dalším.
    Photos {
        media: Vec<i64>,
        #[serde(default = "photo_size")]
        size: f32,
    },
    /// Obrázek z rodokmenu (`media:ID`) u pravého okraje; následující texty a poznámky
    /// ho obtékají zleva, ostatní bloky začnou až pod ním.
    Portrait {
        media: i64,
        width: f32,
        height: f32,
    },
    /// Menší nadpis uvnitř kapitoly.
    Subheading {
        text: String,
    },
    /// Snímek dokumentu přes šířku stránky (`width` a `height` jsou jeho rozměry v bodech),
    /// nad ním nadpis a pod ním popis; všechno zůstane na jedné stránce. `frame` je
    /// označená část, která se na celém snímku orámuje červeně.
    Scan {
        title: String,
        media: i64,
        width: u32,
        height: u32,
        caption: Vec<String>,
        #[serde(default)]
        frame: Option<ImageFrame>,
    },
    /// Odkaz na snímek vytištěný dřív (`Scan` se stejným `media`); `{page}` v textu
    /// nahradí číslo jeho stránky.
    ScanRef {
        title: String,
        media: i64,
        text: String,
    },
}

fn photo_size() -> f32 {
    120.0
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PdfDocument {
    pub title: String,
    pub subtitle: String,
    pub landscape: bool,
    /// Souvislý text ke čtení (kniha, životopis): větší písmo než v tabulkách a přehledech.
    pub reading: bool,
    pub blocks: Vec<Block>,
    /// Obrázky, které nejsou celým médiem (označená část snímku): v blocích a v SVG mají
    /// záporné číslo, tady je, z čeho se vyrobí.
    pub crops: Vec<ScanCrop>,
}

/// Obrázek dokumentu vyříznutý z média.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScanCrop {
    /// Číslo použité v bloku (`media`), vždy záporné.
    pub key: i64,
    pub media: i64,
    /// `None` = celý obrázek (na stránce s rámečkem jiného zápisu).
    pub frame: Option<ImageFrame>,
}

/// Hranice značky v textu: znaky, které se v běžném textu vyskytovat nesmějí.
const MARK: (char, char) = ('\u{FDD0}', '\u{FDD1}');

/// Značka v textu, kterou rozložení nahradí stránkou bloku [`Block::Anchor`] („s. 214“).
/// Na řádku má předem dané místo, stránky se proto rozkládají jen jednou.
pub(crate) fn page_mark(id: i64) -> String {
    format!("{}{id}{}", MARK.0, MARK.1)
}

/// Doplní do textu čísla stránek; `missing` je místo čísla stránky, která v dokumentu není.
fn resolve_marks(text: &str, pages: &HashMap<i64, usize>, missing: &str) -> String {
    let mut parts = text.split(MARK.0);
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let (id, rest) = part.split_once(MARK.1).unwrap_or(("", part));
        let page = id.parse().ok().and_then(|id| pages.get(&id));
        let page = page.map_or(missing.into(), usize::to_string);
        out.push_str(&esc(&tr!("pdf.on_page", page = page)));
        out.push_str(rest);
    }
    out
}

/// Obrázky na stránkách a největší místo (šířka, výška v bodech stránky), do kterého se kreslí.
pub fn page_images(pages: &[String]) -> BTreeMap<i64, (f32, f32)> {
    let mut out: BTreeMap<i64, (f32, f32)> = BTreeMap::new();
    for tag in pages
        .iter()
        .flat_map(|svg| svg.split("<image href=\"media:").skip(1))
    {
        let tag = tag.split('>').next().unwrap_or(tag);
        let number = |key: &str| -> f32 {
            let value = tag.split(key).nth(1).and_then(|v| v.split('"').next());
            value.and_then(|v| v.parse().ok()).unwrap_or(0.0)
        };
        let Some(id) = tag.split('"').next().and_then(|id| id.parse().ok()) else {
            continue;
        };
        let size = out.entry(id).or_default();
        size.0 = size.0.max(number(" width=\""));
        size.1 = size.1.max(number(" height=\""));
    }
    out
}

fn char_width(c: char, bold: bool) -> f32 {
    let table = if bold {
        metrics::BOLD
    } else {
        metrics::REGULAR
    };
    match table.binary_search_by_key(&c, |(ch, _)| *ch) {
        Ok(i) => table[i].1 as f32,
        Err(_) if c.is_whitespace() => 260.0,
        Err(_) => 600.0,
    }
}

/// Odhad šířky textu v pixelech.
pub fn text_width(s: &str, size: f32, bold: bool) -> f32 {
    let mut mark = false;
    let width = |c: char| {
        if c == MARK.0 {
            mark = true;
            // místo pro čtyřmístné číslo stránky
            let widest = tr!("pdf.on_page", page = "0000");
            return widest.chars().map(|c| char_width(c, bold)).sum();
        }
        let inside = mark;
        mark &= c != MARK.1;
        if inside { 0.0 } else { char_width(c, bold) }
    };
    s.chars().map(width).sum::<f32>() * size / 1000.0
}

/// Zalomí text do řádků široké nejvýše `max` (dlouhá slova rozdělí).
pub fn wrap(text: &str, max: f32, size: f32, bold: bool) -> Vec<String> {
    wrap_by(text, |_| max, size, bold)
}

/// Jako `wrap`, ale šířku každého řádku určí `width` podle jeho pořadí (od nuly).
fn wrap_by(text: &str, width: impl Fn(usize) -> f32, size: f32, bold: bool) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        // pevná mezera slova spojuje („(*\u{a0}1839)“)
        let space = |c: char| c.is_whitespace() && c != '\u{a0}';
        for word in para.split(space).filter(|w| !w.is_empty()) {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if text_width(&candidate, size, bold) <= width(lines.len()) {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            // slovo delší než řádek
            let mut part = String::new();
            for c in word.chars() {
                part.push(c);
                if text_width(&part, size, bold) > width(lines.len()) && part.chars().count() > 1 {
                    let last = part.pop().unwrap_or(c);
                    lines.push(std::mem::take(&mut part));
                    part.push(last);
                }
            }
            line = part;
        }
        lines.push(line);
    }
    lines
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

struct Page {
    body: String,
}

fn scaled(size: f32, zoom: f32) -> f32 {
    (size * zoom * 10.0).round() / 10.0
}

struct Layout {
    w: f32,
    h: f32,
    /// Zvětšení písma a mezer mezi řádky a odstavci.
    zoom: f32,
    pages: Vec<Page>,
    y: f32,
    /// Obrázek vpravo, který text obtéká.
    float: Option<Float>,
    /// Kotva čekající na svůj nadpis a stránky, na kterých kotvy jsou (`Block::Anchor`).
    anchor: Option<i64>,
    anchors: HashMap<i64, usize>,
    /// Na které stránce je který snímek (`Block::Scan`).
    scan_pages: HashMap<i64, usize>,
}

struct Float {
    /// O kolik je vedle obrázku řádek kratší (obrázek a mezera).
    inset: f32,
    /// Spodní okraj obrázku i s mezerou pod ním.
    bottom: f32,
}

impl Layout {
    fn content_w(&self) -> f32 {
        self.w - 2.0 * MARGIN
    }
    /// Velikost písma nebo mezery po zvětšení, na desetiny pixelu.
    fn px(&self, size: f32) -> f32 {
        scaled(size, self.zoom)
    }
    fn bottom(&self) -> f32 {
        self.h - MARGIN - FOOTER
    }
    fn new_page(&mut self) {
        self.pages.push(Page {
            body: String::new(),
        });
        self.y = MARGIN;
        self.float = None;
    }
    /// Přejde pod obtékaný obrázek.
    fn clear(&mut self) {
        if let Some(f) = self.float.take() {
            self.y = self.y.max(f.bottom);
        }
    }
    /// Zajistí místo `need` pixelů; jinak začne novou stránku. Vrací, zda se stránkovalo.
    fn ensure(&mut self, need: f32) -> bool {
        if self.y + need > self.bottom() && self.y > MARGIN + 0.5 {
            self.new_page();
            return true;
        }
        false
    }
    fn push(&mut self, s: &str) {
        if let Some(p) = self.pages.last_mut() {
            p.body.push_str(s);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        x: f32,
        top: f32,
        s: &str,
        size: f32,
        bold: bool,
        color: &str,
        anchor_end: bool,
    ) {
        let svg = format!(
            r#"<text x="{x:.1}" y="{:.1}" font-size="{size}" font-weight="{}" fill="{color}"{}>{}</text>"#,
            top + size * 1.02,
            if bold { "bold" } else { "normal" },
            if anchor_end {
                r#" text-anchor="end""#
            } else {
                ""
            },
            esc(s)
        );
        self.push(&svg);
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: &str) {
        self.push(&format!(
            r#"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" fill="{color}"/>"#
        ));
    }
    fn paragraph(&mut self, text: &str, size: f32, bold: bool, color: &str) {
        let lh = size * LINE;
        let (full, y, page_bottom) = (self.content_w(), self.y, self.bottom());
        let float = self.float.as_ref().map(|f| (f.inset, f.bottom));
        let width = |i: usize| match float {
            // řádek vedle obrázku; co se nevejde na stránku, bude na další už bez něj
            Some((inset, bottom))
                if y + i as f32 * lh < bottom && y + (i + 1) as f32 * lh <= page_bottom =>
            {
                full - inset
            }
            _ => full,
        };
        for line in wrap_by(text, width, size, bold) {
            self.ensure(lh);
            self.text(MARGIN, self.y, &line, size, bold, color, false);
            self.y += lh;
        }
    }

    fn table(&mut self, columns: &[Column], rows: &[Vec<String>]) {
        let size = self.px(9.0);
        let lh = size * LINE;
        let total: f32 = columns.iter().map(|c| c.width.max(0.01)).sum();
        let widths: Vec<f32> = columns
            .iter()
            .map(|c| c.width.max(0.01) / total * self.content_w())
            .collect();
        let header = |l: &mut Layout| {
            let lines: Vec<Vec<String>> = columns
                .iter()
                .zip(&widths)
                .map(|(c, w)| wrap(&c.title, w - 2.0 * PAD, size, true))
                .collect();
            let n = lines.iter().map(Vec::len).max().unwrap_or(1) as f32;
            let h = n * lh + 2.0 * PAD;
            let cw = l.content_w();
            l.rect(MARGIN, l.y, cw, h, "#e8ecef");
            let mut x = MARGIN;
            for ((c, w), ls) in columns.iter().zip(&widths).zip(&lines) {
                for (i, line) in ls.iter().enumerate() {
                    let tx = if c.right { x + w - PAD } else { x + PAD };
                    let top = l.y + PAD + i as f32 * lh;
                    l.text(tx, top, line, size, true, "#222", c.right);
                }
                x += w;
            }
            l.y += h;
        };
        self.ensure(3.0 * lh + 4.0 * PAD);
        let top = self.y;
        header(self);
        // řádek tabulky vyšší než stránka (dlouhá poznámka) pokračuje na další
        let room = self.bottom() - MARGIN - (self.y - top) - PAD;
        let most = ((room / lh) as usize).max(1);
        for (ri, row) in rows.iter().enumerate() {
            let lines: Vec<Vec<String>> = widths
                .iter()
                .enumerate()
                .map(|(i, w)| {
                    wrap(
                        row.get(i).map(String::as_str).unwrap_or(""),
                        w - 2.0 * PAD,
                        size,
                        false,
                    )
                })
                .collect();
            let n = lines.iter().map(Vec::len).max().unwrap_or(1);
            for from in (0..n).step_by(most) {
                let h = (n - from).min(most) as f32 * lh + PAD;
                if self.ensure(h) {
                    header(self);
                }
                if ri % 2 == 1 {
                    let cw = self.content_w();
                    self.rect(MARGIN, self.y, cw, h, "#f6f7f8");
                }
                let mut x = MARGIN;
                for ((c, w), ls) in columns.iter().zip(&widths).zip(&lines) {
                    for (i, line) in ls.iter().skip(from).take(most).enumerate() {
                        let tx = if c.right { x + w - PAD } else { x + PAD };
                        let top = self.y + PAD / 2.0 + i as f32 * lh;
                        self.text(tx, top, line, size, false, "#111", c.right);
                    }
                    x += w;
                }
                self.y += h;
            }
        }
    }

    fn photos(&mut self, media: &[i64], size: f32) {
        let size = size.clamp(20.0, self.content_w());
        let gap = 8.0;
        let per_row = (((self.content_w() + gap) / (size + gap)).floor() as usize).max(1);
        for row in media.chunks(per_row) {
            self.ensure(size + gap);
            let mut x = MARGIN;
            for id in row {
                self.push(&format!(
                    r#"<image href="media:{id}" x="{x:.1}" y="{:.1}" width="{size:.1}" height="{size:.1}" preserveAspectRatio="xMinYMin meet"/>"#,
                    self.y
                ));
                x += size + gap;
            }
            self.y += size + gap;
        }
    }

    fn portrait(&mut self, media: i64, width: f32, height: f32) {
        const SPACE: f32 = 14.0;
        self.ensure(height);
        let x = self.w - MARGIN - width;
        // první řádek textu má nad písmem mezeru, obrázek se zarovná s písmem
        let y = self.y + 2.0;
        self.push(&format!(
            r#"<image href="media:{media}" x="{x:.1}" y="{y:.1}" width="{width:.1}" height="{height:.1}" preserveAspectRatio="xMaxYMin meet"/>"#
        ));
        self.float = Some(Float {
            inset: width + SPACE,
            bottom: y + height + 6.0,
        });
    }

    fn subheading(&mut self, text: &str) {
        let size = self.px(SUBHEADING);
        self.ensure(3.0 * size * LINE);
        if self.y > MARGIN + 0.5 {
            self.y += self.px(SUBHEADING_GAP);
        }
        self.paragraph(text, size, true, "#1d3b5a");
        self.y += self.px(3.0);
    }

    fn scan(
        &mut self,
        title: &str,
        media: i64,
        (width, height): (u32, u32),
        caption: &[String],
        frame: Option<ImageFrame>,
    ) {
        let full = self.content_w();
        let note = self.px(NOTE);
        let lines = |text: &str, size: f32, bold: bool| {
            wrap(text, full, size, bold).len() as f32 * size * LINE
        };
        let above = if title.is_empty() {
            0.0
        } else {
            lines(title, self.px(SUBHEADING), true) + self.px(3.0) + self.px(SUBHEADING_GAP)
        };
        let below = 4.0 + caption.iter().map(|c| lines(c, note, false)).sum::<f32>();
        // hodně dlouhý popis obrázek nezmenší pod půl stránky, raději přeteče na další
        let page = self.bottom() - MARGIN;
        let room = (page - above - below).max(page / 2.0);
        let (w, h) = (width.max(1) as f32, height.max(1) as f32);
        let scale = (full / w).min(room / h).min(MAX_SCAN_SCALE);
        let (w, h) = (w * scale, h * scale);
        self.ensure(above + h + below);
        if !title.is_empty() {
            self.subheading(title);
        }
        self.scan_pages.insert(media, self.pages.len());
        self.push(&format!(
            r#"<image href="media:{media}" x="{MARGIN:.1}" y="{:.1}" width="{w:.1}" height="{h:.1}" preserveAspectRatio="xMinYMin meet"/>"#,
            self.y
        ));
        if let Some(f) = frame {
            let part = |v: u32, full: f32| v as f32 / 1_000_000.0 * full;
            self.push(&format!(
                r##"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="none" stroke="#d3222a" stroke-width="2"/>"##,
                MARGIN + part(f.left, w),
                self.y + part(f.top, h),
                part(f.width, w),
                part(f.height, h)
            ));
        }
        self.y += h + 4.0;
        for line in caption {
            self.paragraph(line, note, false, "#666");
        }
    }

    fn bars(&mut self, bars: &[Bar], max: Option<f64>) {
        let size = self.px(9.0);
        let h = size * LINE + 3.0;
        let max = max.unwrap_or_else(|| bars.iter().map(|b| b.value).fold(0.0, f64::max));
        let label_w = self.content_w() * 0.3;
        let value_w = self.px(70.0);
        let bar_w = self.content_w() - label_w - value_w;
        for b in bars {
            self.ensure(h);
            let label = wrap(&b.label, label_w - PAD, size, false)
                .into_iter()
                .next()
                .unwrap_or_default();
            self.text(MARGIN, self.y + 1.0, &label, size, false, "#111", false);
            let w = if max > 0.0 {
                (b.value / max) as f32 * bar_w
            } else {
                0.0
            };
            if w > 0.0 {
                self.rect(
                    MARGIN + label_w,
                    self.y + 2.0,
                    w.max(1.0),
                    h - 5.0,
                    "#4a7fb5",
                );
            }
            self.text(
                MARGIN + label_w + bar_w + value_w,
                self.y + 1.0,
                &b.text,
                size,
                false,
                "#333",
                true,
            );
            self.y += h;
        }
    }
}

/// Výška nadpisu osoby a nadpisu oddílu.
const HEADING: f32 = 13.0 * LINE + 4.0;
const SECTION: f32 = 22.0 * LINE + 8.0;

/// Kolik místa potřebuje začátek dalších bloků, aby nadpis nezůstal sám na konci stránky.
fn need(next: &[Block], zoom: f32) -> f32 {
    match next.first() {
        Some(Block::Anchor { .. }) => need(&next[1..], zoom),
        Some(Block::Heading { .. }) => (8.0 + HEADING) * zoom + need(&next[1..], zoom),
        Some(Block::Table { .. }) => 9.0 * LINE * 3.0 * zoom + 4.0 * PAD,
        Some(Block::Bars { .. }) | Some(Block::Text { .. }) => 9.0 * LINE * 2.0 * zoom,
        Some(Block::Photos { size, .. }) => size + 8.0,
        Some(Block::Portrait { height, .. }) => *height,
        _ => 0.0,
    }
}

/// Rozloží dokument na stránky; vrací SVG jednotlivých stránek.
pub fn layout_pages(doc: &PdfDocument) -> Vec<String> {
    layout(doc, true)
}

/// Jako [`layout_pages`] pro začátek delšího dokumentu (náhled): počet stránek celku ani
/// čísla dalších stránek se ještě neznají, v zápatí je proto jen číslo stránky a u odkazu „…“.
pub fn layout_beginning(doc: &PdfDocument) -> Vec<String> {
    layout(doc, false)
}

fn layout(doc: &PdfDocument, whole: bool) -> Vec<String> {
    let (w, h) = if doc.landscape { (A4.1, A4.0) } else { A4 };
    let zoom = if doc.reading { READING } else { 1.0 };
    let px = |size: f32| scaled(size, zoom);
    let mut l = Layout {
        w,
        h,
        zoom,
        pages: Vec::new(),
        y: MARGIN,
        float: None,
        anchor: None,
        anchors: HashMap::new(),
        scan_pages: HashMap::new(),
    };
    l.new_page();
    if !doc.title.is_empty() {
        l.paragraph(&doc.title, px(18.0), true, "#111");
    }
    if !doc.subtitle.is_empty() {
        l.paragraph(&doc.subtitle, px(10.0), false, "#666");
    }
    if !doc.title.is_empty() || !doc.subtitle.is_empty() {
        l.y += px(10.0);
    }
    for (i, b) in doc.blocks.iter().enumerate() {
        let rest = &doc.blocks[i + 1..];
        if !matches!(b, Block::Text { .. } | Block::Note { .. } | Block::Gap) {
            l.clear();
        }
        match b {
            Block::Heading { text } => {
                l.y += if l.y > MARGIN + 1.0 { px(8.0) } else { 0.0 };
                l.ensure(HEADING * zoom + need(rest, zoom));
                if let Some(id) = l.anchor.take() {
                    l.anchors.insert(id, l.pages.len());
                }
                l.paragraph(text, px(13.0), true, "#1d3b5a");
                l.y += px(3.0);
            }
            Block::Text { text } => l.paragraph(text, px(10.0), false, "#111"),
            Block::Note { text } => l.paragraph(text, px(NOTE), false, "#666"),
            Block::Gap => l.y += px(8.0),
            Block::Table { columns, rows } => {
                l.table(columns, rows);
                l.y += px(6.0);
            }
            Block::Bars { bars, max } => {
                l.bars(bars, *max);
                l.y += px(6.0);
            }
            Block::Photos { media, size } => l.photos(media, *size),
            Block::Portrait {
                media,
                width,
                height,
            } => l.portrait(*media, *width, *height),
            Block::Subheading { text } => l.subheading(text),
            Block::Scan {
                title,
                media,
                width,
                height,
                caption,
                frame,
            } => l.scan(title, *media, (*width, *height), caption, *frame),
            Block::ScanRef { title, media, text } => {
                if !title.is_empty() {
                    l.subheading(title);
                }
                let page = l.scan_pages.get(media).map(usize::to_string);
                let text = text.replace("{page}", page.as_deref().unwrap_or("?"));
                l.paragraph(&text, px(NOTE), false, "#666");
            }
            Block::Anchor { id } => l.anchor = Some(*id),
            Block::Section { text } => {
                l.y += if l.y > MARGIN + 1.0 { px(16.0) } else { 0.0 };
                l.ensure(SECTION * zoom + need(rest, zoom));
                l.paragraph(text, px(22.0), true, "#1d3b5a");
                let (y, w) = (l.y + 2.0, l.content_w());
                l.rect(MARGIN, y, w, 0.8, "#c3cdd6");
                l.y += px(8.0);
            }
            Block::PageBreak => {
                if l.y > MARGIN + 0.5 {
                    l.new_page();
                }
            }
        }
    }
    let total = l.pages.len();
    l.pages
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (fy, small) = (h - MARGIN - 10.0, px(8.0));
            let number = if whole {
                tr!("pdf.page_of", page = i + 1, total = total)
            } else {
                (i + 1).to_string()
            };
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="{FONT_FAMILY}"><rect width="{w}" height="{h}" fill="#fff"/>{}<line x1="{MARGIN}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="#ccc" stroke-width="0.6"/><text x="{MARGIN}" y="{fy:.1}" font-size="{small}" fill="#888">{}</text><text x="{:.1}" y="{fy:.1}" font-size="{small}" fill="#888" text-anchor="end">{}</text></svg>"##,
                resolve_marks(&p.body, &l.anchors, if whole { "?" } else { "…" }),
                fy - px(11.0),
                w - MARGIN,
                fy - px(11.0),
                esc(&doc.title),
                w - MARGIN,
                esc(&number),
            )
        })
        .collect()
}

/// Vytvoří PDF z dokumentu.
pub fn document_pdf(doc: &PdfDocument) -> Result<Vec<u8>, RenderError> {
    let mut opt = usvg::Options {
        font_family: FONT_FAMILY.to_owned(),
        ..Default::default()
    };
    {
        let db = opt.fontdb_mut();
        db.load_font_data(FONT_REGULAR.to_vec());
        db.load_font_data(FONT_BOLD.to_vec());
        db.set_sans_serif_family(FONT_FAMILY);
    }
    let fontdb = Arc::clone(&opt.fontdb);
    let mut pdf = Document::new();
    pdf.set_metadata(
        krilla::metadata::Metadata::new()
            .title(doc.title.clone())
            .creator("Atavia 2".to_owned()),
    );
    for svg in layout_pages(doc) {
        let mut o = usvg::Options {
            font_family: FONT_FAMILY.to_owned(),
            ..Default::default()
        };
        o.fontdb = Arc::clone(&fontdb);
        let tree = usvg::Tree::from_str(&svg, &o).map_err(|e| RenderError::Svg(e.to_string()))?;
        // pixely SVG na body PDF
        let (w, h) = (tree.size().width() * 0.75, tree.size().height() * 0.75);
        let size = Size::from_wh(w, h).ok_or_else(|| RenderError::Pdf("prázdná stránka".into()))?;
        let mut page = pdf.start_page_with(PageSettings::new(size));
        let mut surface = page.surface();
        surface.draw_svg(&tree, size, SvgSettings::default());
        surface.finish();
        page.finish();
    }
    pdf.finish().map_err(|e| RenderError::Pdf(format!("{e:?}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_and_measures() {
        assert!(text_width("WWW", 10.0, false) > text_width("iii", 10.0, false));
        let lines = wrap("Josef Novák z Horní Dolní u Brna", 60.0, 10.0, false);
        assert!(lines.len() > 1);
        for l in &lines {
            assert!(text_width(l, 10.0, false) <= 60.0 || !l.contains(' '));
        }
    }

    /// Řádky stránky jako (x, y, text).
    fn text_lines(page: &str) -> Vec<(f32, f32, String)> {
        let number = |s: &str, key: &str| -> f32 {
            let rest = s.split(&format!("{key}=\"")).nth(1).unwrap();
            rest.split('"').next().unwrap().parse().unwrap()
        };
        page.split("<text ")
            .skip(1)
            .map(|t| {
                let text = t.split('>').nth(1).unwrap().split('<').next().unwrap();
                (number(t, "x"), number(t, "y"), text.to_string())
            })
            .collect()
    }

    #[test]
    fn tall_table_row_continues_on_next_page() {
        let note: Vec<String> = (0..150).map(|i| format!("radek{i}")).collect();
        let pages = layout_pages(&PdfDocument {
            blocks: vec![Block::Table {
                columns: vec![Column {
                    title: "Podrobnosti".into(),
                    width: 1.0,
                    right: false,
                }],
                rows: vec![vec![note.join("\n")], vec!["konec".into()]],
            }],
            ..PdfDocument::default()
        });
        let lines: Vec<_> = pages.iter().flat_map(|p| text_lines(p)).collect();
        for text in note.iter().map(String::as_str).chain(["konec"]) {
            let found: Vec<_> = lines.iter().filter(|l| l.2 == text).collect();
            assert_eq!(found.len(), 1, "{text}");
            assert!(found[0].1 < A4.1 - MARGIN, "{text}: {}", found[0].1);
        }
    }

    #[test]
    fn text_flows_around_portrait() {
        let long = "slovo ".repeat(700);
        let doc = PdfDocument {
            blocks: vec![
                Block::Portrait {
                    media: 7,
                    width: 100.0,
                    height: 150.0,
                },
                Block::Text { text: long },
            ],
            ..Default::default()
        };
        let pages = layout_pages(&doc);
        assert_eq!(pages.len(), 1);
        assert!(
            pages[0].contains(r#"href="media:7" x="645.7""#),
            "{}",
            pages[0]
        );
        let (mut beside, mut under) = (0, 0);
        for (x, y, text) in text_lines(&pages[0]) {
            if !text.starts_with("slovo") {
                continue;
            }
            let right = x + text_width(&text, 10.0, false);
            if y < MARGIN + 150.0 {
                beside += 1;
                assert!(right < 645.7 - 10.0, "{y}: {right}");
            } else if right > 700.0 {
                under += 1;
            }
        }
        assert!(beside > 5 && under > 5, "{beside} {under}");
    }

    #[test]
    fn next_heading_starts_below_portrait() {
        let portrait = || Block::Portrait {
            media: 7,
            width: 100.0,
            height: 150.0,
        };
        let heading = |t: &str| Block::Heading { text: t.into() };
        let mut blocks = Vec::new();
        for i in 0..20 {
            blocks.extend([
                heading(&format!("Osoba {i}")),
                portrait(),
                Block::Text {
                    text: "Krátký text.".into(),
                },
            ]);
        }
        let pages = layout_pages(&PdfDocument {
            blocks,
            ..Default::default()
        });
        assert!(pages.len() >= 3);
        for page in &pages {
            let tops: Vec<f32> = text_lines(page)
                .into_iter()
                .filter(|(_, _, t)| t.starts_with("Osoba"))
                .map(|(_, y, _)| y)
                .collect();
            assert!(!tops.is_empty());
            // nadpis je vždy na stránce se svým portrétem a portréty se nepřekrývají
            assert_eq!(page.matches("<image").count(), tops.len());
            assert!(tops.windows(2).all(|w| w[1] - w[0] > 150.0), "{tops:?}");
            assert!(tops.iter().all(|y| y + 150.0 < A4.1 - MARGIN), "{tops:?}");
        }
    }

    #[test]
    fn scans_fit_the_page_and_are_referenced() {
        let scan = |media, width, height, lines: usize| Block::Scan {
            title: format!("Snímek {media}"),
            media,
            width,
            height,
            caption: vec!["popis".into(); lines],
            frame: None,
        };
        let doc = PdfDocument {
            blocks: vec![
                scan(1, 6000, 3000, 2),
                scan(2, 2000, 9000, 2),
                scan(3, 90, 30, 1),
                scan(4, 1000, 1400, 90),
                Block::ScanRef {
                    title: String::new(),
                    media: 2,
                    text: "strana {page}".into(),
                },
            ],
            ..Default::default()
        };
        let pages = layout_pages(&doc);
        let image = |media: i64| {
            let (page, tag) = pages
                .iter()
                .enumerate()
                .find_map(|(i, p)| {
                    p.split("<image ")
                        .find(|t| t.starts_with(&format!("href=\"media:{media}\"")))
                        .map(|t| (i + 1, t.to_string()))
                })
                .unwrap();
            let number = |key: &str| -> f32 {
                let rest = tag.split(&format!(" {key}=\"")).nth(1).unwrap();
                rest.split('"').next().unwrap().parse().unwrap()
            };
            (page, number("y"), number("width"), number("height"))
        };
        let bottom = A4.1 - MARGIN - FOOTER;
        // široký přes celou šířku, vysoký na výšku stránky i s popisem, malý se moc nezvětší
        let (page, _, w, h) = image(1);
        assert!(page == 1 && (w - 697.7).abs() < 0.2 && (h - w / 2.0).abs() < 0.2);
        let (page, y, _, h) = image(2);
        assert!(page == 2 && h > 900.0 && y + h + 2.0 * NOTE * LINE <= bottom + 0.2);
        assert_eq!(image(3).2, 120.0);
        // popis delší než stránka: obrázek zůstane čitelný a popis pokračuje dál
        assert!(image(4).3 > 480.0);
        assert!(pages.len() > image(4).0);
        assert!(pages.last().unwrap().contains("strana 2"));
    }

    #[test]
    fn long_tables_span_pages_with_footer() {
        let doc = PdfDocument {
            title: "Seznam <osob>".into(),
            blocks: vec![
                Block::Heading {
                    text: "Generace rodičů".into(),
                },
                Block::Table {
                    columns: vec![
                        Column {
                            title: "Jméno".into(),
                            width: 3.0,
                            right: false,
                        },
                        Column {
                            title: "Narození".into(),
                            width: 1.0,
                            right: true,
                        },
                    ],
                    rows: (0..200)
                        .map(|i| vec![format!("Osoba {i}"), "1.1.1900".into()])
                        .collect(),
                },
            ],
            ..Default::default()
        };
        let pages = layout_pages(&doc);
        assert!(pages.len() >= 3);
        assert!(pages[0].contains("Seznam &lt;osob&gt;"));
        assert!(pages[1].contains("Strana 2 z"));
        // hlavička tabulky se opakuje na každé stránce
        assert!(pages.iter().all(|p| p.contains(">Jméno<")));
        let pdf = document_pdf(&doc).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
    }

    #[test]
    fn reading_text_is_ten_points() {
        let doc = |reading| PdfDocument {
            title: "Kniha".into(),
            reading,
            blocks: vec![
                Block::Heading {
                    text: "Osoba".into(),
                },
                Block::Text {
                    text: "slovo ".repeat(900),
                },
                Block::Note {
                    text: "poznámka".into(),
                },
            ],
            ..Default::default()
        };
        // přehledy a tabulky zůstávají, jak byly
        let small = layout_pages(&doc(false));
        assert!(small[0].contains(r#"font-size="10""#) && small.len() == 1);
        let pages = layout_pages(&doc(true));
        let all = pages.concat();
        // 13,3 px = 10 bodů, nadpis 13 bodů, poznámka 8,5 bodu
        for size in ["13.3", "17.3", "11.3"] {
            assert!(all.contains(&format!(r#"font-size="{size}""#)), "{size}");
        }
        assert!(!all.contains(r#"font-size="10""#));
        // řádky se vejdou na šířku i nad zápatí
        for page in &pages {
            let lines = text_lines(page);
            for (x, y, text) in lines.iter().filter(|l| l.2.starts_with("slovo")) {
                assert!(x + text_width(text, 13.3, false) <= A4.0 - MARGIN + 0.1);
                assert!(*y <= A4.1 - MARGIN - FOOTER);
            }
        }
    }
}
