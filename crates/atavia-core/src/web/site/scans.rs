//! Snímky pramenů na webu: u každého zápisu jen hlavní obrázky (`sources::main_images`), pod ním
//! pramen a přepis. Z označeného snímku jen označená část.
//!
//! Zápis může dokládat víc osob (rodný list dítěte je i u rodičů). Když ho soukromí skrývá
//! u jedné z nich, není na webu ani u ostatních, a to i když ta osoba sama na webu není.

use std::collections::{HashMap, HashSet};

use imagesize::ImageType;

use crate::biography::scans::{Record, records_of};
use crate::card::{CardEvent, PersonCard};
use crate::media::print::{FULL_PAGE, crop_for_print, for_print, printable_size, printed_bytes};
use crate::model::{FamilyId, PersonId};
use crate::sources::main_images::main_images;
use crate::sources::{Citation, ImageFrame, SourceId};
use crate::store::{Store, StoreError};
use crate::web::data::Entry;

use super::model::{Family, MediaId, Model, event_field, media_field};
use super::privacy::{Field, Privacy};
use super::{Progress, SiteFile, Step, media_bytes};

/// Rámeček bez čísla obrázku (tatáž část téhož obrázku u dvou zápisů je jeden soubor).
fn part(c: &Citation, media: MediaId) -> Option<ImageFrame> {
    c.frames
        .iter()
        .find(|f| f.media == media)
        .map(|f| ImageFrame { media: 0, ..*f })
}

/// Zápisy a obrázky, které na web nesmějí.
#[derive(Default)]
pub(super) struct Blocked {
    citations: HashSet<i64>,
    shares: HashSet<i64>,
    /// Označené části skrytých zápisů.
    parts: HashSet<(MediaId, ImageFrame)>,
    /// Obrázky skrytých zápisů: celé se neukážou, jiná označená část ano.
    pages: HashSet<MediaId>,
    /// Skryté fotky a dokumenty osob.
    media: HashSet<MediaId>,
    /// Text skrytých zápisů: stejný zápis opsaný k jiné osobě se pozná podle něj.
    texts: HashSet<(SourceId, String, String, String)>,
    /// Prameny bez strany, odkazu a přepisu, které jsou listinou skryté osoby (viz `find`).
    documents: HashSet<SourceId>,
}

fn text_key(c: &Citation) -> (SourceId, String, String, String) {
    let text = |s: &str| s.trim().to_string();
    (c.source, text(&c.page), text(&c.url), text(&c.note))
}

/// Citace jen s názvem pramene.
fn is_bare(c: &Citation) -> bool {
    [&c.page, &c.url, &c.note]
        .iter()
        .all(|s| s.trim().is_empty())
}

