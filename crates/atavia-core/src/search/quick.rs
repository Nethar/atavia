//! Hledání ve všech údajích při psaní v rychlém skoku (Ctrl+K).
//!
//! Na rozdíl od [`Store::search_text`] projde každou tabulku jen jednou, vrátí jen několik
//! nejlepších nálezů s úryvkem textu a dá se kdykoli přerušit (uživatel píše dál).
//! Jména hledá okno samo, proto se tu vrací jen osoby, u kterých aspoň jedno slovo
//! není ve jméně, ale v jiném údaji („novák havíř“).

use std::collections::HashMap;

use rusqlite::Row;
use serde::{Deserialize, Serialize};

use crate::model::PersonId;
use crate::store::{Store, StoreError};

use super::find::{TextField, WIDE_PLACES};
use super::{fold, fold_into};

/// Kolik znaků textu se ukáže před nalezeným slovem a za ním.
const BEFORE: usize = 24;
const AFTER: usize = 90;

/// Údaj, ve kterém se slovo našlo, s úryvkem textu kolem něj.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuickMatch {
    pub field: TextField,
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
struct Found {
    in_name: u32,
    in_data: u32,
    /// Některé slovo stojí na začátku slova v textu (přednost před shodou uprostřed).
    at_start: bool,
    /// Osoba už je započítaná v `Matcher::good`; `short` = našla se v krátkých údajích.
    good: bool,
    short: bool,
    matches: Vec<QuickMatch>,
}

impl Found {
    fn matches(&self, all: u32) -> bool {
        self.in_name != all && self.in_name | self.in_data == all
    }
}

struct Matcher<'a> {
    words: Words,
    buf: String,
    found: HashMap<PersonId, Found>,
    /// Všechna hledaná slova.
    all: u32,
    limit: usize,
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

/// Hledaná slova (malá písmena bez diakritiky).
struct Words(Vec<String>);

impl Words {
    fn mask(&self, buf: &mut String, text: &str) -> u32 {
        fold_into(text, buf);
        let mut mask = 0;
        for (i, w) in self.0.iter().enumerate() {
            if buf.contains(w.as_str()) {
                mask |= 1 << i;
            }
        }
        mask
    }

    fn hit(&self, buf: &mut String, text: &str) -> Option<Hit> {
        let mask = self.mask(buf, text);
        if mask == 0 {
            return None;
        }
        // úryvek kolem prvního nalezeného slova, nejraději tam, kde slovo začíná
        let mut best: Option<(bool, usize)> = None;
        for w in self
            .0
            .iter()
            .enumerate()
            .filter_map(|(i, w)| (mask & (1 << i) != 0).then_some(w))
        {
            for (at, _) in buf.match_indices(w.as_str()) {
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
            text: snippet(text, buf[..at].chars().count()),
        })
    }
}

impl Matcher<'_> {
    fn enough(&self) -> bool {
        self.good >= self.limit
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
        self.words.hit(&mut self.buf, text)
    }

    fn name(&mut self, person: PersonId, text: &str) {
        let mask = self.words.mask(&mut self.buf, text);
        if mask != 0 {
            self.found.entry(person).or_default().in_name |= mask;
        }
    }

    fn add(&mut self, person: PersonId, field: TextField, hit: &Hit) {
        let f = self.found.entry(person).or_default();
        // údaj se ukáže, jen když v něm je slovo, které není ve jméně ani v předchozích
        let new = hit.mask & !f.in_data & !f.in_name != 0;
        f.in_data |= hit.mask;
        if new {
            f.at_start |= hit.at_start;
            f.matches.push(QuickMatch {
                field,
                text: hit.text.clone(),
            });
        }
        if !f.good && f.matches(self.all) && (f.at_start || !self.long) {
            f.good = true;
            f.short = !self.long;
            self.good += 1;
        }
    }

    fn text(&mut self, person: PersonId, field: TextField, text: &str) {
        if let Some(hit) = self.hit(text) {
            self.add(person, field, &hit);
        }
    }
}

type Partners = HashMap<i64, [Option<PersonId>; 2]>;

/// Komu událost patří: osobě, nebo oběma partnerům svazku.
fn who(partners: &Partners, person: Option<PersonId>, family: Option<i64>) -> Vec<PersonId> {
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

/// Dlouhé texty se čtou po dávkách; dávka se prohledá najednou ve více vláknech.
const BATCH: usize = 1 << 20;
const THREADS: usize = 4;

/// Přečtený dlouhý text (rozsah v dávce) a komu patří.
struct LongText {
    people: Vec<PersonId>,
    field: TextField,
    range: std::ops::Range<usize>,
}

fn hits_in_batch(words: &Words, all: &str, texts: &[LongText]) -> Vec<Option<Hit>> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(THREADS));
    let search = |part: &[LongText]| {
        let mut buf = String::new();
        part.iter()
            .map(|t| words.hit(&mut buf, &all[t.range.clone()]))
            .collect::<Vec<_>>()
    };
    std::thread::scope(|s| {
        let parts: Vec<_> = texts
            .chunks(texts.len().div_ceil(threads).max(1))
            .map(|part| s.spawn(|| search(part)))
            .collect();
        parts
            .into_iter()
            .flat_map(|p| p.join().expect("hledání v dávce textů"))
            .collect()
    })
}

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

fn text<'r>(row: &'r Row, i: usize) -> Result<&'r str, StoreError> {
    Ok(row
        .get_ref(i)?
        .as_str_or_null()
        .map_err(rusqlite::Error::from)?
        .unwrap_or(""))
}

