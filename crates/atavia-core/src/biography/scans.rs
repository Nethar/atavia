//! Snímky pramenů v knize rodu: za životopisem osoby obrázky vložené k citacím (výřezy
//! z matrik, listiny) v pořadí narození, ostatní události, úmrtí, s popisem pramene a přepisem.
//! Z víc obrázků jednoho zápisu se tiskne jen ty hlavní (`sources::main_images`), nebo všechny.
//! Každý snímek se tiskne jen jednou; kde se objeví znovu (svatba u druhého z manželů),
//! je odkaz na stránku.

use std::collections::{HashMap, HashSet};

use sha2::{Digest, Sha256};

use super::{Biography, CITE_SQL, card_birth_surnames, cite_row, point, with_years};
use crate::calendar::doc::{Block, ScanCrop};
use crate::card::{CardEvent, MediaId, PersonCard, PersonRef};
use crate::media::print::printable_size;
use crate::model::PersonId;
use crate::sources::main_images::main_images;
use crate::sources::{Citation, ImageFrame};
use crate::store::{Store, StoreError};

/// Co už je v knize vytištěné.
#[derive(Default)]
pub(super) struct PrintedScans {
    /// ze snímků s rámečkem tisknout jen označenou část
    crop: bool,
    /// tisknout všechny obrázky zápisu, ne jen hlavní (`main_images`)
    all: bool,
    /// otisk obsahu a označená část → číslo, pod kterým se obrázek vytiskl
    images: HashMap<([u8; 32], Option<ImageFrame>), MediaId>,
    /// obrázky, které nejsou celým médiem (viz `PdfDocument::crops`)
    pub crops: Vec<ScanCrop>,
    /// popis a přepis už stojí u svého snímku
    texts: HashSet<(String, String)>,
}

impl PrintedScans {
    pub(super) fn new(crop: bool, all: bool) -> Self {
        Self {
            crop,
            all,
            ..Default::default()
        }
    }
}

/// Zápis v prameni a události osoby, které dokládá.
pub(crate) struct Record<'a> {
    pub labels: Vec<String>,
    pub citation: &'a Citation,
}

/// Pořadí událostí v knize: narození, křest, ostatní podle data, úmrtí, pohřeb.
fn rank(e: &CardEvent) -> (u8, i64) {
    let group = match e.kind.as_str() {
        "birth" => 0,
        "baptism" => 1,
        "death" => 3,
        "burial" => 4,
        _ => 2,
    };
    let date = point(&e.date).map_or(i64::MAX, |d| d.sort_key());
    (group, date)
}

/// „Sňatek 5.2.1875 – Marie Dvořáková (1855–1920)“
fn label(e: &CardEvent, partner: Option<&PersonRef>) -> String {
    let mut out = crate::i18n::event_label(&e.kind);
    let date = e.date.trim();
    if !date.is_empty() {
        out = format!("{out} {date}");
    }
    match partner {
        Some(p) => format!("{out} – {}", with_years(p)),
        None => out,
    }
}

/// Zápisy se snímky v pořadí tisku; stejný zápis u víc událostí (narození a křest) jen jednou.
fn records(card: &PersonCard) -> Vec<Record<'_>> {
    let mut events: Vec<(&CardEvent, Option<&PersonRef>)> =
        card.events.iter().map(|e| (e, None)).collect();
    for u in &card.unions {
        events.extend(u.events.iter().map(|e| (e, u.partner.as_ref())));
    }
    records_of(events, &card.citations)
}

/// Citace s popiskem údaje, který dokládají: u událostí v pořadí tisku (u svazku s partnerem),
/// pak u osoby obecně.
pub(crate) fn cited<'a>(
    mut events: Vec<(&'a CardEvent, Option<&'a PersonRef>)>,
    general: &'a [Citation],
) -> impl Iterator<Item = (String, &'a Citation)> {
    events.sort_by_key(|(e, _)| rank(e));
    events
        .into_iter()
        .flat_map(|(e, partner)| e.citations.iter().map(move |c| (label(e, partner), c)))
        .chain(general.iter().map(|c| (tr!("bio.scan_general"), c)))
}

