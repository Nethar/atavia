//! Životopis osoby a kniha rodu: z údajů rodokmenu se sestaví souvislý text
//! („Jan Novák se narodil 3. března 1850 v místě Mirotice…“), časová osa života
//! a seznam pramenů. Kniha rodu skládá životopisy potomků jedné osoby po
//! generacích do PDF, s fotkami a odkazy mezi rodiči a dětmi.
//!
//! Věty se skládají z šablon v katalogu textů (`bio.*`), takže každý jazyk si
//! určí slovosled, rod slovesa i předložky. Jména osob zůstávají v 1. pádě:
//! šablony jsou napsané tak, aby je nebylo třeba skloňovat.

mod book;
mod everyone;
pub(crate) mod scans;

pub use book::{BookBeginning, BookDirection, BookEstimate, BookOptions, BookProgress, BookStep};

use crate::event_note::{first_line, place_then_note, sentences};
use std::collections::{HashMap, HashSet};

use rusqlite::OptionalExtension;

use serde::{Deserialize, Serialize};

use crate::calendar::age::{Years, years_between, years_text};
use crate::calendar::doc::page_mark;
use crate::card::{CardEvent, MediaId, PersonCard, PersonRef, Union};
use crate::date::{DateQualifier, GenDate, PartialDate};
use crate::i18n::join_and;
use crate::kin::{BloodRel, Link, RelName, link_label, relationship_name};
use crate::model::{PersonId, Sex};
use crate::store::{Store, StoreError};
use crate::web::site::{capitalize_first, parent_label, relation_label};

/// Co životopis obsahuje.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BiographyOptions {
    /// Odkazy na prameny u vět a jejich seznam.
    pub sources: bool,
    /// Poznámky k osobě jako samostatný odstavec.
    pub notes: bool,
    /// Kde osoba stála za kmotra, svědka nebo vedla obřad.
    pub roles: bool,
    /// U žijících osob jen jméno (pro sdílení mimo rodinu).
    pub hide_living: bool,
    /// Jména s rodným příjmením (volba Jména žen v rozhraní); jinak příjmení po sňatku.
    pub birth_surnames: bool,
}

impl Default for BiographyOptions {
    fn default() -> Self {
        Self {
            sources: true,
            notes: true,
            roles: true,
            hide_living: false,
            birth_surnames: false,
        }
    }
}

/// Řádek časové osy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimelineItem {
    /// Datum, jak je zapsané v rodokmenu.
    pub date: String,
    /// Věk osoby v celých letech, je-li známý.
    pub age: Option<String>,
    /// Co se stalo („Sňatek“, „Narodil se syn Jan Novák“).
    pub text: String,
    /// Místo nebo upřesnění, za ním poznámka s původními řádky.
    pub detail: String,
    /// Událost samotné osoby (ne příbuzného).
    pub own: bool,
    #[serde(skip)]
    sort: i64,
}

/// Pramen v seznamu na konci životopisu; `number` odpovídá značce [n] v textu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceNote {
    pub number: usize,
    pub text: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Biography {
    pub person: PersonRef,
    /// Jméno s životními daty („Jan Novák (1850–1922)“).
    pub title: String,
    pub paragraphs: Vec<String>,
    pub timeline: Vec<TimelineItem>,
    pub sources: Vec<SourceNote>,
    pub portrait: Option<MediaId>,
    /// Ostatní fotografie osoby (bez portrétu).
    pub photos: Vec<MediaId>,
    /// Údaje žijící osoby jsou skryté.
    pub hidden: bool,
}

/// Bod v čase z textu data: jednoduché datum (i přibližné), u rozmezí začátek.
fn point(text: &str) -> Option<PartialDate> {
    match GenDate::parse_legacy(text)? {
        GenDate::Single { date, .. } => Some(date),
        GenDate::Between { from, .. } => Some(from),
        GenDate::Period { from, to } => from.or(to),
        GenDate::Text(_) => None,
    }
}

/// Klíč pro řazení na časové ose; „po 1908“ je až za vším, co se v roce 1908 stalo.
fn timeline_key(text: &str) -> Option<i64> {
    match GenDate::parse_legacy(text)? {
        GenDate::Single {
            date,
            qualifier: DateQualifier::After,
        } => Some(
            PartialDate::ymd(date.year, date.month.unwrap_or(12), date.day.unwrap_or(31))
                .sort_key(),
        ),
        _ => point(text).map(|d| d.sort_key()),
    }
}

/// Rok, jak se ukáže („1890“, „19xx“).
fn year_of(text: Option<&str>) -> Option<String> {
    text.and_then(GenDate::shown_year)
}

/// Celé roky mezi dvěma daty (při neznámém dni či měsíci přibližně).
fn age_between(from: PartialDate, to: PartialDate) -> Option<i64> {
    if to.sort_key() < from.sort_key() {
        return None;
    }
    let mut years = (to.year - from.year) as i64;
    if let (Some(m1), Some(m2)) = (from.month, to.month)
        && (m2, to.day.unwrap_or(31)) < (m1, from.day.unwrap_or(1))
    {
        years -= 1;
    }
    Some(years.max(0))
}

/// Datum bez předložky: „3. března 1850“, „březen 1850“, „1850“.
fn bare(d: PartialDate) -> String {
    match (d.month, d.day) {
        (Some(m), Some(day)) => tr!(
            "date.long",
            day = day,
            month = crate::i18n::indexed("month_of", m as usize),
            year = d.year
        ),
        (Some(m), None) => tr!(
            "bio.month_year",
            month = crate::i18n::indexed("month", m as usize),
            year = d.year
        ),
        _ => d.year.to_string(),
    }
}

