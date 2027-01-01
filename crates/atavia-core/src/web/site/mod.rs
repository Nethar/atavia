//! Statický web z rodokmenu (náhrada programu Ancestry2HTML).
//!
//! Vznikne složka s HTML stránkami, které fungují bez serveru i bez internetu:
//! úvod, abecední a hierarchický seznam osob, tabulka, stránky osob a svazků,
//! místa, statistika, fotografie, dokumenty a soubory, interaktivní strom
//! a hledání. Výběr osob podle skupin a ochrana soukromí (údaje skryté nikdy,
//! u žijících, nebo vždy).

mod fan;
mod folders;
mod html;
mod lifespan;
mod lock;
mod model;
mod pages;
pub mod privacy;
mod progress;
mod scans;
mod scope;
mod single;
mod size;
mod source_list;
mod stats;
mod target;
mod thumbs;

use std::io::{Cursor, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::model::PersonId;
use crate::store::{Store, StoreError};
use crate::web::data::Selection;

pub use lock::Protection;

pub(crate) use html::{detail_label, parent_label, relation_label};
pub(crate) use pages::capitalize_first;
pub use privacy::{Field, FieldRule, Hide, Privacy, Profile};
pub use progress::{Progress, Step};
pub use scope::Scope;
pub use size::{SingleSize, single_size};
pub use target::{Target, survey};

/// Barevný vzhled webu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Světlý a střídmý, v tmavém režimu systému tmavý.
    #[default]
    Classic,
    /// Zelené tóny.
    Garden,
    /// Papír a patkové písmo, jako stará kronika.
    Chronicle,
    /// Teplé cihlové tóny.
    Brick,
    /// Tmavý.
    Night,
}

impl Theme {
    pub const ALL: [Theme; 5] = [
        Theme::Classic,
        Theme::Garden,
        Theme::Chronicle,
        Theme::Brick,
        Theme::Night,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Theme::Classic => "classic",
            Theme::Garden => "garden",
            Theme::Chronicle => "chronicle",
            Theme::Brick => "brick",
            Theme::Night => "night",
        }
    }

    pub fn label(self) -> &'static str {
        crate::i18n::text(match self {
            Theme::Classic => "web.theme.classic",
            Theme::Garden => "web.theme.garden",
            Theme::Chronicle => "web.theme.chronicle",
            Theme::Brick => "web.theme.brick",
            Theme::Night => "web.theme.night",
        })
    }
}

/// Kam vedou odkazy „mapa“ u míst.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MapProvider {
    #[default]
    MapyCz,
    Google,
    OpenStreetMap,
    None,
}

/// Které části webu vytvořit. Bez fotografií, dokumentů nebo souborů nejsou na webu ani jejich
/// přehledy, ani ony samy na stránkách osob; portréty řídí soukromí.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sections {
    pub hierarchy: bool,
    pub table: bool,
    pub places: bool,
    /// Mapa míst na stránce míst (jen místa se souřadnicemi).
    pub map: bool,
    pub statistics: bool,
    pub photos: bool,
    pub documents: bool,
    pub files: bool,
    pub tree: bool,
}

impl Sections {
    /// Patří na web médium tohoto druhu?
    fn shows(&self, kind: &str) -> bool {
        match kind {
            "photo" => self.photos,
            "document" => self.documents,
            _ => self.files,
        }
    }
}