/// Zápisy se snímky u událostí (u svazku s partnerem do popisku) a u osoby obecně.
pub(crate) fn records_of<'a>(
    events: Vec<(&'a CardEvent, Option<&'a PersonRef>)>,
    general: &'a [Citation],
) -> Vec<Record<'a>> {
    let mut out: Vec<Record> = Vec::new();
    for (label, c) in cited(events, general).filter(|(_, c)| !c.images.is_empty()) {
        let same = |r: &&mut Record| {
            let o = r.citation;
            (o.source, &o.page, &o.url, &o.note, &o.images, &o.frames)
                == (c.source, &c.page, &c.url, &c.note, &c.images, &c.frames)
        };
        match out.iter_mut().find(same) {
            Some(r) => {
                if !r.labels.contains(&label) {
                    r.labels.push(label);
                }
            }
            None => out.push(Record {
                labels: vec![label],
                citation: c,
            }),
        }
    }
    out
}

impl Store {
    /// Snímky pramenů osoby; `printed` si mezi osobami pamatuje, co už v knize je.
    pub(super) fn scan_blocks(
        &self,
        id: PersonId,
        bio: &Biography,
        birth_surnames: bool,
        printed: &mut PrintedScans,
    ) -> Result<Vec<Block>, StoreError> {
        // u skrytých žijících osob by snímky prozradily, co text zamlčel
        if bio.hidden {
            return Ok(Vec::new());
        }
        let Some(mut card) = self.person_card(id)? else {
            return Ok(Vec::new());
        };
        if birth_surnames {
            card_birth_surnames(&mut card);
        }
        let mut blocks = Vec::new();
        for record in records(&card) {
            self.record_blocks(&record, bio, printed, &mut blocks)?;
        }
        Ok(blocks)
    }

    fn record_blocks(
        &self,
        record: &Record,
        bio: &Biography,
        printed: &mut PrintedScans,
        blocks: &mut Vec<Block>,
    ) -> Result<(), StoreError> {
        let c = record.citation;
        let (caption, source) = self.scan_caption(c, bio)?;
        let transcript = c.note.trim().to_string();

        let mut fresh = Vec::new();
        let mut repeated = Vec::new();
        let mut unprintable = false;
        let main = if printed.all || c.images.len() < 2 {
            Vec::new()
        } else {
            main_images(&c.images, &c.frames, |id| {
                Ok(self.media_file(id)?.and_then(|d| printable_size(&d)))
            })?
        };
        // když nejde vytisknout žádný, zůstane u zápisu poznámka
        for &media in c
            .images
            .iter()
            .filter(|id| main.is_empty() || main.contains(id))
        {
            let data = self.media_file(media)?;
            let Some((data, (width, height))) =
                data.and_then(|d| printable_size(&d).map(|size| (d, size)))
            else {
                unprintable = true;
                continue;
            };
            let hash: [u8; 32] = Sha256::digest(&data).into();
            let frame = c.frames.iter().find(|f| f.media == media).copied();
            // tatáž stránka vložená dvakrát je jeden obrázek, i když má jiné číslo
            let part = frame.map(|f| ImageFrame { media: 0, ..f });
            if let Some(&first) = printed.images.get(&(hash, part)) {
                repeated.push(first);
                continue;
            }
            let (key, size) = match frame {
                None => (media, (width, height)),
                Some(f) => {
                    let key = -1 - printed.crops.len() as i64;
                    printed.crops.push(ScanCrop {
                        key,
                        media,
                        frame: printed.crop.then_some(f),
                    });
                    if printed.crop {
                        let (_, _, w, h) = f.to_pixels((width, height));
                        (key, (w, h))
                    } else {
                        (key, (width, height))
                    }
                }
            };
            printed.images.insert((hash, part), key);
            fresh.push((key, size, frame.filter(|_| !printed.crop)));
        }

        let mut title = record.labels.join(" · ");
        // popis patří pod poslední obrázek zápisu; už vytištěný se u odkazu neopakuje
        let new_text = printed.texts.insert((source, transcript.clone()));
        let last = fresh.len().saturating_sub(1);
        for (i, &(media, (width, height), frame)) in fresh.iter().enumerate() {
            blocks.push(Block::Scan {
                title: std::mem::take(&mut title),
                media,
                width,
                height,
                caption: if i == last {
                    caption.clone()
                } else {
                    Vec::new()
                },
                frame,
            });
        }
        for media in repeated {
            blocks.push(Block::ScanRef {
                title: std::mem::take(&mut title),
                media,
                text: tr!("bio.scan_on_page", page = "{page}"),
            });
        }
        if !title.is_empty() {
            blocks.push(Block::Subheading { text: title });
        }
        if unprintable {
            blocks.push(Block::Note {
                text: tr!("bio.scan_unprintable"),
            });
        }
        if fresh.is_empty() && new_text {
            blocks.extend(caption.into_iter().map(|text| Block::Note { text }));
        }
        if !transcript.is_empty() && (new_text || !fresh.is_empty()) {
            blocks.push(Block::Text {
                text: tr!("bio.scan_transcript", text = transcript),
            });
        }
        blocks.push(Block::Gap);
        Ok(())
    }

