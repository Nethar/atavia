//! Kniha rodu: životopisy osoby a jejích potomků (nebo předků) po generacích v jednom PDF.
//! Potomci mají čísla podle d'Abovilla (1, 1.2, 1.2.3 …), předkové podle Kekuleho
//! (1 osoba, 2 otec, 3 matka, 4–7 prarodiče …). Kniha předků i potomků má obojí čísla
//! najednou: výchozí osoba je 1, její sourozenci 1a, 1b … a čísla potomků poznáte podle tečky
//! (1.2 dítě výchozí osoby, 1a.2 dítě sourozence). U dětí a rodičů v textu stojí odkaz
//! na jejich číslo, takže se v knize dá listovat po rodech. Abecední kniha má všechny osoby
//! rodokmenu pod písmeny a místo čísel odkazuje na stránky (`everyone.rs`).

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::scans::PrintedScans;
use super::{Biography, BiographyOptions, Refs};
use crate::calendar::doc::{
    Block, Column, PdfDocument, ScanCrop, layout_beginning, layout_pages, page_images,
};
use crate::card::MediaId;
use crate::model::PersonId;
use crate::progress::{Progress, Weighted};
use crate::store::{Store, StoreError};

/// Koho kniha obsahuje kromě výchozí osoby.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BookDirection {
    /// Potomci s čísly podle d'Abovilla.
    #[default]
    Descendants,
    /// Předci s čísly podle Kekuleho.
    Ancestors,
    /// Předci i potomci, každý se svým číslováním, a sourozenci výchozí osoby s potomky.
    Both,
    /// Všechny osoby rodokmenu podle abecedy, bez výchozí osoby.
    Everyone,
}

/// Kroky vytváření knihy pro ukazatel postupu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BookStep {
    /// Životopisy osob.
    People,
    /// Čtení a zmenšování obrázků.
    Images,
    /// Kreslení stránek do PDF.
    Pages,
    /// Zápis na disk.
    Write,
}

impl Weighted for BookStep {
    fn weight(self) -> f64 {
        match self {
            BookStep::People => 1.0,
            BookStep::Images => 2.0,
            BookStep::Pages => 5.0,
            BookStep::Write => 0.2,
        }
    }
}

/// Ukazatel přes kroky vytváření knihy.
pub type BookProgress<'a> = Progress<'a, BookStep>;

/// Jak velká kniha bude (pro okno před vytvořením).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct BookEstimate {
    /// Počet osob; opakovaný předek jen jednou.
    pub people: usize,
    /// Přibližný počet stran a velikost souboru v bajtech.
    pub pages: usize,
    pub bytes: usize,
    /// Snímky se uloží úsporně, aby soubor nebyl obří (`COMPACT_FROM`); `bytes` s tím počítá.
    pub compact: bool,
}

/// Začátek knihy pro náhled v okně.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BookBeginning {
    /// Stránky v SVG, obrázky jsou odkazy `media:ID`.
    pub pages: Vec<String>,
    /// Označené části snímků na stránkách (záporná čísla obrázků).
    pub crops: Vec<ScanCrop>,
    /// Kniha pokračuje dalšími stránkami.
    pub more: bool,
}

/// Z kolika osob rovnoměrně z celé knihy se odhaduje její velikost.
const SAMPLE: usize = 80;
/// Kolik bajtů má v PDF stránka textu (změřeno na knize s 5 000 osobami).
const PAGE_BYTES: usize = 25_000;
/// Od jaké velikosti souboru se snímky pramenů ukládají úsporně.
const COMPACT_FROM: usize = 1_000_000_000;

/// Velikost souboru z textu a obrázků v běžné a úsporné kvalitě; a zda platí ta úsporná.
fn file_size(text: usize, images: usize, compact_images: usize) -> (usize, bool) {
    let compact = text + images >= COMPACT_FROM && compact_images < images;
    (
        text + if compact { compact_images } else { images },
        compact,
    )
}

