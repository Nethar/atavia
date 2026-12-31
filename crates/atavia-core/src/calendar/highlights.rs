//! Kalendář roku, žebříčky, krajní místa, dětská úmrtnost a rekordy v rodině: společný výpočet pro okno Statistika
//! i pro stránku Statistika na webu.
//!
//! Výpočet pracuje jen s [`Input`]. Program ho naplní celým rodokmenem, web údaji
//! očištěnými podle ochrany soukromí, takže skrytý údaj se do výsledku nedostane.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::date::{DateQualifier, GenDate, PartialDate};
use crate::model::{PersonId, Sex};
use crate::places::area::PlaceIndex;
use crate::store::{Store, StoreError};

use super::child_mortality::{self, ChildMortality};
use super::data::{collate_key, parse_date};
use super::family_records::{self, RecordGroup};
use super::gregorian::{Ymd, days_in_month};
use super::stats::StatPerson;

/// Kolik řádků mají žebříčky.
pub const TOP: usize = 10;
/// Kolik záznamů (osob) se nejvýš vypíše u jednoho dne nebo místa; počet je vždy úplný.
pub const MAX_LISTED: usize = 50;
/// Přestupný rok: v kalendáři je i 29. únor.
const LEAP_YEAR: i32 = 2000;

/// Narození, svatba nebo úmrtí v daný den (u svatby oba partneři).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DayEntry {
    pub persons: Vec<StatPerson>,
    pub year: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalendarDay {
    pub month: u8,
    pub day: u8,
    pub count: usize,
    /// Sytost barvy políčka 1–4 (4 = nejvíc událostí).
    pub level: u8,
    /// Nejvýš [`MAX_LISTED`] záznamů od nejstaršího.
    pub entries: Vec<DayEntry>,
}

/// Kolik událostí připadá na který den v roce, bez ohledu na rok.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct YearCalendar {
    /// Jen dny s aspoň jednou událostí, podle pořadí v roce.
    pub days: Vec<CalendarDay>,
    /// Součty řádků (12 měsíců).
    pub months: Vec<usize>,
    /// Součty sloupců (dny 1–31).
    pub month_days: Vec<usize>,
    pub total: usize,
}

impl YearCalendar {
    pub fn day(&self, month: u8, day: u8) -> Option<&CalendarDay> {
        self.days
            .binary_search_by_key(&(month, day), |d| (d.month, d.day))
            .ok()
            .map(|i| &self.days[i])
    }
}

/// Existuje takový den aspoň v přestupném roce?
pub fn day_exists(month: u8, day: u8) -> bool {
    (1..=12).contains(&month) && day >= 1 && day <= days_in_month(LEAP_YEAR, month)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ranked {
    pub name: String,
    pub count: usize,
}

/// Rodina s nejvíc dětmi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LargeFamily {
    pub partners: Vec<StatPerson>,
    pub children: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    North,
    South,
    East,
    West,
}

/// Krajní místo rodokmenu a osoby, které tam mají událost.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtremePlace {
    pub side: Side,
    pub place: String,
    /// Zařazení od nejbližšího: obec, okres, kraj (jen co je známo).
    pub area: Vec<String>,
    pub lat: f64,
    pub lon: f64,
    /// Počet osob; vypsaných je nejvýš [`MAX_LISTED`].
    pub count: usize,
    pub persons: Vec<StatPerson>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Highlights {
    pub births: YearCalendar,
    pub weddings: YearCalendar,
    pub deaths: YearCalendar,
    pub male_names: Vec<Ranked>,
    pub female_names: Vec<Ranked>,
    pub occupations: Vec<Ranked>,
    pub large_families: Vec<LargeFamily>,
    /// Sever, jih, východ, západ; prázdné, když mají souřadnice míň než dvě místa.
    pub extremes: Vec<ExtremePlace>,
    pub child_mortality: ChildMortality,
    /// Svatby, rodiče, prarodiče a praprarodiče; jen skupiny, ve kterých něco je.
    pub family_records: Vec<RecordGroup>,
}

/// Událost osoby nebo svazku. Hlavní události patří v seznamu před ostatní téhož druhu.
pub(crate) struct InputEvent {
    pub kind: String,
    pub date: Option<GenDate>,
    pub place: String,
    pub description: String,
}

