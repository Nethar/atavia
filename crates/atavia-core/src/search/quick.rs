//! Hledání ve všech údajích při psaní v rychlém skoku (Ctrl+K).
//!
//! Projde každou tabulku jen jednou (stejně hledá [`Store::detail_search`]), vrátí jen několik
//! nejlepších nálezů s úryvkem textu a dá se kdykoli přerušit (uživatel píše dál).
//! Jména a data narození a úmrtí hledá okno samo, proto se tu vrací jen osoby, u kterých
//! je aspoň jedno slovo v jiném údaji („novák havíř“, „havíř 1871“).

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, mpsc};

use rusqlite::Row;
use serde::{Deserialize, Serialize};

use crate::model::PersonId;
use crate::store::{Store, StoreError};

use super::find::{TextField, WIDE_PLACES, code};
use super::words::Words;

/// Kolik znaků textu se ukáže před nalezeným slovem a za ním.
const BEFORE: usize = 24;
const AFTER: usize = 90;
/// V podrobném hledání se kratší text (v bajtech) ukáže celý.
const WHOLE: usize = 160;

/// Údaj, ve kterém se slovo našlo, s úryvkem textu kolem něj.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuickMatch {
    /// Kód pole jako v rozšířeném hledání; u data druh události (`marriage` …).
    pub field: String,
    pub text: String,
}

/// Nalezená osoba.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuickHit {
    pub person: PersonId,
    pub matches: Vec<QuickMatch>,
}

/// Co se u osoby zatím našlo. Slova jsou bity masky.
#[derive(Default)]
pub(super) struct Found {
    in_name: u32,
    pub(super) in_data: u32,
    /// Některé slovo stojí na začátku slova v textu (přednost před shodou uprostřed).
    at_start: bool,
    /// Osoba už je započítaná v `Matcher::good`; `short` = našla se v krátkých údajích.
    good: bool,
    short: bool,
    pub(super) matches: Vec<QuickMatch>,
    /// Jen při podrobném hledání: ve kterých polích se něco našlo (bit = [`TextField`])
    /// a která slova jsou v jednotlivých `matches`.
    pub(super) fields: u64,
    pub(super) masks: Vec<(TextField, u32)>,
}

impl Found {
    fn matches(&self, all: u32) -> bool {
        self.in_name != all && self.in_name | self.in_data == all
    }
}

pub(super) struct Matcher<'a> {
    words: Words,
    buf: String,
    pub(super) found: HashMap<PersonId, Found>,
    /// Všechna hledaná slova.
    all: u32,
    limit: usize,
    /// Podrobné hledání: všechny osoby a u nich všechny údaje, ve kterých se něco našlo.
    every: bool,
    /// Prochází se už dlouhé texty (poznámky, přepisy)?
    long: bool,
    /// Kolik osob se našlo v krátkých údajích, nebo v dlouhých na začátku slova. Lepší
    /// nálezy být nemohou, takže po dosažení `limit` se dlouhé texty dál neprocházejí.
    good: usize,
    stop: &'a dyn Fn() -> bool,
    rows: u32,
    stopped: bool,
}

/// Slova nalezená v jednom textu.
#[derive(Clone)]
struct Hit {
    mask: u32,
    at_start: bool,
    text: String,
}

impl Words {
    /// Kratší text než `whole` znaků zůstane v nálezu celý.
    fn hit(&self, buf: &mut String, text: &str, in_date: bool, whole: usize) -> Option<Hit> {
        let mask = self.mask(buf, text, in_date);
        if mask == 0 {
            return None;
        }
        // úryvek kolem prvního nalezeného slova, nejraději tam, kde slovo začíná
        let mut best: Option<(bool, usize)> = None;
        for (i, w) in self.0.iter().enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            for at in w.positions(buf, in_date) {
                let start = !buf[..at]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_alphanumeric);
                if best.is_none_or(|(s, b)| (!start, at) < (!s, b)) {
                    best = Some((start, at));
                }
                if start {
                    break;
                }
            }
        }
        let (at_start, at) = best?;
        Some(Hit {
            mask,
            at_start,
            text: if text.len() < whole {
                text.trim().to_string()
            } else {
                snippet(text, buf[..at].chars().count())
            },
        })
    }
}