impl Blocked {
    /// `all` jsou všechny osoby rodokmenu; `living` o osobě řekne, zda žije, a `on_web`, zda
    /// na webu je.
    pub fn find(
        all: &[Entry],
        privacy: &Privacy,
        living: &HashMap<PersonId, bool>,
        on_web: impl Fn(PersonId) -> bool,
    ) -> Self {
        let mut out = Self::default();
        let lives = |id: PersonId| living.get(&id) == Some(&true);
        let left_out = |id: PersonId| lives(id) && !on_web(id);
        // pramen → u koho je citovaný, a u koho je to skryté (s nejbližšími příbuznými)
        let mut users: HashMap<SourceId, HashSet<PersonId>> = HashMap::new();
        let mut hidden_at: HashMap<SourceId, HashSet<PersonId>> = HashMap::new();
        for e in all {
            let mut hidden_sources: HashSet<SourceId> = HashSet::new();
            let unions = e.card.unions.iter().flat_map(|u| &u.events);
            let cited = e.card.events.iter().chain(unions);
            for c in cited.flat_map(|ev| &ev.citations).chain(&e.card.citations) {
                users.entry(c.source).or_default().insert(e.summary.id);
            }
            let mut block = |out: &mut Self, c: &Citation| {
                out.add(c);
                if is_bare(c) {
                    hidden_sources.insert(c.source);
                }
            };
            let id = e.summary.id;
            let hide = |f: Field| left_out(id) || privacy.hides(f, lives(id));
            let record = hide(Field::Registry) || hide(Field::Notes);
            for ev in &e.card.events {
                if record || hide(event_field(&ev.kind)) {
                    ev.citations.iter().for_each(|c| block(&mut out, c));
                }
            }
            // obecný pramen osoby bývá i rodný list
            if record || hide(Field::Birth) {
                e.card.citations.iter().for_each(|c| block(&mut out, c));
            }
            for m in &e.card.media {
                if hide(media_field(&m.kind)) {
                    out.media.insert(m.id);
                    if record {
                        out.pages.insert(m.id);
                    }
                }
            }
            for u in &e.card.unions {
                let partner = u.partner.as_ref().map(|p| p.id);
                let l = lives(id) || partner.is_some_and(lives);
                let hidden = left_out(id)
                    || partner.is_some_and(left_out)
                    || [
                        Field::Registry,
                        Field::Notes,
                        Field::MarriageDate,
                        Field::MarriagePlace,
                    ]
                    .iter()
                    .any(|f| privacy.hides(*f, l));
                if hidden {
                    u.events
                        .iter()
                        .flat_map(|ev| &ev.citations)
                        .for_each(|c| block(&mut out, c));
                }
            }
            for source in hidden_sources {
                let near = hidden_at.entry(source).or_default();
                near.insert(id);
                near.extend(relatives(&e.card));
            }
        }
        // Pramen bez strany („Rodný list Jana Nováka“) je listina skryté osoby, když ho kromě ní
        // mají jen její rodiče, partneři a děti. Kniha citovaná i jinde se u ostatních ukáže.
        out.documents = hidden_at
            .into_iter()
            .filter(|(source, near)| users[source].is_subset(near))
            .map(|(source, _)| source)
            .collect();
        out
    }

    fn add(&mut self, c: &Citation) {
        self.citations.extend(c.id);
        self.shares.extend(c.share);
        if !is_bare(c) {
            self.texts.insert(text_key(c));
        }
        for &media in &c.images {
            self.pages.insert(media);
            if let Some(f) = part(c, media) {
                self.parts.insert((media, f));
            }
        }
    }

    fn allows(&self, c: &Citation) -> bool {
        !c.id.is_some_and(|id| self.citations.contains(&id))
            && !c.share.is_some_and(|s| self.shares.contains(&s))
            && !self.texts.contains(&text_key(c))
            && !(is_bare(c) && self.documents.contains(&c.source))
            && c.images.iter().all(|m| match part(c, *m) {
                Some(f) => !self.parts.contains(&(*m, f)),
                None => !self.pages.contains(m),
            })
    }

    fn clean_citations(&self, citations: &mut Vec<Citation>) {
        citations.retain(|c| self.allows(c));
        for c in citations {
            // skrytá fotka nebo dokument: zápis zůstane v seznamu pramenů, jen bez snímků
            if c.images.iter().any(|m| self.media.contains(m)) {
                c.images.clear();
                c.frames.clear();
            }
        }
    }

    /// Nechá na kartě jen citace, které na web smějí.
    pub fn clean(&self, card: &mut PersonCard) {
        self.clean_citations(&mut card.citations);
        let unions = card.unions.iter_mut().flat_map(|u| &mut u.events);
        for e in card.events.iter_mut().chain(unions) {
            self.clean_citations(&mut e.citations);
        }
    }
}

/// Rodiče, partneři a děti osoby.
fn relatives(card: &PersonCard) -> impl Iterator<Item = PersonId> {
    let parents = card.parents.iter().flat_map(|f| [&f.father, &f.mother]);
    let partners = card.unions.iter().map(|u| &u.partner);
    let children = card.unions.iter().flat_map(|u| &u.children);
    parents
        .chain(partners)
        .flatten()
        .chain(children)
        .map(|p| p.id)
}