    /// Pramen se stranou (a číslem ze seznamu pramenů osoby) a odkaz na samostatném řádku;
    /// k tomu totéž bez čísla, které je u každé osoby jiné.
    fn scan_caption(
        &self,
        c: &Citation,
        bio: &Biography,
    ) -> Result<(Vec<String>, String), StoreError> {
        let (text, url) = self.cited_source(c)?;
        let plain = format!("{text}\n{url}");
        let number = bio
            .sources
            .iter()
            .find(|s| s.text == text && s.url == url)
            .map(|s| s.number);
        let text = match number {
            Some(n) => format!("[{n}] {text}"),
            None => text,
        };
        let text = self.unsorted_caption(c)?.unwrap_or(text);
        let lines = [text, url].into_iter().filter(|l| !l.is_empty()).collect();
        Ok((lines, plain))
    }

    /// Popis pramene se stranou a odkaz.
    pub(crate) fn cited_source(&self, c: &Citation) -> Result<(String, String), StoreError> {
        Ok(self
            .conn
            .query_row(&format!("{CITE_SQL} WHERE c.id = ?1"), [c.id], cite_row)?)
    }

    /// Popis u snímku zápisu bez knihy: jen strana. Místo názvu má začátek textu, a ten je
    /// celý hned pod snímkem.
    fn unsorted_caption(&self, c: &Citation) -> Result<Option<String>, StoreError> {
        if !crate::sources::is_unsorted(&self.conn, c.source)? {
            return Ok(None);
        }
        let page = c.page.trim();
        Ok(Some(if page.is_empty() {
            String::new()
        } else {
            tr!("bio.page", page = page)
        }))
    }

    /// Popis pramene ke snímku bez čísla ze seznamu pramenů a odkaz (pro web).
    pub(crate) fn scan_source(&self, c: &Citation) -> Result<(String, String), StoreError> {
        let (text, url) = self.cited_source(c)?;
        Ok((self.unsorted_caption(c)?.unwrap_or(text), url))
    }

    /// Obsah obrázku: uložený v rodokmenu, nebo z propojeného souboru na disku.
    pub(super) fn media_file(&self, media: MediaId) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(match self.media_content(media)? {
            Some(c) => Some(c.data),
            None => self
                .media_linked_path(media)?
                .and_then(|path| std::fs::read(path).ok()),
        })
    }
}