impl<'a> Matcher<'a> {
    pub(super) fn new(words: Words, limit: usize, every: bool, stop: &'a dyn Fn() -> bool) -> Self {
        Matcher {
            all: words.all(),
            words,
            buf: String::new(),
            found: HashMap::new(),
            limit,
            every,
            long: false,
            good: 0,
            stop,
            rows: 0,
            stopped: false,
        }
    }

    fn enough(&self) -> bool {
        !self.every && self.good >= self.limit
    }

    fn whole(&self) -> usize {
        if self.every { WHOLE } else { 0 }
    }

    /// Občas se zeptá, jestli hledání ještě někdo chce.
    fn check(&mut self) -> bool {
        self.rows = self.rows.wrapping_add(1);
        if self.rows.is_multiple_of(256) && (self.stop)() {
            self.stopped = true;
        }
        !self.stopped
    }

    fn hit(&mut self, text: &str) -> Option<Hit> {
        let whole = self.whole();
        self.words.hit(&mut self.buf, text, false, whole)
    }

    fn date_hit(&mut self, text: &str) -> Option<Hit> {
        self.words.hit(&mut self.buf, text, true, 0)
    }

    /// Jméno, nebo datum narození a úmrtí: hledá je seznam osob v okně sám.
    fn name(&mut self, person: PersonId, text: &str, in_date: bool) {
        let mask = self.words.typed_mask(&mut self.buf, text, in_date);
        if mask != 0 {
            self.found.entry(person).or_default().in_name |= mask;
        }
    }

    fn add(&mut self, person: PersonId, field: TextField, hit: &Hit) {
        self.add_as(person, field, || code(field), hit);
    }

    /// `name`: kód pole v nálezu (u data je to druh události).
    fn add_as(&mut self, person: PersonId, field: TextField, name: impl Fn() -> String, hit: &Hit) {
        let f = self.found.entry(person).or_default();
        if self.every {
            f.in_data |= hit.mask;
            f.fields |= 1 << field as u64;
            let m = QuickMatch {
                field: name(),
                text: hit.text.clone(),
            };
            if !f.matches.contains(&m) {
                f.matches.push(m);
                f.masks.push((field, hit.mask));
            }
            return;
        }
        // údaj se ukáže, jen když v něm je slovo, které není ve jméně ani v předchozích
        let new = hit.mask & !f.in_data & !f.in_name != 0;
        f.in_data |= hit.mask;
        if new {
            f.at_start |= hit.at_start;
            f.matches.push(QuickMatch {
                field: name(),
                text: hit.text.clone(),
            });
        }
        if !f.good && f.matches(self.all) && (f.at_start || !self.long) {
            f.good = true;
            f.short = !self.long;
            self.good += 1;
        }
    }

    pub(super) fn text(&mut self, person: PersonId, field: TextField, text: &str) {
        if let Some(hit) = self.hit(text) {
            self.add(person, field, &hit);
        }
    }
}

pub(super) type Partners = HashMap<i64, [Option<PersonId>; 2]>;

/// Komu událost patří: osobě, nebo oběma partnerům svazku.
pub(super) fn who(
    partners: &Partners,
    person: Option<PersonId>,
    family: Option<i64>,
) -> Vec<PersonId> {
    match (person, family) {
        (Some(p), _) => vec![p],
        (None, Some(f)) => partners
            .get(&f)
            .into_iter()
            .flatten()
            .flatten()
            .copied()
            .collect(),
        _ => Vec::new(),
    }
}

/// Dlouhé texty se čtou po dávkách; zatímco se čte další, předchozí se prohledávají
/// v jiných vláknech.
const BATCH: usize = 1 << 19;
const THREADS: usize = 4;