/// Datum číslicemi: „3. 3. 1850“, „3/1850“, „1850“.
fn short(d: PartialDate) -> String {
    match (d.month, d.day) {
        (Some(m), Some(day)) => tr!("date.short", day = day, month = m, year = d.year),
        (Some(m), None) => format!("{m}/{}", d.year),
        _ => d.year.to_string(),
    }
}

/// Datum s předložkou, jak stojí ve větě: „3. března 1850“ / „on 3 March 1850“,
/// „v březnu 1850“, „roku 1850“, „přibližně roku 1850“, „před 1850“ …
fn date_phrase(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return String::new();
    }
    let exact = |d: PartialDate| match (d.month, d.day) {
        (Some(_), Some(_)) => tr!("bio.on_day", date = bare(d)),
        (Some(m), None) => tr!(
            "bio.in_month",
            month = crate::i18n::indexed("in_month", m as usize),
            year = d.year
        ),
        _ => tr!("bio.in_year", year = d.year),
    };
    match GenDate::parse_legacy(text) {
        // „28.4.19xx“ zůstane, jak je napsané, jen samotný rok dostane předložku („roku 19xx“)
        _ if crate::date::unclear::read(text).is_some() => {
            if crate::date::unclear::year_text(text) == Some(text) {
                tr!("bio.in_year", year = text)
            } else {
                tr!("bio.date_text", text = text)
            }
        }
        Some(GenDate::Single { date, qualifier }) => {
            // jazyk si v `bio.form.*` určí, jaký tvar data za upřesněním stojí
            let form = |key: &str| match crate::i18n::text(key) {
                "bare" => bare(date),
                "short" => short(date),
                _ => exact(date),
            };
            match qualifier {
                DateQualifier::Exact => exact(date),
                DateQualifier::About => tr!("bio.about", date = form("bio.form.about")),
                DateQualifier::Estimated | DateQualifier::Calculated => {
                    tr!("bio.estimated", date = form("bio.form.estimated"))
                }
                DateQualifier::Before if date.month.is_none() => {
                    tr!("bio.before_year", year = date.year)
                }
                DateQualifier::After if date.month.is_none() => {
                    tr!("bio.after_year", year = date.year)
                }
                DateQualifier::Before => tr!("bio.before", date = form("bio.form.before")),
                DateQualifier::After => tr!("bio.after", date = form("bio.form.after")),
            }
        }
        Some(GenDate::Between { from, to }) => {
            tr!("bio.between", from = short(from), to = short(to))
        }
        Some(GenDate::Period {
            from: Some(f),
            to: Some(t),
        }) => tr!("bio.period", from = short(f), to = short(t)),
        Some(GenDate::Period {
            from: Some(f),
            to: None,
        }) => tr!("bio.since", date = short(f)),
        Some(GenDate::Period {
            from: None,
            to: Some(t),
        }) => tr!("bio.until", date = short(t)),
        _ => tr!("bio.date_text", text = text),
    }
}

/// Datum do závorky za údajem: „1850“, „3. 3. 1850“, „od 1942“, „od 1942 do 1950“.
fn date_note(text: &str) -> String {
    let text = text.trim();
    match GenDate::parse_legacy(text) {
        _ if crate::date::unclear::read(text).is_some() => text.to_string(),
        Some(GenDate::Single {
            date,
            qualifier: DateQualifier::Exact,
        }) => short(date),
        _ => date_phrase(text),
    }
}

/// Bydliště s poznámkou za obcí: „Brno, Dlouhá 12“.
fn residence(e: &CardEvent) -> String {
    let (place, note) = (e.place.trim(), first_line(&e.description));
    if place.is_empty() || place == note {
        note.to_string()
    } else if note.is_empty() {
        place.to_string()
    } else {
        format!("{place}, {note}")
    }
}

/// Část věty s datem a místem, každá s mezerou na začátku (nebo prázdná).
fn when_where(e: &CardEvent) -> (String, String) {
    let date = date_phrase(&e.date);
    let place = e.place.trim();
    (
        if date.is_empty() {
            String::new()
        } else {
            format!(" {date}")
        },
        if place.is_empty() {
            String::new()
        } else {
            format!(" {}", tr!("bio.at", place = place))
        },
    )
}

/// Jméno osoby s rodným příjmením, má-li ho (volba Jména žen › Rodné příjmení).
pub(crate) fn use_birth_surname(p: &mut PersonRef) {
    if !p.birth_surname.is_empty() {
        p.name = format!("{} {}", p.given, p.birth_surname)
            .trim()
            .to_string();
    }
}

/// Všechna jména na kartě s rodným příjmením.
fn card_birth_surnames(card: &mut PersonCard) {
    use_birth_surname(&mut card.person);
    for f in &mut card.parents {
        let parents = [&mut f.father, &mut f.mother].into_iter().flatten();
        let siblings = f
            .siblings
            .iter_mut()
            .chain(&mut f.paternal_half_siblings)
            .chain(&mut f.maternal_half_siblings);
        parents.chain(siblings).for_each(use_birth_surname);
    }
    for u in &mut card.unions {
        u.partner.iter_mut().for_each(use_birth_surname);
        u.children.iter_mut().for_each(use_birth_surname);
    }
}

/// Krátký zápis osoby s roky života: „Jan Novák (1850–1922)“. Za hvězdičkou a křížkem je pevná mezera, aby nezůstaly samy na konci řádku.
fn with_years(p: &PersonRef) -> String {
    match (year_of(p.birth.as_deref()), year_of(p.death.as_deref())) {
        (None, None) => p.name.clone(),
        (Some(b), None) => format!("{} (*\u{a0}{b})", p.name),
        (None, Some(d)) => format!("{} (†\u{a0}{d})", p.name),
        (Some(b), Some(d)) => format!("{} ({})", p.name, GenDate::year_span(&b, &d)),
    }
}