pub(crate) struct InputPerson {
    pub id: PersonId,
    pub name: String,
    pub given: String,
    pub sex: Sex,
    /// Osoba je zapsaná jako žijící a nemá údaj o úmrtí ani pohřbu.
    pub living: bool,
    pub events: Vec<InputEvent>,
}

pub(crate) struct InputFamily {
    pub partners: Vec<PersonId>,
    pub children: Vec<PersonId>,
    /// Dvojice (dítě, rodič), kde rodič není vlastní.
    pub not_own: HashSet<(PersonId, PersonId)>,
    pub divorced: bool,
    pub events: Vec<InputEvent>,
}

/// Podklady výpočtu.
pub(crate) struct Input {
    /// Ke kterému dni se počítá věk žijících.
    pub today: PartialDate,
    pub persons: Vec<InputPerson>,
    pub families: Vec<InputFamily>,
}

/// První vyplněné datum události daného druhu.
pub(super) fn first_date<'a>(events: &'a [InputEvent], kind: &str) -> Option<&'a GenDate> {
    events
        .iter()
        .filter(|e| e.kind == kind)
        .filter_map(|e| e.date.as_ref())
        .find(|d| !matches!(d, GenDate::Text(_)))
}

/// Datum události; když u `kind` žádné není, vezme se z náhradní (křest, pohřeb).
fn date_or<'a>(events: &'a [InputEvent], kind: &str, fallback: &str) -> Option<&'a GenDate> {
    first_date(events, kind).or_else(|| first_date(events, fallback))
}

/// Měsíc, den a rok přesného a úplného data.
fn full_day(date: &GenDate) -> Option<(u8, u8, i32)> {
    match date {
        GenDate::Single {
            date:
                PartialDate {
                    year,
                    month: Some(m),
                    day: Some(d),
                },
            qualifier: DateQualifier::Exact,
        } if day_exists(*m, *d) => Some((*m, *d, *year)),
        _ => None,
    }
}

/// Sytost 1–4: do čtyř událostí v nejplnějším dni přímo podle počtu, jinak poměrně.
fn level(count: usize, max: usize) -> u8 {
    if max <= 4 {
        count as u8
    } else {
        (count * 4).div_ceil(max) as u8
    }
}

fn year_calendar(entries: impl Iterator<Item = ((u8, u8, i32), Vec<StatPerson>)>) -> YearCalendar {
    let mut by_day: BTreeMap<(u8, u8), Vec<DayEntry>> = BTreeMap::new();
    for ((month, day, year), persons) in entries {
        by_day
            .entry((month, day))
            .or_default()
            .push(DayEntry { persons, year });
    }
    let max = by_day.values().map(Vec::len).max().unwrap_or(0);
    let mut out = YearCalendar {
        months: vec![0; 12],
        month_days: vec![0; 31],
        ..Default::default()
    };
    for ((month, day), mut entries) in by_day {
        let count = entries.len();
        out.months[month as usize - 1] += count;
        out.month_days[day as usize - 1] += count;
        out.total += count;
        entries.sort_by_key(|e| e.year);
        entries.truncate(MAX_LISTED);
        out.days.push(CalendarDay {
            month,
            day,
            count,
            level: level(count, max),
            entries,
        });
    }
    out
}

/// Nejčastější hodnoty, které se opakují. Velikost písmen a mezery navíc nerozhodují,
/// ukáže se nejčastější zápis.
fn ranking<'a>(values: impl Iterator<Item = &'a str>) -> Vec<Ranked> {
    let mut groups: HashMap<String, HashMap<String, usize>> = HashMap::new();
    for v in values {
        let v = v.split_whitespace().collect::<Vec<_>>().join(" ");
        if !v.is_empty() {
            *groups
                .entry(v.to_lowercase())
                .or_default()
                .entry(v)
                .or_default() += 1;
        }
    }
    let mut rows: Vec<Ranked> = groups
        .into_values()
        .filter_map(|spellings| {
            let count = spellings.values().sum();
            let (name, _) = spellings
                .into_iter()
                .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))?;
            (count > 1).then_some(Ranked { name, count })
        })
        .collect();
    rows.sort_by_cached_key(|r| {
        (
            std::cmp::Reverse(r.count),
            collate_key(&r.name),
            r.name.clone(),
        )
    });
    rows.truncate(TOP);
    rows
}