/// Přečtený dlouhý text (rozsah v dávce) a komu patří.
struct LongText {
    people: Vec<PersonId>,
    field: TextField,
    range: std::ops::Range<usize>,
}

#[derive(Default)]
struct Batch {
    bytes: Vec<u8>,
    texts: Vec<LongText>,
}

impl Batch {
    fn search(&self, words: &Words, whole: usize, buf: &mut String) -> Vec<LongHit> {
        self.texts
            .iter()
            .filter_map(|t| {
                let text = String::from_utf8_lossy(&self.bytes[t.range.clone()]);
                let hit = words.hit(buf, &text, false, whole)?;
                Some((t.people.clone(), t.field, hit))
            })
            .collect()
    }
}

/// Nález v dlouhém textu.
type LongHit = (Vec<PersonId>, TextField, Hit);

/// Úryvek textu kolem znaku na pozici `at`, na jednom řádku.
fn snippet(text: &str, at: usize) -> String {
    let mut from = at.saturating_sub(BEFORE);
    if from > 0 {
        // nezačínat uprostřed slova
        let skip = text
            .chars()
            .skip(from)
            .take(at - from)
            .position(char::is_whitespace);
        from += skip.map_or(0, |n| n + 1);
    }
    let mut rest = text.chars().skip(from);
    let part: String = rest.by_ref().take(at - from + AFTER).collect();
    let part = part.split_whitespace().collect::<Vec<_>>().join(" ");
    let more = rest.any(|c| !c.is_whitespace());
    format!(
        "{}{part}{}",
        if from > 0 { "… " } else { "" },
        if more { "…" } else { "" }
    )
}

/// Pole pro doplňující údaj události (stejné rozdělení jako v rozšířeném hledání).
fn detail_field(event: &str, kind: &str, family: bool) -> Option<TextField> {
    Some(match (kind, event) {
        ("officiant", _) if family => TextField::Officiant,
        ("witnesses" | "witness", _) if family => TextField::Witnesses,
        _ if family => return None,
        ("godparent", _) => TextField::Godparents,
        ("cause", _) => TextField::DeathCause,
        ("midwife", "birth") => TextField::Midwife,
        ("officiant", "baptism") => TextField::BaptizedBy,
        ("officiant", "confirmation") => TextField::ConfirmedBy,
        ("last_rites", "death") => TextField::LastRites,
        ("officiant", "burial") => TextField::BuriedBy,
        _ => return None,
    })
}

fn place_field(event: &str, family: bool) -> TextField {
    match event {
        "marriage" if family => TextField::MarriagePlace,
        "birth" => TextField::BirthPlace,
        "baptism" => TextField::BaptismPlace,
        "death" => TextField::DeathPlace,
        "burial" => TextField::BurialPlace,
        "residence" => TextField::Residence,
        "education" => TextField::Education,
        "occupation" => TextField::Occupation,
        _ => TextField::EventPlace,
    }
}

fn note_field(event: &str) -> TextField {
    match event {
        "residence" => TextField::Residence,
        "education" => TextField::Education,
        "occupation" => TextField::Occupation,
        _ => TextField::EventNote,
    }
}

fn attribute_field(kind: &str) -> Option<TextField> {
    Some(match kind {
        "religion" => TextField::Religion,
        "nationality" => TextField::Nationality,
        "citizenship" => TextField::Citizenship,
        "email" | "phone" | "web" => TextField::Contacts,
        k if k.starts_with("custom") => TextField::Custom,
        _ => return None,
    })
}

pub(super) fn text<'r>(row: &'r Row, i: usize) -> Result<&'r str, StoreError> {
    Ok(row
        .get_ref(i)?
        .as_str_or_null()
        .map_err(rusqlite::Error::from)?
        .unwrap_or(""))
}