fn first<'a>(events: &'a [CardEvent], kind: &str) -> Option<&'a CardEvent> {
    events
        .iter()
        .filter(|e| e.kind == kind)
        .max_by_key(|e| e.primary)
}

fn sex_of(p: &PersonRef) -> Option<Sex> {
    Some(p.sex)
}

/// Osoba v roli u události (kmotr, svědek, oddávající): jméno a pohlaví, je-li propojená.
#[derive(Debug, Clone)]
struct RolePerson {
    name: String,
    sex: Sex,
}

/// Údaje, které karta osoby nemá: osoby v rolích a citace pramenů.
#[derive(Default)]
struct Extra {
    /// event_id → (role, osoba)
    roles: HashMap<i64, Vec<(String, RolePerson)>>,
    /// event_id (None = osoba obecně) → citace
    citations: HashMap<Option<i64>, Vec<(String, String)>>,
}

/// Citace s údaji pramene pro `cite_row`; volající doplní podmínku.
const CITE_SQL: &str =
    "SELECT s.title, s.author, s.repository, s.call_number, c.page, c.url, s.url,
        s.unsorted <> 0, c.note
     FROM citation c JOIN source s ON s.id = c.source_id";

/// Text zkrácený na nejvýš `max` znaků.
fn shortened(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((at, _)) => format!("{}…", text[..at].trim_end()),
        None => text.to_string(),
    }
}

/// Místo v prameni: holé číslo dostane zkratku strany („str. 12“). Co začíná jinak („fol. 12“,
/// „č. 87“, „str. 12“, „okres, 4. čtvrtletí 1870“), má už své označení a zůstane, jak je napsané.
fn page_label(page: &str) -> String {
    if page.starts_with(|c: char| c.is_ascii_digit()) {
        tr!("bio.page", page = page)
    } else {
        page.to_string()
    }
}

/// Popis citace („Matrika N 1870–1890, SOA Třeboň, s. 12“) a odkaz na snímek nebo na pramen.
fn cite_row(r: &rusqlite::Row) -> rusqlite::Result<(String, String)> {
    let mut parts: Vec<String> = (0..5)
        .map(|i| r.get::<_, String>(i).unwrap_or_default())
        .collect();
    // zápis zatím bez knihy: pramenem je to, co je v něm napsané („podle vyprávění babičky“)
    if r.get(7)? {
        let note: String = r.get(8)?;
        if let Some(first) = note.lines().map(str::trim).find(|l| !l.is_empty()) {
            parts[0] = shortened(first, 160);
        }
    }
    let page = parts[4].trim();
    let mut text: Vec<&str> = parts[..4]
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let page_text = (!page.is_empty()).then(|| page_label(page));
    if let Some(p) = &page_text {
        text.push(p);
    }
    let url: String = r.get::<_, String>(5).unwrap_or_default();
    let url = if url.trim().is_empty() {
        r.get::<_, String>(6).unwrap_or_default()
    } else {
        url
    };
    Ok((text.join(", "), url.trim().to_string()))
}

impl Store {
    /// Odkaz na osobu se jménem podle volby rodného příjmení.
    pub(crate) fn bio_ref(
        &self,
        id: PersonId,
        birth: bool,
    ) -> Result<Option<PersonRef>, StoreError> {
        let mut p = self.person_ref(id)?;
        if birth && let Some(p) = &mut p {
            use_birth_surname(p);
        }
        Ok(p)
    }