fn extremes(
    input: &Input,
    places: &PlaceIndex,
    person: &dyn Fn(PersonId) -> Option<StatPerson>,
) -> Vec<ExtremePlace> {
    // poloha → osoby podle místa, které souřadnice má; dům v obci bez vlastních
    // souřadnic se tak počítá k obci
    let mut spots: BTreeMap<i64, ((f64, f64), HashSet<PersonId>)> = BTreeMap::new();
    let mut add = |events: &[InputEvent], who: &[PersonId]| {
        for e in events.iter().filter(|e| !e.place.is_empty()) {
            if let Some(s) = places.spot(&e.place) {
                spots
                    .entry(s.id)
                    .or_insert_with(|| ((s.lat, s.lon), HashSet::new()))
                    .1
                    .extend(who);
            }
        }
    };
    for p in &input.persons {
        add(&p.events, &[p.id]);
    }
    for f in &input.families {
        add(&f.events, &f.partners);
    }
    spots.retain(|_, (_, who)| !who.is_empty());
    let distinct: HashSet<(u64, u64)> = spots
        .values()
        .map(|((lat, lon), _)| (lat.to_bits(), lon.to_bits()))
        .collect();
    if distinct.len() < 2 {
        return Vec::new();
    }
    [Side::North, Side::South, Side::East, Side::West]
        .into_iter()
        .filter_map(|side| {
            // jak daleko na danou stranu místo leží
            let reach = |(lat, lon): (f64, f64)| match side {
                Side::North => lat,
                Side::South => -lat,
                Side::East => lon,
                Side::West => -lon,
            };
            // při stejné poloze místo s více osobami, pak dřív založené
            let (id, (at, _)) = spots.iter().max_by(|a, b| {
                reach(a.1.0)
                    .total_cmp(&reach(b.1.0))
                    .then_with(|| a.1.1.len().cmp(&b.1.1.len()))
                    .then_with(|| b.0.cmp(a.0))
            })?;
            // osoby ze všech míst v témže bodě
            let who: HashSet<PersonId> = spots
                .values()
                .filter(|(other, _)| other == at)
                .flat_map(|(_, who)| who.iter().copied())
                .collect();
            let mut persons: Vec<StatPerson> = who.into_iter().filter_map(person).collect();
            persons.sort_by_cached_key(|p| (collate_key(&p.name), p.id));
            let count = persons.len();
            persons.truncate(MAX_LISTED);
            Some(ExtremePlace {
                side,
                place: places.name(*id).to_string(),
                area: places.area(*id),
                lat: at.0,
                lon: at.1,
                count,
                persons,
            })
        })
        .collect()
}

pub(crate) fn compute(input: &Input, places: &PlaceIndex) -> Highlights {
    let names: HashMap<PersonId, &str> = input
        .persons
        .iter()
        .map(|p| (p.id, p.name.as_str()))
        .collect();
    let person = |id: PersonId| {
        names.get(&id).map(|name| StatPerson {
            id,
            name: name.to_string(),
        })
    };
    let people = |ids: &[PersonId]| ids.iter().filter_map(|id| person(*id)).collect::<Vec<_>>();
    let life = |kind: &str, fallback: &str| {
        year_calendar(input.persons.iter().filter_map(|p| {
            let day = full_day(date_or(&p.events, kind, fallback)?)?;
            Some((day, people(&[p.id])))
        }))
    };
    let given = |sex: Sex| {
        ranking(
            input
                .persons
                .iter()
                .filter(|p| p.sex == sex)
                .map(|p| p.given.as_str()),
        )
    };
    // povolání zapsané u osoby víckrát se počítá jednou
    let occupations = input.persons.iter().flat_map(|p| {
        let mut seen = HashSet::new();
        p.events
            .iter()
            .filter(|e| e.kind == "occupation")
            .map(|e| crate::event_note::first_line(&e.description))
            .filter(move |d| seen.insert(d.to_lowercase()))
    });
    let mut large_families: Vec<LargeFamily> = input
        .families
        .iter()
        .filter(|f| f.children.len() > 1)
        .map(|f| LargeFamily {
            partners: people(&f.partners),
            children: f.children.len(),
        })
        .filter(|f| !f.partners.is_empty())
        .collect();
    large_families.sort_by_key(|f| std::cmp::Reverse(f.children));
    large_families.truncate(TOP);
    Highlights {
        births: life("birth", "baptism"),
        weddings: year_calendar(input.families.iter().filter_map(|f| {
            let who = people(&f.partners);
            let day = full_day(first_date(&f.events, "marriage")?)?;
            (!who.is_empty()).then_some((day, who))
        })),
        deaths: life("death", "burial"),
        male_names: given(Sex::Male),
        female_names: given(Sex::Female),
        occupations: ranking(occupations),
        large_families,
        extremes: extremes(input, places, &person),
        // jen narození a úmrtí: křest v dospělosti nebo pohřeb by věk zkreslily
        child_mortality: child_mortality::compute(input.persons.iter().filter_map(|p| {
            let day = |kind| {
                let (month, day, year) = full_day(first_date(&p.events, kind)?)?;
                Ymd::new(year, month, day)
            };
            Some((person(p.id)?, day("birth")?, day("death")?))
        })),
        family_records: family_records::compute(input, &person),
    }
}

