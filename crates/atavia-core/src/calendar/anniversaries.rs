//! Výročí narození, úmrtí a svatby pro zvolený den, měsíc, rok nebo nejbližší dny.

use serde::{Deserialize, Serialize};

use crate::model::PersonId;
use crate::store::{Store, StoreError};

use super::data::{PersonInfo, TreeData};
use super::gregorian::{Ymd, days_in_month, is_leap};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnniversaryKind {
    Birth,
    Death,
    Wedding,
}

/// Lidový název výročí svatby, např. 25 → „stříbrná svatba“. Jen v jazyce programu
/// (každá země má své tradice; bez překladu se název neuvádí, čeština se nedoplňuje).
pub fn wedding_name(years: i32) -> Option<String> {
    crate::i18n::text_own(&format!("wedding.{years}")).map(str::to_string)
}

/// Osoba ve výročí.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnniversaryPerson {
    pub id: PersonId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Anniversary {
    pub kind: AnniversaryKind,
    pub month: u8,
    /// Den (u výročí za celý měsíc může chybět).
    pub day: Option<u8>,
    /// Rok původní události.
    pub year: i32,
    /// Kolikáté výročí v roce, ke kterému se počítá.
    pub years: i32,
    pub persons: Vec<AnniversaryPerson>,
    /// Oslavenec (u svatby oba partneři) žije.
    pub living: bool,
    /// Manželství skončilo rozvodem.
    pub divorced: bool,
    /// Datum je jen přibližné (okolo, odhadem, spočteno).
    pub approximate: bool,
    /// Kulaté výročí (5, 10, 15 … let).
    pub round: bool,
    /// Původní datum, jak je zapsané v rodokmenu.
    pub date: String,
    /// Popis: „76. narozeniny“, „50. výročí svatby – zlatá svatba“.
    pub label: String,
    /// Dny do výročí (u nejbližších výročí; 0 = dnes).
    pub days_until: Option<i64>,
    /// Datum výročí v roce, ke kterému se počítá (je-li den známý).
    pub on: Option<Ymd>,
}

impl Anniversary {
    /// Jména oslavenců („Jan Novák a Marie Nováková“).
    pub fn names(&self) -> String {
        self.persons
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>()
            .join(" a ")
    }
}

/// Která výročí zahrnout (jako ve formuláři Kalendář v Ancestry 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnniversaryFilter {
    pub births_living: bool,
    pub births_deceased: bool,
    pub deaths: bool,
    pub weddings_living: bool,
    pub weddings_deceased: bool,
    /// I svatby, které skončily rozvodem.
    pub divorced: bool,
    /// I přibližná data (okolo, odhadem).
    pub approximate: bool,
}

impl Default for AnniversaryFilter {
    fn default() -> Self {
        Self {
            births_living: true,
            births_deceased: true,
            deaths: true,
            weddings_living: true,
            weddings_deceased: true,
            divorced: false,
            approximate: true,
        }
    }
}

/// Událost, jejíž výročí se dá slavit.
#[derive(Debug, Clone)]
pub(crate) struct Occasion {
    pub kind: AnniversaryKind,
    pub month: u8,
    pub day: Option<u8>,
    pub year: i32,
    pub persons: Vec<AnniversaryPerson>,
    pub living: bool,
    pub divorced: bool,
    pub approximate: bool,
    pub date: String,
    /// Jednoznačný klíč (pro UID v kalendáři .ics).
    pub key: String,
    /// Doplněk ke jménu do kalendáře, např. „1950–2010“.
    pub life: String,
}

fn person_ref(p: &PersonInfo) -> AnniversaryPerson {
    AnniversaryPerson {
        id: p.id,
        name: p.name(),
    }
}

fn life_years(p: &PersonInfo) -> String {
    let y = |f: &super::data::Fact| {
        f.point().map(|d| d.year.to_string()).or_else(|| {
            // „19xx“
            crate::date::unclear::year_text(&f.text).map(str::to_string)
        })
    };
    match (y(&p.birth), y(&p.death)) {
        (Some(b), Some(d)) => format!("{b}–{d}"),
        (Some(b), None) if p.deceased() => format!("{b}–?"),
        (Some(b), None) => format!("*{b}"),
        (None, Some(d)) => format!("†{d}"),
        (None, None) => String::new(),
    }
}

/// Všechny události s alespoň měsícem a rokem, ke kterým se dá spočítat výročí.
pub(crate) fn occasions(data: &TreeData, filter: &AnniversaryFilter) -> Vec<Occasion> {
    let mut out = Vec::new();
    let month_date = |f: &super::data::Fact| -> Option<(i32, u8, Option<u8>, bool)> {
        if let Some((d, approx)) = f.full() {
            return Some((d.year, d.month, Some(d.day), approx));
        }
        let p = f.point()?;
        let exact = matches!(
            f.date,
            Some(crate::date::GenDate::Single {
                qualifier: crate::date::DateQualifier::Exact,
                ..
            })
        );
        Some((p.year, p.month?, None, !exact))
    };
    for p in &data.persons {
        let deceased = p.deceased();
        if ((deceased && filter.births_deceased) || (!deceased && filter.births_living))
            && let Some((year, month, day, approx)) = month_date(&p.birth)
        {
            out.push(Occasion {
                kind: AnniversaryKind::Birth,
                month,
                day,
                year,
                persons: vec![person_ref(p)],
                living: !deceased,
                divorced: false,
                approximate: approx,
                date: p.birth.text.clone(),
                key: format!("birth-{}", p.id),
                life: life_years(p),
            });
        }
        if filter.deaths
            && let Some((year, month, day, approx)) = month_date(&p.death)
        {
            out.push(Occasion {
                kind: AnniversaryKind::Death,
                month,
                day,
                year,
                persons: vec![person_ref(p)],
                living: false,
                divorced: false,
                approximate: approx,
                date: p.death.text.clone(),
                key: format!("death-{}", p.id),
                life: life_years(p),
            });
        }
    }
    for f in &data.families {
        if !f.is_marriage() || (f.divorced && !filter.divorced) {
            continue;
        }
        let Some((year, month, day, approx)) = month_date(&f.marriage) else {
            continue;
        };
        let partners: Vec<&PersonInfo> = f.partners().filter_map(|id| data.person(id)).collect();
        let living = !partners.is_empty() && partners.iter().all(|p| !p.deceased());
        if (living && !filter.weddings_living) || (!living && !filter.weddings_deceased) {
            continue;
        }
        out.push(Occasion {
            kind: AnniversaryKind::Wedding,
            month,
            day,
            year,
            persons: partners.iter().map(|p| person_ref(p)).collect(),
            living,
            divorced: f.divorced,
            approximate: approx,
            date: f.marriage.text.clone(),
            key: format!("wedding-{}", f.id),
            life: String::new(),
        });
    }
    if !filter.approximate {
        out.retain(|o| !o.approximate);
    }
    out
}