    fn biography_extra(&self, card: &PersonCard, birth: bool) -> Result<Extra, StoreError> {
        let mut extra = Extra::default();
        let mut ids: Vec<i64> = card.events.iter().map(|e| e.id).collect();
        for u in &card.unions {
            ids.extend(u.events.iter().map(|e| e.id));
        }
        let mut role_stmt = self.conn.prepare(&format!(
            "SELECT kind, value, person_id FROM event_detail
             WHERE event_id = ?1 AND kind IN ('godparent', 'witness', 'witnesses', 'officiant', 'midwife', 'last_rites')
             ORDER BY {}, id",
            crate::card::DETAIL_ORDER
        ))?;
        let mut cite_stmt = self.conn.prepare(&format!(
            "{CITE_SQL} WHERE c.event_id = ?1 ORDER BY c.position, c.id"
        ))?;
        for id in ids {
            let rows = role_stmt.query_map([id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                ))
            })?;
            for row in rows {
                let (kind, value, person) = row?;
                let linked = match person {
                    Some(pid) => self.bio_ref(pid, birth)?,
                    None => None,
                };
                let people: Vec<RolePerson> = match linked {
                    Some(p) => vec![RolePerson {
                        name: with_years(&p),
                        sex: p.sex,
                    }],
                    // starší zápis: víc jmen v jedné hodnotě
                    None if kind == "witnesses" => crate::witness::people(&value)
                        .into_iter()
                        .map(|name| RolePerson {
                            name,
                            sex: Sex::Unknown,
                        })
                        .collect(),
                    None if value.trim().is_empty() => vec![],
                    None => vec![RolePerson {
                        name: value.trim().to_string(),
                        sex: Sex::Unknown,
                    }],
                };
                let role = if kind == "witnesses" {
                    "witness".to_string()
                } else {
                    kind
                };
                for p in people {
                    extra.roles.entry(id).or_default().push((role.clone(), p));
                }
            }
            let cites = cite_stmt
                .query_map([id], cite_row)?
                .collect::<Result<Vec<_>, _>>()?;
            if !cites.is_empty() {
                extra.citations.insert(Some(id), cites);
            }
        }
        let mut stmt = self.conn.prepare(&format!(
            "{CITE_SQL} WHERE c.person_id = ?1 AND c.event_id IS NULL ORDER BY c.position, c.id"
        ))?;
        let general = stmt
            .query_map([card.person.id], cite_row)?
            .collect::<Result<Vec<_>, _>>()?;
        if !general.is_empty() {
            extra.citations.insert(None, general);
        }
        Ok(extra)
    }

    /// Kde osoba stála v roli u cizí události: (role, popis události).
    fn roles_of(&self, id: PersonId, birth: bool) -> Result<Vec<(String, String)>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT d.kind, e.kind, e.person_id, f.partner1, f.partner2, e.date_text
             FROM event_detail d
             JOIN event e ON e.id = d.event_id
             LEFT JOIN family f ON f.id = e.family_id
             WHERE d.person_id = ?1 AND d.kind IN ('godparent', 'witness', 'witnesses', 'officiant', 'midwife', 'last_rites')
             ORDER BY e.sort_key, e.id",
        )?;
        let rows = stmt
            .query_map([id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                    r.get::<_, Option<i64>>(4)?,
                    r.get::<_, String>(5)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut out = Vec::new();
        for (role, event, person, p1, p2, date) in rows {
            let mut names = Vec::new();
            for pid in [person, p1, p2].into_iter().flatten() {
                if let Some(p) = self.bio_ref(pid, birth)? {
                    names.push(p.name);
                }
            }
            if names.is_empty() {
                continue;
            }
            let year = year_of(Some(&date));
            // název události uprostřed věty malým písmenem (němčina má podstatná jména velkým)
            let what = crate::i18n::event_label(&event);
            let what = if crate::i18n::language() == crate::i18n::Lang::De {
                what
            } else {
                what.to_lowercase()
            };
            let when = match year {
                Some(y) => format!("{what} {y}"),
                None => what,
            };
            let role = if role == "witnesses" {
                "witness".into()
            } else {
                role
            };
            out.push((role, format!("{} ({when})", join_and(names))));
        }
        Ok(out)
    }

    /// Životopis osoby; `refs` jsou čísla osob v knize rodu (odkaz u dětí).
    pub fn biography(
        &self,
        id: PersonId,
        options: &BiographyOptions,
    ) -> Result<Option<Biography>, StoreError> {
        self.biography_with_refs(id, options, &Refs::default())
    }

    pub(crate) fn biography_with_refs(
        &self,
        id: PersonId,
        options: &BiographyOptions,
        refs: &Refs,
    ) -> Result<Option<Biography>, StoreError> {
        let Some(mut card) = self.person_card(id)? else {
            return Ok(None);
        };
        if options.birth_surnames {
            card_birth_surnames(&mut card);
        }
        let person = card.person.clone();
        let title = with_years(&person);
        if options.hide_living && person.living {
            return Ok(Some(Biography {
                person,
                title: card_name(&card),
                paragraphs: vec![tr!("bio.living_hidden")],
                timeline: Vec::new(),
                sources: Vec::new(),
                portrait: None,
                photos: Vec::new(),
                hidden: true,
            }));
        }
        let extra = self.biography_extra(&card, options.birth_surnames)?;
        let roles = if options.roles {
            self.roles_of(id, options.birth_surnames)?
        } else {
            Vec::new()
        };
        let mut w = Writer::new(&card, &extra, options, refs);
        w.write(&roles);
        let timeline = timeline(&card, &self.relative_details(&card)?);
        let photos = card
            .media
            .iter()
            .filter(|m| m.kind == "photo" && m.has_data && Some(m.id) != person.portrait)
            .map(|m| m.id)
            .collect();
        Ok(Some(Biography {
            portrait: person.portrait,
            person,
            title,
            paragraphs: w.paragraphs,
            timeline,
            sources: w.sources,
            photos,
            hidden: false,
        }))
    }
}

/// Plné jméno s tituly pro nadpis.
fn card_name(card: &PersonCard) -> String {
    card.person.name.clone()
}

/// Odkazy na jiné osoby v knize rodu; v životopisu jedné osoby žádné nejsou.
#[derive(Default)]
pub(crate) enum Refs {
    #[default]
    None,
    /// Čísla osob v knize po generacích („viz 1.2“), u rodičů a dětí.
    Numbers(HashMap<PersonId, String>),
    /// Osoby abecední knihy: u rodičů, partnerů a dětí stránka („s. 214“).
    Pages(HashSet<PersonId>),
}

impl Refs {
    fn child(&self, id: PersonId, item: String) -> String {
        match self {
            Refs::Numbers(n) if n.contains_key(&id) => {
                tr!("bio.see", item = item, number = n[&id])
            }
            _ => self.partner(id, item),
        }
    }

    fn parent(&self, id: PersonId, item: String) -> String {
        match self {
            Refs::Numbers(n) if n.contains_key(&id) => {
                tr!("bio.see_paren", item = item, number = n[&id])
            }
            _ => self.partner(id, item),
        }
    }

    /// Sourozenec má číslo, jen stojí-li v knize vedle výchozí osoby.
    fn sibling(&self, id: PersonId, item: String) -> String {
        match self {
            Refs::Numbers(n) if n.get(&id).is_some_and(|n| book::is_root_number(n)) => {
                self.parent(id, item)
            }
            _ => item,
        }
    }

    fn partner(&self, id: PersonId, item: String) -> String {
        match self {
            Refs::Pages(ids) if ids.contains(&id) => format!("{item} ({})", page_mark(id)),
            _ => item,
        }
    }
}

/// Skládá odstavce životopisu a číslování pramenů.
struct Writer<'a> {
    card: &'a PersonCard,
    extra: &'a Extra,
    options: &'a BiographyOptions,
    refs: &'a Refs,
    sex: Option<Sex>,
    paragraphs: Vec<String>,
    sources: Vec<SourceNote>,
    /// text citace → číslo
    numbers: HashMap<(String, String), usize>,
}