impl Store {
    /// Kalendář roku, žebříčky a krajní místa celého rodokmenu.
    pub(crate) fn highlights(
        &self,
        data: &super::data::TreeData,
        today: Ymd,
    ) -> Result<Highlights, StoreError> {
        let mut persons: Vec<InputPerson> = data
            .persons
            .iter()
            .map(|p| InputPerson {
                id: p.id,
                name: p.name(),
                given: p.given.clone(),
                sex: p.sex,
                living: !p.deceased(),
                events: Vec::new(),
            })
            .collect();
        let mut families: Vec<InputFamily> = data
            .families
            .iter()
            .map(|f| InputFamily {
                partners: f.partners().collect(),
                children: f.children.iter().map(|(c, _)| *c).collect(),
                not_own: f.not_own.clone(),
                divorced: f.divorced,
                events: Vec::new(),
            })
            .collect();
        let person_index: HashMap<i64, usize> =
            persons.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
        let family_index: HashMap<i64, usize> = data
            .families
            .iter()
            .enumerate()
            .map(|(i, f)| (f.id, i))
            .collect();
        let mut stmt = self.conn.prepare(
            "SELECT e.person_id, e.family_id, e.kind, e.date_text, e.date_json,
                    coalesce(pl.name, ''), e.description
             FROM event e LEFT JOIN place pl ON pl.id = e.place_id
             ORDER BY e.is_primary DESC, e.sort_key IS NULL, e.sort_key, e.id",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let person: Option<i64> = r.get(0)?;
            let family: Option<i64> = r.get(1)?;
            let events = if let Some(&i) = person.and_then(|id| person_index.get(&id)) {
                &mut persons[i].events
            } else if let Some(&i) = family.and_then(|id| family_index.get(&id)) {
                &mut families[i].events
            } else {
                continue;
            };
            let text: String = r.get(3)?;
            events.push(InputEvent {
                kind: r.get(2)?,
                date: parse_date(r.get(4)?, &text),
                place: r.get(5)?,
                description: r.get(6)?,
            });
        }
        let input = Input {
            today: today.partial(),
            persons,
            families,
        };
        Ok(compute(&input, &self.place_index()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_of_colour() {
        assert_eq!([1, 2, 3].map(|c| level(c, 3)), [1, 2, 3]);
        assert_eq!([1, 5, 6, 20].map(|c| level(c, 20)), [1, 1, 2, 4]);
    }

    #[test]
    fn days_of_leap_year() {
        let days = (1..=12)
            .flat_map(|m| (1..=31).map(move |d| (m, d)))
            .filter(|(m, d)| day_exists(*m, *d))
            .count();
        assert_eq!(days, 366);
        assert!(day_exists(2, 29) && !day_exists(2, 30) && !day_exists(4, 31));
        assert!(!day_exists(0, 1) && !day_exists(13, 1) && !day_exists(1, 0));
    }

    #[test]
    fn ranking_merges_spelling() {
        let r = ranking(
            [
                "rolník", "Rolník", "rolník ", "kovář", "kovář", "mlynář", "",
            ]
            .into_iter(),
        );
        let r: Vec<_> = r.iter().map(|r| (r.name.as_str(), r.count)).collect();
        assert_eq!(r, [("rolník", 3), ("kovář", 2)]);
    }
}