/// Generace (nebo písmeno abecedy) v knize: nadpis a osoby s čísly; v abecední knize bez čísel.
struct Level {
    heading: String,
    people: Vec<(PersonId, String)>,
}

/// Nastavení knihy rodu (a PDF životopisu jedné osoby, kde `generations` = 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BookOptions {
    /// Název na první straně; prázdný = podle výchozí osoby.
    pub title: String,
    /// Počet generací včetně výchozí osoby (1 = jen ona); u předků i potomků na každou stranu.
    pub generations: u32,
    /// Potomci, předci, obojí, nebo všichni podle abecedy.
    pub direction: BookDirection,
    /// Portrét u životopisu.
    pub portraits: bool,
    /// Další fotografie osob (kromě portrétu).
    pub photos: bool,
    /// Tabulka časové osy u každé osoby.
    pub timeline: bool,
    /// Každá generace začíná na nové stránce; jinak jdou za sebou jen s nadpisem.
    pub generation_pages: bool,
    /// Za životopisem snímky vložené k pramenům (výřezy z matrik) s popisem a přepisem.
    pub scans: bool,
    /// Ze snímku s označeným zápisem jen označená část; jinak celý s červeným rámečkem.
    pub scan_crop: bool,
    /// Všechny obrázky zápisu; jinak jen hlavní (označené, jinak výřez, jinak první).
    pub scan_all: bool,
    /// ID osoby u jména v nadpisu (podle volby seznamu osob v rozhraní).
    pub ids: bool,
    #[serde(flatten)]
    pub biography: BiographyOptions,
}

impl Default for BookOptions {
    fn default() -> Self {
        Self {
            title: String::new(),
            generations: 10,
            direction: BookDirection::default(),
            portraits: true,
            photos: true,
            timeline: false,
            generation_pages: true,
            scans: false,
            scan_crop: true,
            scan_all: false,
            ids: false,
            biography: BiographyOptions::default(),
        }
    }
}

/// Nejvýše tolik dalších fotek u jedné osoby (kromě portrétu).
const MAX_PHOTOS: usize = 8;

/// Do jak velkého místa se vejde portrét (šířka, výška v px).
const PORTRAIT: (f32, f32) = (130.0, 165.0);

impl Store {
    /// Osoby knihy po generacích s čísly: potomci podle d'Abovilla, každý jen jednou;
    /// předkové (`ancestors`) podle Kekuleho. Předek, který se ve vývodu opakuje
    /// (sňatek mezi příbuznými), je v seznamu i pod dalším číslem, ale jeho předkové
    /// se už znovu neprocházejí; v knize se pod ním jen odkáže na první výskyt.
    pub fn book_people(
        &self,
        root: PersonId,
        generations: u32,
        ancestors: bool,
    ) -> Result<Vec<Vec<(PersonId, String)>>, StoreError> {
        if ancestors {
            return self.book_ancestors(root, generations);
        }
        self.book_descendants(vec![(root, "1".to_string())], generations)
    }