/// Zápis se snímkem na stránce osoby nebo svazku.
pub(super) struct Scan {
    pub labels: Vec<String>,
    pub images: Vec<Picture>,
    pub source: String,
    pub url: String,
    pub transcript: String,
}

#[derive(Clone)]
pub(super) struct Picture {
    pub path: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Default)]
pub(super) struct Scans {
    pub people: HashMap<PersonId, Vec<Scan>>,
    pub families: HashMap<FamilyId, Vec<Scan>>,
    pub files: Vec<SiteFile>,
}

fn plain(events: &[CardEvent]) -> Vec<(&CardEvent, Option<&crate::card::PersonRef>)> {
    events.iter().map(|e| (e, None)).collect()
}

fn person_records(card: &PersonCard) -> Vec<Record<'_>> {
    records_of(plain(&card.events), &card.citations)
}

fn family_records(f: &Family) -> Vec<Record<'_>> {
    records_of(plain(&f.events), &[])
}

/// Počet zápisů se snímky na webu (pro okno exportu, bez čtení obrázků).
pub(super) fn count(m: &Model) -> usize {
    let people = m.people.iter().map(|p| person_records(&p.card).len());
    let families = m.families.values().map(|f| family_records(f).len());
    people.chain(families).sum()
}

type Key = (MediaId, Option<ImageFrame>);

/// Vybere u každého zápisu obrázky a připraví je pro web.
struct Collector<'a> {
    store: &'a Store,
    sizes: HashMap<MediaId, Option<(u32, u32)>>,
    /// Použité obrázky v pořadí, v jakém přišly.
    keys: Vec<Key>,
    index: HashMap<Key, usize>,
}

impl<'a> Collector<'a> {
    fn new(store: &'a Store) -> Self {
        Self {
            store,
            sizes: HashMap::new(),
            keys: Vec::new(),
            index: HashMap::new(),
        }
    }

    fn scan(&mut self, record: &Record) -> Result<(Scan, Vec<usize>), StoreError> {
        let c = record.citation;
        let (store, sizes) = (self.store, &mut self.sizes);
        let media = main_images(&c.images, &c.frames, |id| {
            if let Some(size) = sizes.get(&id) {
                return Ok(*size);
            }
            let size = image_size(store, id)?;
            sizes.insert(id, size);
            Ok(size)
        })?;
        let images = media
            .into_iter()
            .map(|media| {
                let key = (media, part(c, media));
                *self.index.entry(key).or_insert_with(|| {
                    self.keys.push(key);
                    self.keys.len() - 1
                })
            })
            .collect();
        let (source, url) = store.scan_source(c)?;
        let scan = Scan {
            labels: record.labels.clone(),
            images: Vec::new(),
            source,
            url,
            transcript: c.note.trim().to_string(),
        };
        Ok((scan, images))
    }

    fn scans(&mut self, records: &[Record]) -> Result<Vec<(Scan, Vec<usize>)>, StoreError> {
        records.iter().map(|r| self.scan(r)).collect()
    }
}

/// Rozměry obrázku; většinou je prozradí už začátek souboru.
fn image_size(store: &Store, id: MediaId) -> Result<Option<(u32, u32)>, StoreError> {
    if let Some(size) = store
        .media_start(id, 64 * 1024)?
        .and_then(|d| printable_size(&d))
    {
        return Ok(Some(size));
    }
    Ok(media_bytes(store, id)?.and_then(|d| printable_size(&d)))
}