impl<'a> Writer<'a> {
    fn new(
        card: &'a PersonCard,
        extra: &'a Extra,
        options: &'a BiographyOptions,
        refs: &'a Refs,
    ) -> Self {
        Self {
            card,
            extra,
            options,
            refs,
            sex: sex_of(&card.person),
            paragraphs: Vec::new(),
            sources: Vec::new(),
            numbers: HashMap::new(),
        }
    }

    /// Značky pramenů „ [1, 2]“ k události (nebo k osobě obecně).
    fn marks(&mut self, event: Option<i64>) -> String {
        if !self.options.sources {
            return String::new();
        }
        let Some(cites) = self.extra.citations.get(&event) else {
            return String::new();
        };
        let mut nums = Vec::new();
        for c in cites {
            let n = match self.numbers.get(c) {
                Some(n) => *n,
                None => {
                    let n = self.sources.len() + 1;
                    self.numbers.insert(c.clone(), n);
                    self.sources.push(SourceNote {
                        number: n,
                        text: c.0.clone(),
                        url: c.1.clone(),
                    });
                    n
                }
            };
            if !nums.contains(&n) {
                nums.push(n);
            }
        }
        let list: Vec<String> = nums.iter().map(usize::to_string).collect();
        format!(" [{}]", list.join(", "))
    }

    /// Věta s tečkou a značkami pramenů před ní.
    fn sentence(&mut self, text: String, event: Option<i64>) -> String {
        let marks = self.marks(event);
        match text.strip_suffix('.') {
            Some(body) if !marks.is_empty() => format!("{body}{marks}."),
            _ => text,
        }
    }

    fn roles_sentences(&self, event: &CardEvent) -> Vec<String> {
        let Some(roles) = self.extra.roles.get(&event.id) else {
            return Vec::new();
        };
        let of = |kind: &str| -> Vec<&RolePerson> {
            roles
                .iter()
                .filter(|(k, _)| k == kind)
                .map(|(_, p)| p)
                .collect()
        };
        let mut out = Vec::new();
        let godparents = of("godparent");
        match godparents.as_slice() {
            [] => {}
            [one] => out.push(trs!("bio.godparent", Some(one.sex), name = one.name)),
            many => out.push(tr!(
                "bio.godparents",
                list = join_and(many.iter().map(|p| p.name.clone()).collect())
            )),
        }
        let witnesses = of("witness");
        match witnesses.as_slice() {
            [] => {}
            [one] => out.push(trs!("bio.witness", Some(one.sex), name = one.name)),
            many => out.push(tr!(
                "bio.witnesses",
                list = join_and(many.iter().map(|p| p.name.clone()).collect())
            )),
        }
        // kdo křtil a pohřbil má u křtu a pohřbu vlastní větu, u sňatku oddávající
        for o in of("officiant") {
            out.push(match event.kind.as_str() {
                "baptism" => trs!("bio.baptized_by", Some(o.sex), name = o.name),
                "confirmation" => trs!("bio.confirmed_by", Some(o.sex), name = o.name),
                "burial" => trs!("bio.buried_by", Some(o.sex), name = o.name),
                _ => trs!("bio.officiant", Some(o.sex), name = o.name),
            });
        }
        for o in of("midwife") {
            out.push(trs!("bio.midwife", Some(o.sex), name = o.name));
        }
        for o in of("last_rites") {
            out.push(trs!("bio.last_rites", Some(o.sex), name = o.name));
        }
        out
    }

    fn child_item(&self, p: &PersonRef) -> String {
        self.refs.child(p.id, with_years(p))
    }