impl Default for Sections {
    fn default() -> Self {
        Self {
            hierarchy: true,
            table: true,
            places: true,
            map: true,
            statistics: true,
            photos: true,
            documents: true,
            files: true,
            tree: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteOptions {
    /// Nadpis webu.
    pub title: String,
    /// Úvodní text na hlavní stránce.
    pub intro: String,
    /// Autor (v patičce).
    pub author: String,
    pub theme: Theme,
    pub selection: Selection,
    pub privacy: Privacy,
    /// Osoby narozené před víc než 100 lety bez data úmrtí nepovažovat za žijící.
    pub assume_dead_after_100: bool,
    /// Hlavní osoba: kořen hierarchického seznamu a výchozí osoba stromu.
    pub main_person: Option<PersonId>,
    /// Kdo na web patří podle hlavní osoby (výběr podle skupin platí navíc).
    pub scope: Scope,
    pub maps: MapProvider,
    pub sections: Sections,
    /// Na stránce osoby vývod předků (tři generace).
    pub person_tree: bool,
    /// Snímky pramenů s přepisem na stránkách osob a svazků.
    pub source_scans: bool,
    /// Seznam pramenů (i bez snímků) na konci stránek osob a svazků.
    pub source_list: bool,
    /// V seznamech řadit podle rodného příjmení (ženy pod rodem, ze kterého pocházejí).
    pub birth_surnames: bool,
    /// Stránka Místa jen s obcemi (adresy pod svou obcí), jinak s celými adresami.
    pub places_towns: bool,
    /// Text „stav k …“ v patičce (doplní se sám).
    #[serde(skip)]
    pub date_text: String,
}

impl Default for SiteOptions {
    fn default() -> Self {
        Self {
            title: "Rodokmen".into(),
            intro: String::new(),
            author: String::new(),
            theme: Theme::default(),
            selection: Selection::default(),
            privacy: Privacy::default(),
            assume_dead_after_100: true,
            main_person: None,
            scope: Scope::default(),
            maps: MapProvider::default(),
            sections: Sections::default(),
            person_tree: true,
            source_scans: false,
            source_list: false,
            birth_surnames: false,
            places_towns: false,
            date_text: String::new(),
        }
    }
}

/// Soubor webu: cesta (s lomítky) a obsah.
#[derive(Debug, Clone)]
pub struct SiteFile {
    pub path: String,
    pub data: Vec<u8>,
}

/// Hotový web v paměti.
#[derive(Debug, Clone, Default)]
pub struct Site {
    pub files: Vec<SiteFile>,
    /// Počet osob na webu.
    pub people: usize,
    /// Počet fotek, dokumentů a souborů na webu.
    pub media: usize,
    /// Počet portrétů na webu.
    pub portraits: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SiteSummary {
    pub people: usize,
    pub living: usize,
    /// Fotky, dokumenty a soubory.
    pub media: usize,
    /// Portréty (řídí je soukromí, ne části webu).
    pub portraits: usize,
    pub pages: usize,
    /// Zápisy se snímkem pramene (jen když se na web dávají).
    pub scans: usize,
    /// Osoby se seznamem pramenů (jen když se na web dává).
    pub sourced: usize,
}

/// Nastavení s doplněným nadpisem a dnešním datem.
fn completed(options: &SiteOptions) -> SiteOptions {
    let mut options = options.clone();
    if options.title.trim().is_empty() {
        options.title = "Rodokmen".into();
    }
    let today = model::today();
    options.date_text = format!(
        "{}. {}. {}",
        today.day.unwrap_or(1),
        today.month.unwrap_or(1),
        today.year
    );
    options
}

/// Vytvoří web z rodokmenu.
pub fn generate(store: &Store, options: &SiteOptions) -> Result<Site, StoreError> {
    generate_with(store, options, &Progress::none())
}

/// Vytvoří web z rodokmenu a průběžně hlásí postup.
pub fn generate_with(
    store: &Store,
    options: &SiteOptions,
    progress: &Progress,
) -> Result<Site, StoreError> {
    progress.store(Step::Media, 0, 1)?;
    let options = completed(options);
    let m = model::Model::build(store, &options)?;
    let ids = thumbs::ids(&m);
    let mut scans = if options.source_scans {
        scans::collect(store, &m, ids.len(), progress)?
    } else {
        scans::Scans::default()
    };
    if ids.is_empty() && scans.files.is_empty() {
        progress.skip(Step::Media);
    }
    // náhledy musí být hotové dřív než stránky, které na ně odkazují
    let mut media = thumbs::load(store, &m, &ids, scans.files.len(), progress)?;
    let mut files = pages::render(&m, &options, &scans, &media.thumbs, progress)?;
    files.append(&mut scans.files);
    files.append(&mut media.files);
    Ok(Site {
        files,
        people: m.people.len(),
        media: media.count,
        portraits: m.portraits.len(),
    })
}

/// Kolik osob, médií a stránek web bude mít (pro okno exportu, bez obsahu médií).
pub fn summary(store: &Store, options: &SiteOptions) -> Result<SiteSummary, StoreError> {
    let m = model::Model::build(store, options)?;
    let pages = pages::page_count(&m, options);
    Ok(SiteSummary {
        people: m.people.len(),
        living: m.people.iter().filter(|p| p.living).count(),
        media: m.media.len(),
        portraits: m.portraits.len(),
        pages,
        scans: if options.source_scans {
            scans::count(&m)
        } else {
            0
        },
        sourced: m.sources.people.len(),
    })
}

/// Skutečná úvodní stránka jako jedno HTML pro náhled motivů v okně exportu (bez portrétů).
pub fn home_preview(store: &Store, options: &SiteOptions) -> Result<String, StoreError> {
    let options = completed(options);
    let mut m = model::Model::build(store, &options)?;
    m.portraits.clear();
    Ok(pages::home_alone(&m, &options))
}

/// Obsah média: uložený v rodokmenu, nebo odkazovaný soubor.
fn media_bytes(store: &Store, id: i64) -> Result<Option<Vec<u8>>, StoreError> {
    if let Some(c) = store.media_content(id)? {
        return Ok(Some(c.data));
    }
    let Some(path) = store.media_linked_path(id)? else {
        return Ok(None);
    };
    Ok(std::fs::read(&path).ok())
}

/// Logo programu: ikona karty prohlížeče a obrázek v náhledu odkazu (iMessage si bere
/// `apple-touch-icon`). `og:image` chce úplnou adresu webu a tu export nezná.
const ICON: &str = "assets/atavia.png";
const ICON_LINK: &str = r#"<link rel="icon" type="image/png" href="assets/atavia.png"><link rel="apple-touch-icon" href="assets/atavia.png">"#;

fn icon() -> SiteFile {
    SiteFile {
        path: ICON.into(),
        data: include_bytes!("assets/atavia.png").to_vec(),
    }
}

/// Stránky webu mimo stránky osob, svazků a médií.
const PAGES: [&str; 11] = [
    "index",
    "osoby",
    "hledani",
    "rody",
    "tabulka",
    "strom",
    "mista",
    "statistika",
    "fotografie",
    "dokumenty",
    "soubory",
];

impl Site {
    /// Zapíše web do složky. Soubory webu se přepíší, jiné soubory ve složce zůstanou (co je
    /// v ní cizího, zjistí předem `survey`).
    /// Pokud ve složce je starší export, nejdřív se smaže: na webu by zůstaly osoby, které
    /// už do něj nepatří, a vedle zaheslovaného webu i čitelné stránky.
    pub fn write_dir(&self, dir: &Path) -> std::io::Result<()> {
        self.write_dir_with(dir, &Progress::none())
    }

    /// `write_dir` s postupem. Přerušit jde jen před prvním zápisem, složka proto nezůstane napůl.
    pub fn write_dir_with(&self, dir: &Path, progress: &Progress) -> std::io::Result<()> {
        progress.at(Step::Write, 0, self.files.len())?;
        target::remove_old_export(dir)?;
        let mut written = Vec::with_capacity(self.files.len());
        let layout = folders::Layout::new(self);
        for (i, f) in self.files.iter().enumerate() {
            let _ = progress.at(Step::Write, i, self.files.len());
            let (path, data) = layout.place(f);
            let file = dir.join(&path);
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(file, data)?;
            written.push(path);
        }
        let data = self.files.iter().find(|f| f.path == "assets/data.js");
        if let Some((path, list)) = target::manifest(&written, data.map(|f| f.data.as_slice())) {
            std::fs::write(dir.join(path), list)?;
        }
        Ok(())
    }

    /// Web jako jediný soubor HTML pro mobil (stránky jako oddíly, obrázky uvnitř,
    /// bez interaktivního stromu a hledání).
    pub fn to_single_html(&self, options: &SiteOptions) -> Vec<u8> {
        self.to_single_html_with(options, &Progress::none())
            .unwrap_or_default()
    }

    pub fn to_single_html_with(
        &self,
        options: &SiteOptions,
        progress: &Progress,
    ) -> std::io::Result<Vec<u8>> {
        single::single_html(self, options, pages::STYLE, pages::SCRIPT, true, progress)
    }

    /// Zaheslovaný web: stránka s políčkem na heslo a zašifrované soubory `data/N.js`.
    pub fn protected(&self, protection: &Protection) -> std::io::Result<Site> {
        self.protected_with(protection, &Progress::none())
    }

    pub fn protected_with(
        &self,
        protection: &Protection,
        progress: &Progress,
    ) -> std::io::Result<Site> {
        lock::protect(self, protection, progress)
    }

    /// Zaheslovaný web jako jediný soubor HTML.
    pub fn to_protected_single_html(
        &self,
        options: &SiteOptions,
        protection: &Protection,
    ) -> std::io::Result<Vec<u8>> {
        self.to_protected_single_html_with(options, protection, &Progress::none())
    }

    pub fn to_protected_single_html_with(
        &self,
        options: &SiteOptions,
        protection: &Protection,
        progress: &Progress,
    ) -> std::io::Result<Vec<u8>> {
        lock::protect_single(self, options, protection, progress)
    }

    /// Web jako archiv ZIP (vše ve složce `folder`).
    pub fn to_zip(&self, folder: &str) -> std::io::Result<Vec<u8>> {
        self.to_zip_with(folder, &Progress::none())
    }

    pub fn to_zip_with(&self, folder: &str, progress: &Progress) -> std::io::Result<Vec<u8>> {
        let mut buf = Cursor::new(Vec::new());
        let mut zip = zip::ZipWriter::new(&mut buf);
        let deflate = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        let layout = folders::Layout::new(self);
        for (i, f) in self.files.iter().enumerate() {
            progress.at(Step::Pack, i, self.files.len())?;
            let packed = f.path.starts_with("media/")
                && !f.path.ends_with(".svg")
                && !f.path.ends_with(".txt");
            let (path, data) = layout.place(f);
            let name = if folder.is_empty() {
                path
            } else {
                format!("{folder}/{path}")
            };
            zip.start_file(name, if packed { stored } else { deflate })?;
            zip.write_all(&data)?;
        }
        zip.finish()?;
        Ok(buf.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Name, NameKind, PersonData, Sex};

    fn person(store: &mut Store, given: &str, living: bool) -> PersonId {
        store
            .create_person(&PersonData {
                sex: Some(Sex::Male),
                living,
                names: vec![Name {
                    given: given.into(),
                    surname: "Fotografovaný".into(),
                    kind: NameKind::Primary,
                    ..Default::default()
                }],
                ..Default::default()
            })
            .unwrap()
    }

    fn photo(store: &Store, title: &str, people: &[PersonId]) -> i64 {
        store
            .conn
            .execute(
                "INSERT INTO media (kind, title, file_type, data) VALUES ('photo', ?1, 'JPEG', x'FFD8FFD9')",
                [title],
            )
            .unwrap();
        let id = store.conn.last_insert_rowid();
        for p in people {
            store
                .conn
                .execute(
                    "INSERT INTO media_link (media_id, person_id) VALUES (?1, ?2)",
                    [id, *p],
                )
                .unwrap();
        }
        id
    }

    /// Dvě samostatná pravidla `.třída { … }` znamenají, že dvě části webu používají stejný název
    /// a pozdější vzhled přepíše ten první. Pravidla uvnitř `@media` a `@supports` smějí vzhled měnit.
    #[test]
    fn style_classes_do_not_collide() {
        let mut css = String::new();
        let mut rest = pages::STYLE;
        while let Some((before, comment)) = rest.split_once("/*") {
            css.push_str(before);
            rest = comment.split_once("*/").map_or("", |(_, after)| after);
        }
        css.push_str(rest);

        let mut seen = std::collections::HashSet::new();
        let mut depth = 0;
        let mut selector = String::new();
        for c in css.chars() {
            match c {
                '{' => {
                    let name = selector.trim();
                    let simple = name.strip_prefix('.').is_some_and(|n| {
                        n.chars()
                            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
                    });
                    if depth == 0 && simple {
                        assert!(
                            seen.insert(name.to_string()),
                            "třída {name} má ve style.css dvě pravidla"
                        );
                    }
                    depth += 1;
                    selector.clear();
                }
                '}' => {
                    depth -= 1;
                    selector.clear();
                }
                ';' => selector.clear(),
                c => selector.push(c),
            }
        }
        assert_eq!(depth, 0);
        assert!(seen.contains(".columns") && seen.contains(".birth-columns"));
    }

    #[test]
    fn media_follow_privacy() {
        let mut s = Store::in_memory().unwrap();
        let old = person(&mut s, "Starý", false);
        let young = person(&mut s, "Mladý", true);
        let a = photo(&s, "Jen starý", &[old]);
        let b = photo(&s, "Oba spolu", &[old, young]);
        s.conn
            .execute(
                "UPDATE person SET portrait_media_id = ?1 WHERE id = ?2",
                [a, old],
            )
            .unwrap();

        // velká fotka má náhled
        let mut large = Vec::new();
        jpeg_encoder::Encoder::new(&mut large, 95)
            .encode(
                &vec![90; 1200 * 900 * 3],
                1200,
                900,
                jpeg_encoder::ColorType::Rgb,
            )
            .unwrap();
        s.conn
            .execute("UPDATE media SET data = ?1 WHERE id = ?2", (&large, b))
            .unwrap();

        let site = generate(&s, &SiteOptions::default()).unwrap();
        let has = |site: &Site, p: &str| site.files.iter().any(|f| f.path == p);
        let text = |site: &Site, p: &str| {
            let file = site.files.iter().find(|f| f.path == p).unwrap();
            String::from_utf8(file.data.clone()).unwrap()
        };
        let small = format!("media/nahled-{b}.jpg");
        assert!(has(&site, &small) && !has(&site, &format!("media/nahled-{a}.jpg")));
        assert!(text(&site, "fotografie.html").contains(&small));
        // celá fotka je až na její stránce a v prohlížeči fotek
        assert!(!text(&site, "fotografie.html").contains(&format!("media/{b}.jpg")));
        assert!(text(&site, &format!("medium-{b}.html")).contains(&format!("media/{b}.jpg")));
        assert!(text(&site, "assets/data.js").contains(&format!("[{b},\"media/{b}.jpg\"")));
        assert_eq!(site.media, 2);
        assert!(has(&site, &format!("media/{a}.jpg")));
        assert!(has(&site, &format!("medium-{b}.html")));
        assert!(has(&site, "fotografie.html"));

        // fotky skryté u žijících: společná fotka zmizí, fotka zemřelého zůstane
        let options = SiteOptions {
            privacy: Profile::Public.privacy(),
            ..Default::default()
        };
        let site = generate(&s, &options).unwrap();
        assert_eq!(site.media, 1);
        assert!(has(&site, &format!("medium-{a}.html")));
        assert!(!has(&site, &format!("medium-{b}.html")));
        assert!(!has(&site, &format!("media/{b}.jpg")) && !has(&site, &small));
        assert!(!text(&site, "assets/data.js").contains("Oba spolu"));
    }

    #[test]
    fn single_file() {
        let mut s = Store::in_memory().unwrap();
        let a = person(&mut s, "Starý", false);
        let b = person(&mut s, "Mladý </script>", false);
        let pic = photo(&s, "Spolu", &[a, b]);
        let site = generate(&s, &SiteOptions::default()).unwrap();
        let html = String::from_utf8(site.to_single_html(&SiteOptions::default())).unwrap();
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains(r#"<section class="page" id="index">"#));
        assert!(html.contains(&format!(r#"<section class="page" id="osoba-{a}">"#)));
        assert!(html.contains(&format!(r#"<section class="page" id="medium-{pic}">"#)));
        assert!(html.contains(&format!(r##"href="#osoba-{b}""##)));
        assert!(html.contains("data:image/jpeg;base64,/9j/2Q=="));
        // žádné odkazy na samostatné stránky ani soubory
        let content = &html[..html.rfind("<script>").unwrap()];
        if let Some(i) = content.find(".html\"") {
            panic!(
                "odkaz na stránku: {}",
                &content[i.saturating_sub(200)..i + 10]
            );
        }
        assert!(!html.contains("src=\"media/"));
        assert!(!html.contains("<script src"));
        // text z rodokmenu skript nepřeruší
        assert_eq!(html.matches("</script>").count(), 1);
        // skript je vložený, prvky, které ovládá, mají id své stránky
        assert!(html.contains("document.body.classList.contains(\"single\")"));
        assert!(html.contains(r##"data-filter="#osoby--seznam li""##));
        assert!(html.contains(r##"href="#rody--generace" data-view="rody--generace""##));
        assert!(html.contains(r#"id="rody--generace""#));
        // strom a hledání mají stránku i data
        assert!(html.contains(r#"<section class="page" id="strom">"#));
        assert!(
            html.contains(r#"id="strom--strom""#) && html.contains(r#"id="hledani--vysledky""#)
        );
        assert!(html.contains(&format!("[{a},\"Starý")) && html.contains("window.ATAVIA={main:"));
    }

    /// Fotka, která má v souboru zabrat místo jen jednou, a jen když na web patří.
    #[test]
    fn single_file_holds_each_image_once() {
        let mut s = Store::in_memory().unwrap();
        let a = person(&mut s, "Jan", false);
        let b = person(&mut s, "Josef", false);
        let pic = photo(&s, "Spolu", &[a, b]);
        // šum, aby odhad porovnával skutečné velikosti
        let mut x = 1_u32;
        let rgb: Vec<u8> = (0..1200 * 900 * 3)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                128 + (x % 32) as u8
            })
            .collect();
        let mut large = Vec::new();
        jpeg_encoder::Encoder::new(&mut large, 90)
            .encode(&rgb, 1200, 900, jpeg_encoder::ColorType::Rgb)
            .unwrap();
        s.conn
            .execute("UPDATE media SET data = ?1 WHERE id = ?2", (&large, pic))
            .unwrap();
        s.conn
            .execute("UPDATE person SET portrait_media_id = ?1", [pic])
            .unwrap();
        let count = |html: &str, data: &[u8]| html.matches(&atavia_seal::base64(data)).count();
        let thumb = format!("media/nahled-{pic}.jpg");
        let file = |site: &Site, p: &str| site.files.iter().find(|f| f.path == p).cloned();

        let options = SiteOptions::default();
        let site = generate(&s, &options).unwrap();
        let small = file(&site, &thumb).unwrap().data;
        let html = String::from_utf8(site.to_single_html(&options)).unwrap();
        assert_eq!((count(&html, &large), count(&html, &small)), (1, 1));
        // na místě portrétu je prázdný obrázek stejných rozměrů, náhled je ve stylech
        assert!(html.contains(r#"width='480' height='360'/%3E" data-image="0""#));
        assert!(html.contains(r#"img[data-image="0"] { background-image: url(data:image/jpeg"#));
        assert!(html.contains(&format!(r#"data-file="{pic}.jpg""#)));
        let size = single_size(&s, &options).unwrap();
        assert!(size.open.abs_diff(html.len()) < html.len() / 5, "{size:?}");

        // bez fotografií zbudou portréty, a to jen jako náhledy
        let options = SiteOptions {
            sections: Sections {
                photos: false,
                ..Default::default()
            },
            ..Default::default()
        };
        let site = generate(&s, &options).unwrap();
        assert_eq!((site.media, site.portraits), (0, 1));
        assert!(file(&site, &format!("media/{pic}.jpg")).is_none());
        assert!(file(&site, &format!("medium-{pic}.html")).is_none());
        let html = String::from_utf8(site.to_single_html(&options)).unwrap();
        assert_eq!((count(&html, &large), count(&html, &small)), (0, 1));
        let sum = summary(&s, &options).unwrap();
        assert_eq!((sum.media, sum.portraits), (0, 1));
    }
}