/// Popis výročí, např. „76. narozeniny“.
pub fn anniversary_label(kind: AnniversaryKind, years: i32, living: bool) -> String {
    match kind {
        AnniversaryKind::Birth if living => tr!("anniversary.birthday", n = years),
        AnniversaryKind::Birth => tr!("anniversary.birth", n = years),
        AnniversaryKind::Death => tr!("anniversary.death", n = years),
        AnniversaryKind::Wedding => match wedding_name(years) {
            Some(name) => tr!("anniversary.wedding_named", n = years, name = name),
            None => tr!("anniversary.wedding", n = years),
        },
    }
}

/// Den výročí v daném roce (29. 2. se v nepřestupném roce slaví 28. 2.).
fn day_in_year(year: i32, month: u8, day: u8) -> Ymd {
    let day = if month == 2 && day == 29 && !is_leap(year) {
        28
    } else {
        day.min(days_in_month(year, month))
    };
    Ymd { year, month, day }
}

fn to_anniversary(o: &Occasion, in_year: i32) -> Option<Anniversary> {
    let years = in_year - o.year;
    if years <= 0 {
        return None;
    }
    Some(Anniversary {
        kind: o.kind,
        month: o.month,
        day: o.day,
        year: o.year,
        years,
        persons: o.persons.clone(),
        living: o.living,
        divorced: o.divorced,
        approximate: o.approximate,
        round: years % 5 == 0,
        date: o.date.clone(),
        label: anniversary_label(o.kind, years, o.living),
        days_until: None,
        on: o.day.map(|d| day_in_year(in_year, o.month, d)),
    })
}

fn sort(list: &mut [Anniversary]) {
    let kind_order = |k: AnniversaryKind| match k {
        AnniversaryKind::Birth => 0,
        AnniversaryKind::Wedding => 1,
        AnniversaryKind::Death => 2,
    };
    list.sort_by(|a, b| {
        (a.month, a.day.unwrap_or(0), kind_order(a.kind), a.year)
            .cmp(&(b.month, b.day.unwrap_or(0), kind_order(b.kind), b.year))
            .then_with(|| a.names().cmp(&b.names()))
    });
}

/// Rozsah výročí.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnniversaryScope {
    /// Jen zvolený den.
    Day,
    /// Celý měsíc zvoleného dne (i události bez známého dne).
    Month,
    /// Celý rok (jen události se známým dnem).
    Year,
}

impl Store {
    /// Výročí ve zvolený den, měsíc nebo rok; počet let se počítá k roku `date`.
    pub fn anniversaries(
        &self,
        date: Ymd,
        scope: AnniversaryScope,
        filter: &AnniversaryFilter,
    ) -> Result<Vec<Anniversary>, StoreError> {
        let data = self.calendar_data()?;
        let mut list: Vec<Anniversary> = occasions(&data, filter)
            .iter()
            .filter(|o| match scope {
                AnniversaryScope::Year => o.day.is_some(),
                AnniversaryScope::Month => o.month == date.month,
                AnniversaryScope::Day => {
                    o.month == date.month
                        && o.day
                            .is_some_and(|d| day_in_year(date.year, o.month, d) == date)
                }
            })
            .filter_map(|o| to_anniversary(o, date.year))
            .collect();
        sort(&mut list);
        Ok(list)
    }

    /// Výročí dnes a v příštích `days` dnech, seřazená od nejbližšího.
    pub fn upcoming_anniversaries(
        &self,
        today: Ymd,
        days: u32,
        filter: &AnniversaryFilter,
    ) -> Result<Vec<Anniversary>, StoreError> {
        let data = self.calendar_data()?;
        let end = today.to_days() + days as i64;
        let mut list = Vec::new();
        for o in occasions(&data, filter) {
            let Some(day) = o.day else { continue };
            // výročí letos, nebo příští rok (přes Nový rok)
            for year in [today.year, today.year + 1] {
                let on = day_in_year(year, o.month, day);
                let n = on.to_days();
                if n >= today.to_days()
                    && n <= end
                    && let Some(mut a) = to_anniversary(&o, year)
                {
                    a.days_until = Some(n - today.to_days());
                    list.push(a);
                }
            }
        }
        list.sort_by(|a, b| {
            a.days_until
                .cmp(&b.days_until)
                .then_with(|| b.round.cmp(&a.round))
                .then_with(|| a.names().cmp(&b.names()))
        });
        Ok(list)
    }
}