    fn write(&mut self, roles: &[(String, String)]) {
        let card = self.card;
        let name = card.person.name.clone();
        let sex = self.sex;

        // ── narození, rodiče, křest ──
        let mut para = Vec::new();
        let birth = first(&card.events, "birth");
        let s = match birth.filter(|b| !b.date.trim().is_empty() || !b.place.trim().is_empty()) {
            Some(b) => {
                let (date, place) = when_where(b);
                let s = trs!("bio.born", sex, name = name, date = date, place = place);
                self.sentence(s, Some(b.id))
            }
            None => tr!("bio.intro", name = name),
        };
        para.push(s);
        for pf in &card.parents {
            // v knize rodu odkaz na číslo rodiče
            let parent = |p: &PersonRef| self.refs.parent(p.id, with_years(p));
            if pf.relation == "birth" {
                match (pf.own_father(), pf.own_mother()) {
                    (Some(f), Some(m)) => para.push(trs!(
                        "bio.parents",
                        sex,
                        father = parent(f),
                        mother = parent(m)
                    )),
                    (Some(f), None) => para.push(trs!("bio.father", sex, name = parent(f))),
                    (None, Some(m)) => para.push(trs!("bio.mother", sex, name = parent(m))),
                    (None, None) => {}
                }
            }
            // „Adoptivní rodiče: … a …“, nebo jen „Adoptivní otec: …“
            match (pf.common_relation(), &pf.father, &pf.mother) {
                (Some(relation), Some(f), Some(m)) if relation != "birth" => {
                    let label = capitalize_first(relation_label(relation));
                    para.push(format!(
                        "{label}: {}.",
                        join_and(vec![parent(f), parent(m)])
                    ));
                }
                _ => {
                    for (relation, p) in [
                        (&pf.father_relation, &pf.father),
                        (&pf.mother_relation, &pf.mother),
                    ] {
                        if let Some(p) = p
                            && let Some(label) = parent_label(relation, p.sex)
                        {
                            para.push(format!("{}: {}.", capitalize_first(label), parent(p)));
                        }
                    }
                }
            }
            if pf.relation != "birth" {
                continue;
            }
            let siblings = pf.siblings.len();
            if siblings > 0 {
                let sibling = |p: &PersonRef| self.refs.sibling(p.id, with_years(p));
                para.push(trn!(
                    "bio.siblings",
                    siblings,
                    list = join_and(pf.siblings.iter().map(sibling).collect())
                ));
            }
        }
        if let Some(b) = birth {
            para.extend(self.roles_sentences(b));
        }
        if let Some(b) = first(&card.events, "baptism") {
            let (date, place) = when_where(b);
            if !date.is_empty() || !place.is_empty() {
                let s = trs!("bio.baptized", sex, date = date, place = place);
                para.push(self.sentence(s, Some(b.id)));
            }
            para.extend(self.roles_sentences(b));
        }
        self.paragraphs.push(para.join(" "));

        // ── vzdělání, povolání, bydliště, další události ──
        let mut para = Vec::new();
        // poznámka pod názvem povolání, školy nebo u bydliště: samostatné věty za výčtem;
        // je-li ve výčtu víc položek, uvede je název („Kovář: Vyučen u otce.“)
        let notes_of = |kind: &str| -> Vec<String> {
            let items: Vec<&CardEvent> = card.events.iter().filter(|e| e.kind == kind).collect();
            items
                .iter()
                .filter_map(|e| {
                    let (_, note) = e.description.trim().split_once('\n')?;
                    let text = sentences(note);
                    let name = match kind {
                        "residence" => residence(e),
                        _ => first_line(&e.description).to_string(),
                    };
                    Some(if items.len() > 1 {
                        format!("{}: {text}", capitalize_first(&name))
                    } else {
                        text
                    })
                })
                .collect()
        };
        let descriptions = |kind: &str| -> Vec<String> {
            card.events
                .iter()
                .filter(|e| e.kind == kind)
                .filter_map(|e| {
                    let d = first_line(&e.description);
                    let p = e.place.trim();
                    match (d.is_empty(), p.is_empty()) {
                        (true, true) => None,
                        (false, true) => Some(d.to_string()),
                        (true, false) => Some(p.to_string()),
                        (false, false) => Some(format!("{d} ({p})")),
                    }
                })
                .collect()
        };
        let education = descriptions("education");
        if !education.is_empty() {
            para.push(tr!("bio.education", what = join_and(education)));
            para.extend(notes_of("education"));
        }
        let jobs: Vec<String> = card
            .events
            .iter()
            .filter(|e| e.kind == "occupation" && !e.description.trim().is_empty())
            .map(|e| first_line(&e.description).to_string())
            .collect();
        if !jobs.is_empty() {
            para.push(trs!("bio.occupation", sex, what = join_and(jobs)));
            para.extend(notes_of("occupation"));
        }
        let places: Vec<String> = card
            .events
            .iter()
            .filter(|e| e.kind == "residence")
            .filter_map(|e| {
                let place = residence(e);
                let date = date_note(&e.date);
                match (place.is_empty(), date.is_empty()) {
                    (true, _) => None,
                    (false, true) => Some(place),
                    (false, false) => Some(format!("{place} ({date})")),
                }
            })
            .collect();
        if !places.is_empty() {
            para.push(tr!("bio.residence", list = join_and(places)));
            para.extend(notes_of("residence"));
        }
        for a in &card.attributes {
            if matches!(a.kind.as_str(), "religion" | "nationality") && !a.value.trim().is_empty() {
                let label = crate::i18n::text_opt(&format!("attr.{}", a.kind))
                    .unwrap_or(&a.kind)
                    .to_string();
                para.push(tr!("bio.attribute", label = label, value = a.value.trim()));
            }
        }
        const MAIN: [&str; 7] = [
            "birth",
            "baptism",
            "death",
            "burial",
            "education",
            "occupation",
            "residence",
        ];
        for e in card
            .events
            .iter()
            .filter(|e| !MAIN.contains(&e.kind.as_str()))
        {
            let (date, place) = when_where(e);
            let label = crate::i18n::event_label(&e.kind);
            let description = e.description.trim();
            // víceřádková poznámka: samostatné věty za údaji události
            // obecná událost: název je první řádek popisu („Zvolení králem 11. 7. 1346 …“),
            // další řádky jsou samostatné věty za ním
            let (label, more) = match (e.kind.as_str(), description) {
                (_, "") => (label, ""),
                ("event", d) => {
                    let (name, more) = d.split_once('\n').unwrap_or((d, ""));
                    (name.trim().trim_end_matches('.').to_string(), more.trim())
                }
                (_, d) if d.contains('\n') => (label, d),
                (_, d) => (format!("{label} ({d})"), ""),
            };
            // jen osoby bez data a místa: „Biřmování. Biřmoval …“
            let people = self.roles_sentences(e);
            if date.is_empty() && place.is_empty() && description.is_empty() && people.is_empty() {
                continue;
            }
            let s = tr!("bio.event", label = label, date = date, place = place);
            para.push(self.sentence(s, Some(e.id)));
            if !more.is_empty() {
                para.push(sentences(more));
            }
            para.extend(people);
        }
        if !para.is_empty() {
            self.paragraphs.push(para.join(" "));
        }

        // ── svazky a děti ──
        for u in &card.unions {
            let para = self.union_paragraph(u);
            if !para.is_empty() {
                self.paragraphs.push(para);
            }
        }

        // ── kmotrovství a svědectví u cizích událostí ──
        let mut para = Vec::new();
        for role in ["godparent", "witness", "officiant", "midwife", "last_rites"] {
            let list: Vec<String> = roles
                .iter()
                .filter(|(r, _)| r == role)
                .map(|(_, t)| t.clone())
                .collect();
            if !list.is_empty() {
                let key = match role {
                    "godparent" => crate::i18n::text_sex("bio.was_godparent", sex),
                    "witness" => crate::i18n::text_sex("bio.was_witness", sex),
                    "midwife" => crate::i18n::text_sex("bio.was_midwife", sex),
                    "last_rites" => crate::i18n::text_sex("bio.was_last_rites", sex),
                    _ => crate::i18n::text_sex("bio.was_officiant", sex),
                };
                para.push(crate::i18n::fill(key, &[("list", &list.join("; "))]));
            }
        }
        if !para.is_empty() {
            self.paragraphs.push(para.join(" "));
        }

        // ── úmrtí a pohřeb ──
        let mut para = Vec::new();
        if let Some(d) = first(&card.events, "death") {
            let (date, place) = when_where(d);
            let age = match birth.and_then(|b| years_between(&b.date, &d.date, age_between)) {
                Some(Years::Between(min, max)) => years_text("bio.age", (min, max)),
                Some(Years::AtLeast(n)) => trn!("bio.age_min", n),
                Some(Years::AtMost(n)) => trn!("bio.age_max", n),
                None => String::new(),
            };
            let s = trs!("bio.died", sex, date = date, place = place, age = age);
            para.push(self.sentence(s, Some(d.id)));
            let causes: Vec<String> = d
                .details
                .iter()
                .filter(|x| x.kind == "cause" && !x.value.trim().is_empty())
                .map(|x| x.value.trim().to_string())
                .collect();
            if !causes.is_empty() {
                para.push(tr!("bio.cause", cause = join_and(causes)));
            }
            para.extend(self.roles_sentences(d));
        } else if !card.person.living {
            para.push(tr!("bio.died_unknown"));
        }
        if let Some(b) = first(&card.events, "burial") {
            let (date, place) = when_where(b);
            if !date.is_empty() || !place.is_empty() {
                let s = trs!("bio.buried", sex, date = date, place = place);
                para.push(self.sentence(s, Some(b.id)));
            }
            para.extend(self.roles_sentences(b));
        }
        if !para.is_empty() {
            self.paragraphs.push(para.join(" "));
        }

        // ── poznámky ──
        if self.options.notes {
            for n in card.notes.iter().filter(|n| n.kind == "note") {
                // řádky poznámky zůstanou (okno, text, PDF); konce řádků z Windows sjednotit
                let t = n.text.replace("\r\n", "\n").replace('\r', "\n");
                let t = t.trim();
                if !t.is_empty() {
                    self.paragraphs.push(t.to_string());
                }
            }
        }
        // prameny k osobě obecně
        if self.options.sources && self.extra.citations.contains_key(&None) {
            let marks = self.marks(None);
            self.paragraphs
                .push(tr!("bio.general_sources", marks = marks.trim()));
        }
    }