    /// Potomci osob `first` po generacích, každý jen jednou; první generace jsou osoby samy.
    fn book_descendants(
        &self,
        first: Vec<(PersonId, String)>,
        generations: u32,
    ) -> Result<Vec<Vec<(PersonId, String)>>, StoreError> {
        let mut seen: HashSet<PersonId> = first.iter().map(|(id, _)| *id).collect();
        let mut levels = vec![first];
        while (levels.len() as u32) < generations.max(1) {
            let mut next = Vec::new();
            for (id, number) in levels.last().into_iter().flatten() {
                let Some(card) = self.person_card(*id)? else {
                    continue;
                };
                let mut i = 0;
                for u in &card.unions {
                    for c in &u.children {
                        i += 1;
                        if seen.insert(c.id) {
                            next.push((c.id, format!("{number}.{i}")));
                        }
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            levels.push(next);
        }
        Ok(levels)
    }

    /// Sourozenci osoby s čísly 1a, 1b …: nejdřív vlastní, pak nevlastní po otci a po matce.
    fn book_siblings(&self, root: PersonId) -> Result<Vec<(PersonId, String)>, StoreError> {
        let Some(card) = self.person_card(root)? else {
            return Ok(Vec::new());
        };
        let Some(family) = card.parents.iter().find(|f| f.relation == "birth") else {
            return Ok(Vec::new());
        };
        // děti adoptivního rodiče z jiného svazku sourozenci nejsou
        let paternal = family.own_father().map(|_| &family.paternal_half_siblings);
        let maternal = family.own_mother().map(|_| &family.maternal_half_siblings);
        let half = paternal.into_iter().chain(maternal).flatten();
        let mut seen = HashSet::from([root]);
        Ok(family
            .siblings
            .iter()
            .chain(half)
            .filter(|p| seen.insert(p.id))
            .enumerate()
            .map(|(i, p)| (p.id, format!("1{}", letters(i))))
            .collect())
    }

    fn book_ancestors(
        &self,
        root: PersonId,
        generations: u32,
    ) -> Result<Vec<Vec<(PersonId, String)>>, StoreError> {
        // číslo prvního výskytu; čísla v generaci rostou, takže první je nejmenší
        let mut first = HashMap::from([(root, 1u64)]);
        let mut levels: Vec<Vec<(PersonId, u64)>> = vec![vec![(root, 1)]];
        // nejvýše 60 generací: čísla se vejdou do u64
        while (levels.len() as u32) < generations.clamp(1, 60) {
            let mut next = Vec::new();
            for &(id, number) in levels.last().into_iter().flatten() {
                // opakovaný předek: jeho předkové už jsou pod prvním číslem
                if first.get(&id) != Some(&number) {
                    continue;
                }
                let Some(card) = self.person_card(id)? else {
                    continue;
                };
                let (father, mother) = book_parents(&card);
                for (parent, n) in [(father, number * 2), (mother, number * 2 + 1)] {
                    if let Some(p) = parent {
                        first.entry(p).or_insert(n);
                        next.push((p, n));
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            levels.push(next);
        }
        Ok(levels
            .into_iter()
            .map(|l| l.into_iter().map(|(p, n)| (p, n.to_string())).collect())
            .collect())
    }

    /// Generace knihy v pořadí, v jakém jdou za sebou. U předků i potomků je první
    /// výchozí osoba se sourozenci, pak předci od rodičů a nakonec potomci výchozí osoby
    /// i sourozenců od dětí.
    fn book_levels(
        &self,
        root: PersonId,
        generations: u32,
        direction: BookDirection,
    ) -> Result<Vec<Level>, StoreError> {
        let numbered = |levels: Vec<Vec<(PersonId, String)>>| {
            levels
                .into_iter()
                .enumerate()
                .map(|(g, people)| Level {
                    heading: tr!("bio.generation", n = g + 1),
                    people,
                })
                .collect::<Vec<_>>()
        };
        if direction != BookDirection::Both {
            let ancestors = direction == BookDirection::Ancestors;
            return Ok(numbered(self.book_people(root, generations, ancestors)?));
        }
        let siblings = self.book_siblings(root)?;
        let mut levels = numbered(self.book_people(root, generations, true)?);
        for (g, level) in levels.iter_mut().enumerate() {
            level.heading = match g {
                0 if siblings.is_empty() => tr!("bio.root_heading"),
                0 => tr!("bio.root_siblings_heading"),
                _ => tr!("bio.ancestors_generation", n = g + 1),
            };
        }
        levels[0].people.extend(siblings);
        let descendants = self.book_descendants(levels[0].people.clone(), generations)?;
        for (g, people) in descendants.into_iter().enumerate().skip(1) {
            levels.push(Level {
                heading: tr!("bio.descendants_generation", n = g + 1),
                people,
            });
        }
        Ok(levels)
    }

    /// Osoby knihy; `root` abecední kniha nepotřebuje.
    fn book_contents(
        &self,
        root: Option<PersonId>,
        options: &BookOptions,
    ) -> Result<Vec<Level>, StoreError> {
        if options.direction == BookDirection::Everyone {
            let letters = self.book_everyone(options.biography.birth_surnames)?;
            return Ok(letters
                .into_iter()
                .map(|(heading, ids)| Level {
                    heading,
                    people: ids.into_iter().map(|id| (id, String::new())).collect(),
                })
                .collect());
        }
        match root {
            Some(root) if self.person_ref(root)?.is_some() => {
                self.book_levels(root, options.generations, options.direction)
            }
            _ => Ok(Vec::new()),
        }
    }

    /// Jak velká kniha bude. Počet stran a velikost se u velké knihy odhadnou podle části osob.
    pub fn book_estimate(
        &self,
        root: Option<PersonId>,
        options: &BookOptions,
    ) -> Result<BookEstimate, StoreError> {
        let mut levels = self.book_contents(root, options)?;
        let people = unique(&levels);
        let all: usize = levels.iter().map(|l| l.people.len()).sum();
        let count = levels.len();
        let options = options.clone();
        let breaks = options.generation_pages && options.direction != BookDirection::Everyone;
        let sampled = all > SAMPLE;
        if sampled {
            // každá n-tá osoba v jednom oddílu; oddílů by v ukázce bylo poměrně mnohem víc
            let picked = levels.drain(..).flat_map(|l| l.people).enumerate();
            let picked = picked.filter(|(i, _)| ((i + 1) * SAMPLE) / all != (i * SAMPLE) / all);
            let people = picked.map(|(_, p)| p).collect();
            levels.push(Level {
                heading: String::new(),
                people,
            });
        }
        let Some(doc) = self.book_document(
            root,
            &options,
            &levels,
            &people,
            usize::MAX,
            &Progress::none(),
        )?
        else {
            return Ok(BookEstimate::default());
        };
        let pages = layout_pages(&doc);
        let (mut images, mut compact_images) = (0, 0);
        for (id, place) in page_images(&pages) {
            let crop = doc.crops.iter().find(|c| c.key == id);
            let Some(data) = self.media_file(crop.map_or(id, |c| c.media))? else {
                continue;
            };
            let Some(mut size) = crate::media::print::printable_size(&data) else {
                continue;
            };
            let mut len = if crate::media::print::is_webp(&data) {
                usize::MAX
            } else {
                data.len()
            };
            if let Some(frame) = crop.and_then(|c| c.frame) {
                let (_, _, w, h) = frame.to_pixels(size);
                size = (w, h);
                len = usize::MAX;
            }
            let bytes = |compact| crate::media::print::printed_bytes(len, size, place, compact);
            images += bytes(false);
            compact_images += bytes(true);
        }
        let whole = |part: usize| {
            if sampled {
                (part as f64 * all as f64 / SAMPLE as f64).round() as usize
            } else {
                part
            }
        };
        let pages = if sampled {
            // oddíl na nové stránce nechá před sebou v průměru půl stránky prázdné, jinak má jen nadpis
            let sections = count as f64 * if breaks { 0.5 } else { 0.05 };
            // poslední stránka ukázky je v průměru z poloviny prázdná
            let sample = pages.len() as f64 - 0.5;
            (sample * all as f64 / SAMPLE as f64 + sections).ceil() as usize
        } else {
            pages.len()
        };
        let (bytes, compact) = file_size(pages * PAGE_BYTES, whole(images), whole(compact_images));
        Ok(BookEstimate {
            people: people.len(),
            pages,
            bytes,
            compact,
        })
    }

    /// Kniha rodu jako dokument k vytištění (obrázky jsou odkazy `media:ID`).
    pub fn family_book(
        &self,
        root: PersonId,
        options: &BookOptions,
    ) -> Result<Option<PdfDocument>, StoreError> {
        self.family_book_with(Some(root), options, &Progress::none())
    }

    /// Jako `family_book` s ukazatelem postupu; `root` abecední kniha nepotřebuje.
    /// `None`, když v knize nikdo není.
    pub fn family_book_with(
        &self,
        root: Option<PersonId>,
        options: &BookOptions,
        progress: &BookProgress,
    ) -> Result<Option<PdfDocument>, StoreError> {
        let levels = self.book_contents(root, options)?;
        self.book_document(
            root,
            options,
            &levels,
            &unique(&levels),
            usize::MAX,
            progress,
        )
    }

    /// Prvních `count` stránek knihy, přesně jak vyjdou v PDF. Skládá jen osoby, které se na ně
    /// vejdou, takže u velké knihy nečeká na celou.
    pub fn book_beginning(
        &self,
        root: Option<PersonId>,
        options: &BookOptions,
        count: usize,
    ) -> Result<BookBeginning, StoreError> {
        let levels = self.book_contents(root, options)?;
        let people = unique(&levels);
        let total: usize = levels.iter().map(|l| l.people.len()).sum();
        let mut limit = count.max(1) * 4;
        loop {
            let whole = limit >= total;
            let none = Progress::none();
            let Some(doc) = self.book_document(root, options, &levels, &people, limit, &none)?
            else {
                return Ok(BookBeginning::default());
            };
            let mut pages = if whole {
                layout_pages(&doc)
            } else {
                layout_beginning(&doc)
            };
            // poslední stránka neúplného dokumentu ještě není plná, musí zbýt navíc
            if whole || pages.len() > count {
                let more = pages.len() > count;
                pages.truncate(count);
                return Ok(BookBeginning {
                    pages,
                    crops: doc.crops,
                    more,
                });
            }
            limit *= 2;
        }
    }

    /// Dokument z nejvýš `limit` prvních osob `levels`; `people` jsou všechny osoby celé knihy.
    fn book_document(
        &self,
        root: Option<PersonId>,
        options: &BookOptions,
        levels: &[Level],
        people: &HashSet<PersonId>,
        limit: usize,
        progress: &BookProgress,
    ) -> Result<Option<PdfDocument>, StoreError> {
        let birth = options.biography.birth_surnames;
        let everyone = options.direction == BookDirection::Everyone;
        let total: usize = levels.iter().map(|l| l.people.len()).sum();
        if total == 0 {
            return Ok(None);
        }
        let single = total == 1 && !everyone;
        // číslo prvního výskytu osoby (na něj odkazují texty i opakovaný předek)
        let mut numbers: HashMap<PersonId, String> = HashMap::new();
        if !single && !everyone {
            for (id, number) in levels.iter().flat_map(|l| &l.people) {
                numbers.entry(*id).or_insert_with(|| number.clone());
            }
        }
        let refs = if everyone {
            Refs::Pages(people.clone())
        } else {
            Refs::Numbers(numbers.clone())
        };
        let mut blocks = Vec::new();
        let mut printed = PrintedScans::new(options.scan_crop, options.scan_all);
        let mut done = 0;
        'book: for (g, level) in levels.iter().enumerate() {
            let text = level.heading.clone();
            if everyone {
                blocks.push(Block::Section { text });
            } else if !single {
                if g > 0 && options.generation_pages {
                    blocks.push(Block::PageBreak);
                }
                blocks.push(Block::Heading { text });
            }
            for (id, number) in &level.people {
                if done == limit {
                    break 'book;
                }
                progress.store(BookStep::People, done, total)?;
                done += 1;
                if let Some(first) = numbers.get(id).filter(|first| *first != number) {
                    let name = self
                        .bio_ref(*id, birth)?
                        .map(|p| super::with_years(&p))
                        .unwrap_or_default();
                    blocks.push(Block::Note {
                        text: tr!("bio.same_as", number = number, name = name, first = first),
                    });
                    blocks.push(Block::Gap);
                    continue;
                }
                let Some(bio) = self.biography_with_refs(*id, &options.biography, &refs)? else {
                    continue;
                };
                let ident = if options.ids {
                    self.person_ident(*id)?
                } else {
                    None
                };
                let portrait = match bio.portrait.filter(|_| options.portraits) {
                    Some(media) => self.portrait_block(media)?,
                    None => None,
                };
                let heading = if everyone {
                    blocks.push(Block::Anchor { id: *id });
                    Some(surname_first(&bio, birth))
                } else {
                    (!single).then(|| format!("{number}  {}", bio.title))
                };
                let heading = match (heading, ident) {
                    (Some(name), Some(ident)) => {
                        Some(tr!("bio.with_ident", name = name, ident = ident))
                    }
                    (heading, _) => heading,
                };
                person_blocks(&bio, portrait, heading, options, &mut blocks);
                if options.scans {
                    blocks.extend(self.scan_blocks(*id, &bio, birth, &mut printed)?);
                }
            }
        }
        let root = match root {
            Some(root) if !everyone => self.bio_ref(root, birth)?,
            _ => None,
        };
        let name = root.as_ref().map(|r| r.name.clone()).unwrap_or_default();
        let title = match (options.title.trim(), &root) {
            ("", Some(root)) if single => super::with_years(root),
            ("", _) => match options.direction {
                BookDirection::Descendants => tr!("bio.book_title", name = name),
                BookDirection::Ancestors => tr!("bio.ancestors_title", name = name),
                BookDirection::Both => tr!("bio.both_title", name = name),
                BookDirection::Everyone => match self.meta("name")?.unwrap_or_default().trim() {
                    "" => tr!("bio.everyone_untitled"),
                    name => tr!("bio.everyone_title", name = name),
                },
            },
            (t, _) => t.to_string(),
        };
        let subtitle = if single {
            tr!("bio.biography_subtitle")
        } else if everyone {
            tr!("bio.everyone_subtitle", n = people.len())
        } else {
            tr!(
                "bio.book_subtitle",
                n = people.len(),
                generations = levels.len()
            )
        };
        Ok(Some(PdfDocument {
            title,
            subtitle,
            landscape: false,
            reading: true,
            blocks,
            crops: printed.crops,
        }))
    }
}

/// Písmena k číslu sourozence: a, b … z, aa, ab …
fn letters(mut index: usize) -> String {
    let mut text = String::new();
    loop {
        text.insert(0, char::from(b'a' + (index % 26) as u8));
        if index < 26 {
            return text;
        }
        index = index / 26 - 1;
    }
}

/// Číslo výchozí osoby nebo jejího sourozence (1, 1a, 1b …).
pub(super) fn is_root_number(number: &str) -> bool {
    number
        .strip_prefix('1')
        .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_lowercase()))
}

/// Osoby knihy, každá jednou.
fn unique(levels: &[Level]) -> HashSet<PersonId> {
    let people = levels.iter().flat_map(|l| &l.people);
    people.map(|(id, _)| *id).collect()
}

/// Nadpis osoby v abecední knize: „Dvořáková Anna (roz. Malá) (1850–1921)“.
fn surname_first(bio: &Biography, birth: bool) -> String {
    let p = &bio.person;
    let surname = crate::names::pick(birth, p.surname.trim(), p.birth_surname.trim());
    let mut name = format!("{surname} {}", p.given.trim()).trim().to_string();
    if name.is_empty() {
        name = tr!("common.no_name");
    }
    if bio.hidden {
        return name;
    }
    name.push_str(&crate::names::other_surname(
        &p.surname,
        &p.birth_surname,
        p.sex,
        p.wedded,
    ));
    super::with_years(&crate::card::PersonRef { name, ..p.clone() })
}

impl Store {
    /// Portrét do knihy ve skutečném poměru stran, aby text začínal hned vedle něj;
    /// `None`, když soubor chybí nebo ho PDF neumí nakreslit.
    fn portrait_block(&self, media: MediaId) -> Result<Option<Block>, StoreError> {
        let data = self.media_file(media)?;
        Ok(data
            .as_deref()
            .and_then(portrait_size)
            .map(|(width, height)| Block::Portrait {
                media,
                width,
                height,
            }))
    }

    /// ID osoby, jak ho ukazuje seznam osob (vlastní, nebo číslo osoby).
    fn person_ident(&self, id: PersonId) -> Result<Option<String>, StoreError> {
        use rusqlite::OptionalExtension;
        Ok(self
            .conn
            .query_row(
                "SELECT coalesce(nullif(trim(legacy_id), ''), CAST(id AS TEXT)) FROM person WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?)
    }
}

/// Vlastní rodiče (adoptivní nejsou předci).
fn book_parents(card: &crate::card::PersonCard) -> (Option<PersonId>, Option<PersonId>) {
    match card.parents.iter().find(|f| f.relation == "birth") {
        Some(f) => (f.own_father().map(|p| p.id), f.own_mother().map(|p| p.id)),
        None => (None, None),
    }
}

/// Rozměry, ve kterých se obrázek vejde do místa pro portrét.
fn portrait_size(data: &[u8]) -> Option<(f32, f32)> {
    // jiné formáty (HEIC, TIFF …) se do PDF nenakreslí a zbylo by po nich prázdné místo
    let (w, h) = crate::media::print::printable_size(data)?;
    let (w, h) = (w as f32, h as f32);
    let scale = (PORTRAIT.0 / w).min(PORTRAIT.1 / h);
    Some((w * scale, h * scale))
}

fn person_blocks(
    bio: &Biography,
    portrait: Option<Block>,
    heading: Option<String>,
    options: &BookOptions,
    blocks: &mut Vec<Block>,
) {
    if let Some(text) = heading {
        blocks.push(Block::Heading { text });
    }
    blocks.extend(portrait);
    for p in &bio.paragraphs {
        blocks.push(Block::Text { text: p.clone() });
        blocks.push(Block::Gap);
    }
    if options.photos && !bio.photos.is_empty() {
        blocks.push(Block::Photos {
            media: bio.photos.iter().take(MAX_PHOTOS).copied().collect(),
            size: 110.0,
        });
    }
    if options.timeline && !bio.timeline.is_empty() {
        blocks.push(Block::Table {
            columns: vec![
                Column {
                    title: tr!("bio.col.date"),
                    width: 1.3,
                    right: false,
                },
                Column {
                    title: tr!("bio.col.age"),
                    width: 0.8,
                    right: true,
                },
                Column {
                    title: tr!("bio.col.event"),
                    width: 2.6,
                    right: false,
                },
                Column {
                    title: tr!("bio.col.detail"),
                    width: 2.6,
                    right: false,
                },
            ],
            rows: bio
                .timeline
                .iter()
                .map(|t| {
                    vec![
                        t.date.clone(),
                        t.age.clone().unwrap_or_default(),
                        t.text.clone(),
                        t.detail.clone(),
                    ]
                })
                .collect(),
        });
    }
    if !bio.sources.is_empty() {
        blocks.push(Block::Note {
            text: tr!("bio.sources"),
        });
        for s in &bio.sources {
            let text = if s.url.is_empty() {
                format!("[{}] {}", s.number, s.text)
            } else {
                format!("[{}] {} – {}", s.number, s.text, s.url)
            };
            blocks.push(Block::Note { text });
        }
    }
    blocks.push(Block::Gap);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn siblings_have_letters() {
        let all: Vec<String> = [0, 1, 25, 26, 27, 51, 52].map(letters).into();
        assert_eq!(all, ["a", "b", "z", "aa", "ab", "az", "ba"]);
        assert!(["1", "1a", "1ab"].iter().all(|n| is_root_number(n)));
        assert!(!["2", "12", "1.1", "1a.1"].iter().any(|n| is_root_number(n)));
    }

    #[test]
    fn only_a_huge_book_saves_on_images() {
        assert_eq!(
            file_size(30, 900_000_000, 500_000_000),
            (900_000_030, false)
        );
        assert_eq!(
            file_size(30, 5_000_000_000, 3_000_000_000),
            (3_000_000_030, true)
        );
        // obří text bez snímků nemá na čem ušetřit
        assert_eq!(file_size(2_000_000_000, 5, 5), (2_000_000_005, false));
    }
}