impl Store {
    /// Projde řádky dotazu; vrátí `false`, když se hledání mezitím přerušilo.
    fn quick_scan(
        &self,
        m: &mut Matcher,
        sql: &str,
        mut row: impl FnMut(&mut Matcher, &Row) -> Result<(), StoreError>,
    ) -> Result<bool, StoreError> {
        if (m.stop)() {
            m.stopped = true;
        }
        if m.stopped {
            return Ok(false);
        }
        let mut stmt = self.conn.prepare(sql)?;
        let mut rows = stmt.query([])?;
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
        let mut stmt = self.conn.prepare(sql)?;
        let mut rows = stmt.query([])?;
        let (mut all, mut texts) = (String::new(), Vec::new());
        let mut more = true;
        while more && !m.enough() {
            all.clear();
            texts.clear();
            while all.len() < BATCH {
                let Some(r) = rows.next()? else {
                    more = false;
                    break;
                };
                if !m.check() {
                    return Ok(false);
                }
                let from = all.len();
                all.push_str(text(r, 3)?);
                texts.push(LongText {
                    people: who(partners, r.get(0)?, r.get(1)?),
                    field: fields[usize::from(r.get::<_, bool>(2)?)],
                    range: from..all.len(),
                });
            }
            for (t, hit) in texts.iter().zip(hits_in_batch(&m.words, &all, &texts)) {
                if let Some(hit) = hit {
                    for &p in &t.people {
                        m.add(p, t.field, &hit);
                    }
                }
            }
        }
        Ok(true)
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
        let mut words: Vec<String> = Vec::new();
        for w in fold(query).split_whitespace() {
            if !words.iter().any(|x| x == w) && words.len() < 32 {
                words.push(w.to_string());
            }
        }
        if words.is_empty() {
            return Ok(Some(Vec::new()));
        }
        let all = u32::MAX >> (32 - words.len());
        let mut m = Matcher {
            words: Words(words),
            buf: String::new(),
            found: HashMap::new(),
            all,
            limit,
            long: false,
            good: 0,
            stop,
            rows: 0,
            stopped: false,
        };

        // svazek → partneři (událost svazku patří oběma)
        let mut partners = Partners::new();
        // místo → nález v jeho názvu, jiných názvech nebo nadřazených místech
        let mut places: HashMap<i64, Hit> = HashMap::new();
        let done = self.quick_scan(
            &mut m,
            "SELECT person_id, given || ' ' || surname FROM person_name",
            |m, r| {
                m.name(r.get(0)?, text(r, 1)?);
                Ok(())
            },
        )? && self.quick_scan(
            &mut m,
            "SELECT id, partner1, partner2 FROM family",
            |_, r| {
                partners.insert(r.get(0)?, [r.get(1)?, r.get(2)?]);
                Ok(())
            },
        )? && self.quick_scan(
            &mut m,
            &format!("{WIDE_PLACES} SELECT id, name FROM wide"),
            |m, r| {
                if let Some(hit) = m.hit(text(r, 1)?) {
                    places.insert(r.get(0)?, hit);
                }
                Ok(())
            },
        )? && self.quick_scan(
            &mut m,
            "SELECT person_id, family_id, kind, place_id, description FROM event
             WHERE place_id IS NOT NULL OR description <> ''",
            |m, r| {
                let note = m.hit(text(r, 4)?);
                let place = r.get::<_, Option<i64>>(3)?.and_then(|p| places.get(&p));
                if note.is_none() && place.is_none() {
                    return Ok(());
                }
                let family = r.get::<_, Option<i64>>(0)?.is_none();
                let kind = text(r, 2)?;
                for p in who(&partners, r.get(0)?, r.get(1)?) {
                    if let Some(hit) = &note {
                        m.add(p, note_field(kind), hit);
                    }
                    if let Some(hit) = place {
                        m.add(p, place_field(kind, family), hit);
                    }
                }
                Ok(())
            },
        )? && self.quick_scan(
            &mut m,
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
            &mut m,
            "SELECT person_id, kind, value FROM person_attribute",
            |m, r| {
                if let Some(field) = attribute_field(text(r, 1)?) {
                    m.text(r.get(0)?, field, text(r, 2)?);
                }
                Ok(())
            },
        )? && self.quick_scan(
            &mut m,
            "SELECT person_id, prefix_title || ' ' || suffix_title FROM person_name
             WHERE prefix_title <> '' OR suffix_title <> ''",
            |m, r| {
                m.text(r.get(0)?, TextField::Titles, text(r, 1)?);
                Ok(())
            },
        )? && self.quick_scan(
            &mut m,
            "SELECT l.person_id, trim(m.title || ' ' || m.comment)
             FROM media_link l JOIN media m ON m.id = l.media_id
             WHERE m.title <> '' OR m.comment <> ''",
            |m, r| {
                m.text(r.get(0)?, TextField::Media, text(r, 1)?);
                Ok(())
            },
        )?;
        let done = done
            && (!long_texts
                || self.quick_long(
                    &mut m,
                    "SELECT person_id, NULL, kind = 'registry', text FROM note
                     WHERE person_id IS NOT NULL AND kind IN ('note', 'registry')",
                    [TextField::Notes, TextField::Registry],
                    &partners,
                )? && self.quick_long(
                    &mut m,
                    "SELECT coalesce(c.person_id, e.person_id), e.family_id, 0,
                            s.title || ' ' || c.page || ' ' || c.note
                     FROM citation c JOIN source s ON s.id = c.source_id
                     LEFT JOIN event e ON e.id = c.event_id",
                    [TextField::Citations; 2],
                    &partners,
                )?);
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