    fn union_paragraph(&mut self, u: &Union) -> String {
        let sex = self.sex;
        let mut para = Vec::new();
        let partner = u
            .partner
            .as_ref()
            .map(|p| self.refs.partner(p.id, with_years(p)));
        let marriage = first(&u.events, "marriage");
        match (marriage, &partner) {
            (Some(m), Some(p)) => {
                let (date, place) = when_where(m);
                let s = trs!("bio.married", sex, date = date, place = place, partner = p);
                para.push(self.sentence(s, Some(m.id)));
            }
            (Some(m), None) => {
                let (date, place) = when_where(m);
                let s = trs!("bio.married_unknown", sex, date = date, place = place);
                para.push(self.sentence(s, Some(m.id)));
            }
            (None, Some(p)) if u.kind != "partners" => {
                para.push(trs!(
                    "bio.married",
                    sex,
                    date = String::new(),
                    place = String::new(),
                    partner = p
                ));
            }
            (None, Some(p)) => para.push(trs!("bio.partner", sex, partner = p)),
            (None, None) => {}
        }
        if let Some(m) = marriage {
            para.extend(self.roles_sentences(m));
        }
        if let Some(d) = first(&u.events, "divorce") {
            let (date, _) = when_where(d);
            let s = tr!("bio.divorced", date = date);
            para.push(self.sentence(s, Some(d.id)));
        } else if u.kind == "divorced" {
            para.push(tr!("bio.divorced", date = String::new()));
        }
        if !u.children.is_empty() {
            let list = join_and(u.children.iter().map(|c| self.child_item(c)).collect());
            let n = u.children.len();
            para.push(if u.partner.is_some() {
                trn!("bio.children", n, list = list)
            } else {
                trn!("bio.children_alone", n, list = list)
            });
        }
        para.join(" ")
    }
}

/// Podrobnosti k narození a úmrtí příbuzných na časové ose: osoba → (narození, úmrtí),
/// každé jako „popis, místo“ hlavní události (stejně jako u vlastních událostí osoby).
type RelativeDetails = HashMap<PersonId, (String, String)>;

impl Store {
    fn relative_details(&self, card: &PersonCard) -> Result<RelativeDetails, StoreError> {
        let mut ids: Vec<PersonId> = Vec::new();
        if let Some(pf) = card.parents.first() {
            ids.extend([&pf.father, &pf.mother].into_iter().flatten().map(|p| p.id));
        }
        ids.extend(siblings(card).iter().map(|(_, p)| p.id));
        for u in &card.unions {
            ids.extend(u.partner.as_ref().map(|p| p.id));
            ids.extend(u.children.iter().map(|c| c.id));
        }
        // stejná událost, ze které bere datum seznam příbuzných (PersonRef)
        let mut stmt = self.conn.prepare(
            "SELECT e.description, coalesce(pl.name, '')
             FROM event e LEFT JOIN place pl ON pl.id = e.place_id
             WHERE e.person_id = ?1 AND e.kind = ?2
             ORDER BY e.is_primary DESC, e.id LIMIT 1",
        )?;
        let mut out = RelativeDetails::new();
        for id in ids {
            let mut one = |kind: &str| -> Result<String, StoreError> {
                let row: Option<(String, String)> = stmt
                    .query_row(rusqlite::params![id, kind], |r| Ok((r.get(0)?, r.get(1)?)))
                    .optional()
                    .map_err(StoreError::from)?;
                Ok(row
                    .map(|(d, p)| place_then_note(kind, &d, &p))
                    .unwrap_or_default())
            };
            let birth = one("birth")?;
            let death = one("death")?;
            out.insert(id, (birth, death));
        }
        Ok(out)
    }
}