/// Odhad, kolik bajtů budou mít snímky pramenů na webu.
pub(super) fn estimate(store: &Store, m: &Model) -> Result<usize, StoreError> {
    let mut c = Collector::new(store);
    for p in &m.people {
        c.scans(&person_records(&p.card))?;
    }
    for f in m.families.values() {
        c.scans(&family_records(f))?;
    }
    let mut total = 0;
    for (media, frame) in std::mem::take(&mut c.keys) {
        let Some(size) = c.sizes.get(&media).copied().flatten() else {
            continue;
        };
        let len = store.media_size(media)?;
        let (part, len) = match frame {
            Some(f) => {
                let (_, _, w, h) = f.to_pixels(size);
                let share = f64::from(w) * f64::from(h) / (f64::from(size.0) * f64::from(size.1));
                ((w, h), (len as f64 * share) as usize)
            }
            None => (size, len),
        };
        total += printed_bytes(len, part, FULL_PAGE, false);
    }
    Ok(total)
}

/// Zmenší obrázek a ze snímku s rámečkem vyřízne označenou část.
fn prepare(data: Vec<u8>, frame: Option<ImageFrame>) -> Option<Vec<u8>> {
    match frame {
        Some(f) => crop_for_print(&data, f, FULL_PAGE, false),
        None => Some(for_print(data, FULL_PAGE, false)),
    }
}

/// Připraví snímky pramenů; `others` je počet fotek a souborů, které se v témže kroku načtou po nich.
pub(super) fn collect(
    store: &Store,
    m: &Model,
    others: usize,
    progress: &Progress,
) -> Result<Scans, StoreError> {
    let mut c = Collector::new(store);
    let mut people = Vec::new();
    for p in &m.people {
        people.push((p.id(), c.scans(&person_records(&p.card))?));
    }
    let mut families = Vec::new();
    for f in m.families.values() {
        families.push((f.id, c.scans(&family_records(f))?));
    }

    // velké snímky se zmenšují ve víc vláknech, v paměti jich je najednou jen pár
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
    let keys: Vec<(usize, Key)> = c.keys.iter().copied().enumerate().collect();
    let mut out = Scans::default();
    let mut pictures: HashMap<usize, Picture> = HashMap::new();
    for (i, chunk) in keys.chunks(threads).enumerate() {
        progress.store(Step::Media, i * threads, keys.len() + others)?;
        let mut loaded = Vec::new();
        for &(n, (media, frame)) in chunk {
            if let Some(data) = media_bytes(store, media)? {
                loaded.push((n, data, frame));
            }
        }
        let ready: Vec<(usize, Option<Vec<u8>>)> = std::thread::scope(|scope| {
            let jobs: Vec<_> = loaded
                .into_iter()
                .map(|(n, data, frame)| (n, scope.spawn(move || prepare(data, frame))))
                .collect();
            jobs.into_iter()
                .map(|(n, job)| (n, job.join().ok().flatten()))
                .collect()
        });
        for (n, data) in ready {
            let Some(data) = data else { continue };
            let Some((width, height)) = printable_size(&data) else {
                continue;
            };
            let ext = match imagesize::image_type(&data) {
                Ok(ImageType::Png) => "png",
                Ok(ImageType::Gif) => "gif",
                Ok(ImageType::Webp) => "webp",
                _ => "jpg",
            };
            let path = format!("media/zapis-{}.{ext}", n + 1);
            out.files.push(SiteFile {
                path: path.clone(),
                data,
            });
            pictures.insert(
                n,
                Picture {
                    path,
                    width,
                    height,
                },
            );
        }
    }
    let finish = |scans: Vec<(Scan, Vec<usize>)>| -> Vec<Scan> {
        scans
            .into_iter()
            .map(|(scan, n)| Scan {
                images: n.iter().filter_map(|n| pictures.get(n).cloned()).collect(),
                ..scan
            })
            // bez obrázku má smysl jen přepis
            .filter(|s| !s.images.is_empty() || !s.transcript.is_empty())
            .collect()
    };
    for (id, scans) in people {
        out.people.insert(id, finish(scans));
    }
    for (id, scans) in families {
        out.families.insert(id, finish(scans));
    }
    Ok(out)
}