impl Store {
    /// Projde řádky dotazu; vrátí `false`, když se hledání mezitím přerušilo.
    pub(super) fn quick_scan(
        &self,
        m: &mut Matcher,
        sql: &str,
        row: impl FnMut(&mut Matcher, &Row) -> Result<(), StoreError>,
    ) -> Result<bool, StoreError> {
        self.quick_scan_with(m, sql, [], row)
    }

    pub(super) fn quick_scan_with(
        &self,
        m: &mut Matcher,
        sql: &str,
        params: impl rusqlite::Params,
        mut row: impl FnMut(&mut Matcher, &Row) -> Result<(), StoreError>,
    ) -> Result<bool, StoreError> {
        if (m.stop)() {
            m.stopped = true;
        }
        if m.stopped {
            return Ok(false);
        }
        let mut stmt = self.conn.prepare(sql)?;
        let mut rows = stmt.query(params)?;
        while let Some(r) = rows.next()? {
            if !m.check() {
                return Ok(false);
            }
            row(m, r)?;
        }
        Ok(true)
    }

    /// Projde dlouhé texty (osoba, svazek, které z polí, text), dokud nejsou nálezy
    /// na celý seznam; vrátí `false`, když se hledání mezitím přerušilo.
    fn quick_long(
        &self,
        m: &mut Matcher,
        sql: &str,
        fields: [TextField; 2],
        partners: &Partners,
    ) -> Result<bool, StoreError> {
        m.long = true;
        let words = m.words.clone();
        let whole = m.whole();
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(THREADS));
        let mut stmt = self.conn.prepare(sql)?;
        let mut rows = stmt.query([])?;
        // nejvýš dvě dávky na vlákno, ať se v paměti nehromadí celý rodokmen
        let (send, receive) = mpsc::sync_channel::<(usize, Batch)>(threads);
        let receive = Mutex::new(receive);
        let (send_hits, hits) = mpsc::channel::<(usize, Vec<LongHit>)>();
        std::thread::scope(|scope| {
            // vlákna skončí, až se `send` zahodí (i když čtení skončí chybou)
            let send = send;
            for _ in 0..threads {
                let (send_hits, receive, words) = (send_hits.clone(), &receive, &words);
                scope.spawn(move || {
                    let mut buf = String::new();
                    loop {
                        let next = receive.lock().ok().and_then(|r| r.recv().ok());
                        let Some((i, batch)) = next else { break };
                        if send_hits
                            .send((i, batch.search(words, whole, &mut buf)))
                            .is_err()
                        {
                            break;
                        }
                    }
                });
            }
            drop(send_hits);

            // nálezy se berou v pořadí čtení, aby byl výsledek pokaždé stejný
            let mut waiting = BTreeMap::new();
            let mut taken = 0;
            let mut take = |m: &mut Matcher, (i, found): (usize, Vec<LongHit>)| {
                waiting.insert(i, found);
                while let Some(found) = waiting.remove(&taken) {
                    taken += 1;
                    if m.enough() {
                        continue;
                    }
                    for (people, field, hit) in found {
                        for p in people {
                            m.add(p, field, &hit);
                        }
                    }
                }
            };
            let mut batch = Batch::default();
            let mut sent = 0;
            while !m.enough() {
                let row = rows.next()?;
                if let Some(r) = row {
                    if !m.check() {
                        return Ok(false);
                    }
                    let from = batch.bytes.len();
                    batch
                        .bytes
                        .extend_from_slice(r.get_ref(3)?.as_bytes().unwrap_or_default());
                    batch.texts.push(LongText {
                        people: who(partners, r.get(0)?, r.get(1)?),
                        field: fields[usize::from(r.get::<_, bool>(2)?)],
                        range: from..batch.bytes.len(),
                    });
                }
                let last = row.is_none();
                if last || batch.bytes.len() >= BATCH {
                    if send.send((sent, std::mem::take(&mut batch))).is_err() {
                        break;
                    }
                    sent += 1;
                    while let Ok(found) = hits.try_recv() {
                        take(m, found);
                    }
                }
                if last {
                    break;
                }
            }
            drop(send);
            for found in hits.iter() {
                take(m, found);
            }
            Ok(true)
        })
    }

    /// Projde všechny údaje kromě jmen. `wide` = u míst i jiné názvy a nadřazená místa.
    /// Vrátí `false`, když se hledání mezitím přerušilo.
    pub(super) fn scan_data(
        &self,
        m: &mut Matcher,
        wide: bool,
        long_texts: bool,
    ) -> Result<bool, StoreError> {
        // svazek → partneři (událost svazku patří oběma)
        let mut partners = Partners::new();
        // místo → nález v jeho názvu, jiných názvech nebo nadřazených místech
        let mut places: HashMap<i64, Hit> = HashMap::new();
        let done = self.quick_scan(m, "SELECT id, partner1, partner2 FROM family", |_, r| {
            partners.insert(r.get(0)?, [r.get(1)?, r.get(2)?]);
            Ok(())
        })? && self.quick_scan(
            m,
            &if wide {
                format!("{WIDE_PLACES} SELECT id, name FROM wide")
            } else {
                "SELECT id, name FROM place".into()
            },
            |m, r| {
                if let Some(hit) = m.hit(text(r, 1)?) {
                    places.insert(r.get(0)?, hit);
                }
                Ok(())
            },
        )? && self.quick_scan(
            m,
            "SELECT person_id, family_id, kind, place_id, description, date_text FROM event
             WHERE place_id IS NOT NULL OR description <> '' OR date_text <> ''",
            |m, r| {
                let note = m.hit(text(r, 4)?);
                let place = r.get::<_, Option<i64>>(3)?.and_then(|p| places.get(&p));
                let date = m.date_hit(text(r, 5)?);
                if note.is_none() && place.is_none() && date.is_none() {
                    return Ok(());
                }
                let family = r.get::<_, Option<i64>>(0)?.is_none();
                let kind = text(r, 2)?;
                // „Povolání: kovář, Telč“: místo samotné by neřeklo, o jaké povolání jde
                let described = text(r, 4)?.trim();
                let joined = match place {
                    Some(hit) if m.every && !described.is_empty() => match note_field(kind) {
                        TextField::EventNote => None,
                        _ => Some(Hit {
                            mask: hit.mask | note.as_ref().map_or(0, |n| n.mask),
                            at_start: hit.at_start,
                            text: format!(
                                "{}, {}",
                                note.as_ref().map_or(described, |n| n.text.as_str()),
                                hit.text
                            ),
                        }),
                    },
                    _ => None,
                };
                let (note, place) = match &joined {
                    Some(hit) => (None, Some(hit)),
                    None => (note, place),
                };
                for p in who(&partners, r.get(0)?, r.get(1)?) {
                    if let Some(hit) = &note {
                        m.add(p, note_field(kind), hit);
                    }
                    if let Some(hit) = place {
                        m.add(p, place_field(kind, family), hit);
                    }
                    if let Some(hit) = &date {
                        m.add_as(p, TextField::Dates, || kind.to_string(), hit);
                    }
                }
                Ok(())
            },
        )? && self.quick_scan(
            m,
            "SELECT e.person_id, e.family_id, e.kind, d.kind, d.value
             FROM event_detail d JOIN event e ON e.id = d.event_id",
            |m, r| {
                let family = r.get::<_, Option<i64>>(0)?.is_none();
                let Some(field) = detail_field(text(r, 2)?, text(r, 3)?, family) else {
                    return Ok(());
                };
                if let Some(hit) = m.hit(text(r, 4)?) {
                    for p in who(&partners, r.get(0)?, r.get(1)?) {
                        m.add(p, field, &hit);
                    }
                }
                Ok(())
            },
        )? && self.quick_scan(
            m,
            "SELECT person_id, kind, value FROM person_attribute",
            |m, r| {
                if let Some(field) = attribute_field(text(r, 1)?) {
                    m.text(r.get(0)?, field, text(r, 2)?);
                }
                Ok(())
            },
        )? && self.quick_scan(
            m,
            "SELECT person_id, prefix_title || ' ' || suffix_title FROM person_name
             WHERE prefix_title <> '' OR suffix_title <> ''",
            |m, r| {
                m.text(r.get(0)?, TextField::Titles, text(r, 1)?);
                Ok(())
            },
        )? && self.quick_scan(
            m,
            "SELECT l.person_id, trim(m.title || ' ' || m.comment)
             FROM media_link l JOIN media m ON m.id = l.media_id
             WHERE m.title <> '' OR m.comment <> ''",
            |m, r| {
                m.text(r.get(0)?, TextField::Media, text(r, 1)?);
                Ok(())
            },
        )?;
        Ok(done
            && (!long_texts
                || self.quick_long(
                    m,
                    "SELECT person_id, NULL, kind = 'registry', text FROM note
                     WHERE person_id IS NOT NULL AND kind IN ('note', 'registry')",
                    [TextField::Notes, TextField::Registry],
                    &partners,
                )? && self.quick_long(
                    m,
                    "SELECT coalesce(c.person_id, e.person_id), e.family_id, 0,
                            s.title || ' ' || c.page || ' ' || c.note
                     FROM citation c JOIN source s ON s.id = c.source_id
                     LEFT JOIN event e ON e.id = c.event_id",
                    [TextField::Citations; 2],
                    &partners,
                )?))
    }

    /// Nejvýš `limit` osob, u kterých se všechna slova najdou ve jméně nebo v údajích
    /// a aspoň jedno jen v údajích. Bez `long_texts` vynechá poznámky a přepisy, které
    /// trvají nejdéle; s nimi vrátí tytéž nálezy a za nimi další. `None`, když `stop` hledání přerušil.
    pub fn quick_search(
        &self,
        query: &str,
        limit: usize,
        long_texts: bool,
        stop: &dyn Fn() -> bool,
    ) -> Result<Option<Vec<QuickHit>>, StoreError> {
        let words = Words::parse(query);
        if words.0.is_empty() {
            return Ok(Some(Vec::new()));
        }
        let all = words.all();
        let mut m = Matcher::new(words, limit, false, stop);
        let done = self.quick_scan(
            &mut m,
            "SELECT person_id, given || ' ' || surname FROM person_name",
            |m, r| {
                m.name(r.get(0)?, text(r, 1)?, false);
                Ok(())
            },
        )? && self.quick_scan(
            &mut m,
            "SELECT person_id, date_text, id, kind FROM event
             WHERE kind IN ('birth', 'death') AND person_id IS NOT NULL AND date_text <> ''",
            |m, r| {
                if m.words.typed_mask(&mut m.buf, text(r, 1)?, true) == 0 {
                    return Ok(());
                }
                // u víc narození nebo úmrtí ukazuje okno jen hlavní, ostatní jsou údaj
                let shown: i64 = self
                    .conn
                    .prepare_cached(
                        "SELECT id FROM event WHERE person_id = ?1 AND kind = ?2
                         ORDER BY is_primary DESC, id LIMIT 1",
                    )?
                    .query_row((r.get::<_, PersonId>(0)?, text(r, 3)?), |x| x.get(0))?;
                if shown == r.get::<_, i64>(2)? {
                    m.name(r.get(0)?, text(r, 1)?, true);
                }
                Ok(())
            },
        )? && self.scan_data(&mut m, true, long_texts)?;
        if !done {
            return Ok(None);
        }

        let mut hits: Vec<(PersonId, Found)> = m
            .found
            .into_iter()
            .filter(|(_, f)| f.matches(all))
            .collect();
        // napřed nálezy v krátkých údajích, v nich shody na začátku slova
        hits.sort_by_key(|(id, f)| (!f.short, !f.at_start, *id));
        hits.truncate(limit);
        Ok(Some(
            hits.into_iter()
                .map(|(person, f)| QuickHit {
                    person,
                    matches: f.matches,
                })
                .collect(),
        ))
    }
}