/// Sourozenci s pojmenováním vztahu („bratr“, „nevlastní sestra“), každý jednou. Stejně jako
/// v knize rodu jen z rodiny vlastních rodičů, tedy ne děti nevlastního rodiče odjinud.
fn siblings(card: &PersonCard) -> Vec<(String, &PersonRef)> {
    let mut seen = HashSet::from([card.person.id]);
    let mut out = Vec::new();
    for pf in card.parents.iter().filter(|pf| pf.relation == "birth") {
        let paternal = pf.own_father().map(|_| &pf.paternal_half_siblings);
        let maternal = pf.own_mother().map(|_| &pf.maternal_half_siblings);
        let half = paternal.into_iter().chain(maternal).flatten();
        let all = pf.siblings.iter().map(|p| (false, p));
        for (half, p) in all.chain(half.map(|p| (true, p))) {
            if seen.insert(p.id) {
                let label = relationship_name(&RelName::Blood(BloodRel {
                    ga: 1,
                    gb: 1,
                    sex: p.sex,
                    half,
                    side: None,
                }));
                out.push((label, p));
            }
        }
    }
    out
}

/// Časová osa: vlastní události, svazky, narození dětí a za života osoby i narození
/// sourozenců a úmrtí blízkých.
fn timeline(card: &PersonCard, relatives_detail: &RelativeDetails) -> Vec<TimelineItem> {
    let born = first(&card.events, "birth").map(|e| e.date.as_str());
    let birth = born.and_then(point).map(|d| d.sort_key());
    let death = first(&card.events, "death").and_then(|e| timeline_key(&e.date));
    let mut items = Vec::new();
    let age = |date: &str| years_between(born?, date, age_between).map(Years::count);
    let detail = |e: &CardEvent| {
        if e.kind == "residence" {
            // první řádek je adresa, stojí hned za místem
            let more = e.description.trim().split_once('\n').map_or("", |x| x.1);
            return place_then_note(&e.kind, more, "")
                .lines()
                .fold(residence(e), |all, line| format!("{all}\n{line}"));
        }
        place_then_note(&e.kind, &e.description, &e.place)
    };
    let mut push = |date: &str, text: String, detail: String, own: bool| {
        let Some(sort) = timeline_key(date) else {
            if own && !date.trim().is_empty() {
                items.push(TimelineItem {
                    date: date.trim().to_string(),
                    age: None,
                    text,
                    detail,
                    own,
                    sort: i64::MAX,
                });
            }
            return;
        };
        items.push(TimelineItem {
            date: date.trim().to_string(),
            age: age(date),
            text,
            detail,
            own,
            sort,
        });
    };
    for e in &card.events {
        push(&e.date, crate::i18n::event_label(&e.kind), detail(e), true);
    }
    for u in &card.unions {
        let partner = u
            .partner
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_default();
        for e in &u.events {
            let mut d = partner.clone();
            if !e.place.trim().is_empty() {
                if !d.is_empty() {
                    d.push_str(", ");
                }
                d.push_str(e.place.trim());
            }
            push(&e.date, crate::i18n::event_label(&e.kind), d, true);
        }
        for c in &u.children {
            if let Some(b) = &c.birth {
                let rel = link_label(Link::Child(c.sex));
                push(
                    b,
                    trs!("bio.tl.born", Some(c.sex), relation = rel, name = c.name),
                    relatives_detail
                        .get(&c.id)
                        .map(|d| d.0.clone())
                        .unwrap_or_default(),
                    false,
                );
            }
        }
    }
    // narození sourozenců a úmrtí blízkých jen za života osoby
    let within = |d: &Option<String>| -> Option<String> {
        let date = d.as_ref()?;
        let at = timeline_key(date)?;
        if birth.is_some_and(|b| at < b) || death.is_some_and(|x| at > x) {
            return None;
        }
        Some(date.clone())
    };
    // bez data narození osoby nejde poznat, kdo se narodil po ní a kdo zemřel dřív
    let siblings = if birth.is_some() {
        siblings(card)
    } else {
        Vec::new()
    };
    for (rel, p) in &siblings {
        if let Some(b) = within(&p.birth) {
            push(
                &b,
                trs!("bio.tl.born", Some(p.sex), relation = rel, name = p.name),
                relatives_detail
                    .get(&p.id)
                    .map(|d| d.0.clone())
                    .unwrap_or_default(),
                false,
            );
        }
    }
    let mut relatives: Vec<(String, &PersonRef)> = Vec::new();
    if let Some(pf) = card.parents.first() {
        for p in [&pf.father, &pf.mother].into_iter().flatten() {
            relatives.push((link_label(Link::Parent(p.sex)), p));
        }
    }
    relatives.extend(siblings);
    for u in &card.unions {
        if let Some(p) = &u.partner {
            relatives.push((link_label(Link::Partner(&u.kind, p.sex)), p));
        }
        for c in &u.children {
            relatives.push((link_label(Link::Child(c.sex)), c));
        }
    }
    for (rel, p) in relatives {
        if let Some(d) = within(&p.death) {
            push(
                &d,
                trs!("bio.tl.died", Some(p.sex), relation = rel, name = p.name),
                relatives_detail
                    .get(&p.id)
                    .map(|d| d.1.clone())
                    .unwrap_or_default(),
                false,
            );
        }
    }
    items.sort_by_key(|i| (i.sort, !i.own));
    items
}

#[cfg(test)]
mod tests;
