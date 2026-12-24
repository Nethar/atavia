//! Statistika rodokmenu: počty, nejstarší a nejmladší, průměrné věky, generace
//! a zajímavosti (měsíce a dny s nejvíce narozeními, úmrtími a svatbami …).

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::date::{DateQualifier, GenDate, PartialDate};
use crate::model::{PersonId, Sex};
use crate::store::{Store, StoreError};

use super::age::{Age, Moment};
use super::births::{self, Births};
use super::data::{Fact, PersonInfo, TreeData};
use super::gregorian::{Ymd, month_locative, weekday_locative};
use super::highlights::Highlights;

/// Žijící osoby starší než tolik let (bez údaje o úmrtí) se nepočítají mezi žijící.
pub const MAX_LIVING_AGE: f64 = 110.0;
/// Vyšší věk je chyba v datech (překlep v roce) a mezi rekordy nepatří.
pub(crate) const MAX_AGE: i32 = 120;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatPerson {
    pub id: PersonId,
    pub name: String,
}

/// Osoba a její věk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonAge {
    pub person: StatPerson,
    /// Věk slovy („72 let, 3 měsíce a 5 dní“, při neúplném datu „72 ±1 rok“).
    pub age: String,
    pub years: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupStats {
    /// „Muži“, „Ženy“, „Všichni“
    pub label: String,
    pub count: usize,
    pub living: usize,
    pub oldest_deceased: Option<PersonAge>,
    pub youngest_deceased: Option<PersonAge>,
    pub oldest_living: Option<PersonAge>,
    pub youngest_living: Option<PersonAge>,
    /// Průměrná délka života v letech (z kolika osob).
    pub avg_lifespan: Option<f64>,
    pub lifespan_count: usize,
    pub avg_first_marriage: Option<f64>,
    pub first_marriage_count: usize,
    pub avg_first_child: Option<f64>,
    pub first_child_count: usize,
    /// Nejčastější jména (při shodě více).
    pub common_names: Vec<String>,
    pub common_name_count: usize,
}

/// Rekord, např. „Nejmladší nevěsta“.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub label: String,
    pub value: String,
    pub persons: Vec<StatPerson>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CenturyStats {
    /// „19. století“
    pub label: String,
    pub births: usize,
    pub avg_lifespan: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeStatistics {
    pub people: usize,
    pub living: usize,
    pub men: usize,
    pub men_living: usize,
    pub women: usize,
    pub women_living: usize,
    pub unknown_sex: usize,
    pub families: usize,
    pub marriages: usize,
    pub divorces: usize,
    /// Nejdelší řada rodič → dítě → vnouče … (počet generací).
    pub generations: usize,
    pub places: usize,
    pub earliest_birth: Option<PersonAge>,
    pub latest_birth: Option<PersonAge>,
    /// Muži, ženy, všichni.
    pub groups: Vec<GroupStats>,
    pub records: Vec<Record>,
    /// Po měsících: [narození, úmrtí, svatby].
    pub months: Vec<[usize; 3]>,
    /// Po dnech v týdnu od pondělí: [narození, úmrtí, svatby].
    pub weekdays: Vec<[usize; 3]>,
    pub centuries: Vec<CenturyStats>,
    /// Graf narození po desetiletích a stoletích.
    pub births: Births,
    /// Zajímavosti větami („Nejvíce lidí se narodilo v březnu (12).“).
    pub trivia: Vec<String>,
    /// Osoby bez údaje o úmrtí, které by byly starší než [`MAX_LIVING_AGE`].
    pub ignored_old_living: usize,
    /// Kalendář roku, žebříčky a krajní místa.
    pub highlights: Highlights,
}

fn stat_person(p: &PersonInfo) -> StatPerson {
    StatPerson {
        id: p.id,
        name: p.name(),
    }
}

/// Věk v letech i s částí roku (pro průměry).
fn years(age: Age) -> f64 {
    age.days as f64 / 365.2425
}

fn person_age(p: &PersonInfo, age: Age) -> PersonAge {
    PersonAge {
        person: stat_person(p),
        age: age.phrase(),
        years: years(age),
    }
}

/// Přesné datum s alespoň měsícem (pro tabulky měsíců a dnů).
fn exact(f: &Fact) -> Option<PartialDate> {
    match f.date.as_ref()? {
        GenDate::Single {
            date,
            qualifier: DateQualifier::Exact,
        } => Some(*date),
        _ => None,
    }
}

fn avg(sum: f64, n: usize) -> Option<f64> {
    (n > 0).then_some(sum / n as f64)
}

pub(crate) fn century_label(year: i32) -> String {
    if year > 0 {
        tr!("stats.century", n = (year - 1) / 100 + 1)
    } else {
        tr!("stats.bc")
    }
}

/// Nejdelší řada generací (rodič → dítě …) v rodokmenu.
fn generations(data: &TreeData) -> usize {
    let mut children: HashMap<PersonId, Vec<PersonId>> = HashMap::new();
    for f in &data.families {
        for parent in f.partners() {
            children
                .entry(parent)
                .or_default()
                .extend(f.children.iter().map(|(c, _)| *c));
        }
    }
    let mut depth: HashMap<PersonId, usize> = HashMap::new();
    let mut best = 0;
    for p in &data.persons {
        // iterativní prohledávání do hloubky (bez rekurze, i pro velmi dlouhé řady)
        let mut stack = vec![(p.id, false)];
        let mut on_path = HashSet::new();
        while let Some((id, done)) = stack.pop() {
            if depth.contains_key(&id) && !done {
                continue;
            }
            if done {
                on_path.remove(&id);
                let d = 1 + children
                    .get(&id)
                    .map(|cs| {
                        cs.iter()
                            .filter_map(|c| depth.get(c))
                            .max()
                            .copied()
                            .unwrap_or(0)
                    })
                    .unwrap_or(0);
                depth.insert(id, d);
                continue;
            }
            on_path.insert(id);
            stack.push((id, true));
            for c in children.get(&id).into_iter().flatten() {
                // smyčka v datech (osoba vlastním předkem) se přeskočí
                if !depth.contains_key(c) && !on_path.contains(c) {
                    stack.push((*c, false));
                }
            }
        }
        best = best.max(depth.get(&p.id).copied().unwrap_or(0));
    }
    best
}

/// Nejčastější hodnoty a jejich počet.
fn most_common<'a>(values: impl Iterator<Item = &'a str>) -> (Vec<String>, usize) {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for v in values.filter(|v| !v.trim().is_empty()) {
        *counts.entry(v).or_default() += 1;
    }
    let max = counts.values().copied().max().unwrap_or(0);
    let mut names: Vec<String> = counts
        .into_iter()
        .filter(|(_, c)| *c == max)
        .map(|(n, _)| n.to_string())
        .collect();
    names.sort_by_key(|n| super::data::collate_key(n));
    (names, max)
}

/// Věta o nejčastějším a nejvzácnějším měsíci či dni.
fn extremes_sentences(
    counts: &[usize],
    names: &[String],
    most: &str,
    least: &str,
    out: &mut Vec<String>,
) {
    let max = counts.iter().copied().max().unwrap_or(0);
    let min = counts.iter().copied().min().unwrap_or(0);
    if max == 0 || max == min {
        return;
    }
    let list = |v: usize| {
        counts
            .iter()
            .enumerate()
            .filter(|(_, c)| **c == v)
            .map(|(i, _)| names[i].as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    out.push(tr!("stats.extreme", what = most, when = list(max), n = max));
    out.push(tr!(
        "stats.extreme",
        what = least,
        when = list(min),
        n = min
    ));
}

impl Store {
    /// Statistika celého rodokmenu; věk žijících se počítá k datu `today`.
    pub fn tree_statistics(&self, today: Ymd) -> Result<TreeStatistics, StoreError> {
        let data = self.calendar_data()?;
        let now = Moment::exact(today.partial());
        let unions = data.unions_of();

        let birth = |p: &PersonInfo| p.birth.moment();
        let first_marriage = |p: &PersonInfo| -> Option<Moment> {
            unions
                .get(&p.id)?
                .iter()
                .filter(|&&i| data.families[i].is_marriage())
                .filter_map(|&i| data.families[i].marriage.moment())
                .min_by_key(|d| d.approx_days())
        };
        let first_child = |p: &PersonInfo| -> Option<Moment> {
            unions
                .get(&p.id)?
                .iter()
                .flat_map(|&i| {
                    let f = &data.families[i];
                    f.children
                        .iter()
                        .filter(|(c, own)| *own && !f.not_own.contains(&(*c, p.id)))
                })
                .filter_map(|(c, _)| data.person(*c)?.birth.moment())
                .min_by_key(|d| d.approx_days())
        };

        let mut ignored_old_living = 0;
        let mut groups = Vec::new();
        for (label, sex) in [
            (tr!("stats.men"), Some(Sex::Male)),
            (tr!("stats.women"), Some(Sex::Female)),
            (tr!("stats.everyone"), None),
        ] {
            let members: Vec<&PersonInfo> = data
                .persons
                .iter()
                .filter(|p| sex.is_none_or(|s| p.sex == s))
                .collect();
            let mut g = GroupStats {
                label,
                count: members.len(),
                living: members.iter().filter(|p| !p.deceased()).count(),
                oldest_deceased: None,
                youngest_deceased: None,
                oldest_living: None,
                youngest_living: None,
                avg_lifespan: None,
                lifespan_count: 0,
                avg_first_marriage: None,
                first_marriage_count: 0,
                avg_first_child: None,
                first_child_count: 0,
                common_names: Vec::new(),
                common_name_count: 0,
            };
            let mut lifespan_sum = 0.0;
            let mut marriage_sum = 0.0;
            let mut child_sum = 0.0;
            // nejvyšší a nejnižší věk; při shodě zůstává první osoba
            let mut dead: [Option<(&PersonInfo, Age)>; 2] = [None, None];
            let mut alive: [Option<(&PersonInfo, Age)>; 2] = [None, None];
            fn keep<'a>(
                slots: &mut [Option<(&'a PersonInfo, Age)>; 2],
                p: &'a PersonInfo,
                age: Age,
            ) {
                for (slot, highest) in slots.iter_mut().zip([true, false]) {
                    if slot
                        .as_ref()
                        .is_none_or(|(_, best)| age.rank(best, highest).is_lt())
                    {
                        *slot = Some((p, age));
                    }
                }
            }
            for p in &members {
                let Some(b) = birth(p) else { continue };
                if p.deceased() {
                    if let Some(d) = p.death.moment()
                        && let Some(age) = Age::between(b, d)
                    {
                        lifespan_sum += years(age);
                        g.lifespan_count += 1;
                        if age.years <= MAX_AGE {
                            keep(&mut dead, p, age);
                        }
                    }
                } else if let Some(age) = Age::between(b, now) {
                    if f64::from(age.years) >= MAX_LIVING_AGE {
                        if sex.is_none() {
                            ignored_old_living += 1;
                        }
                    } else {
                        keep(&mut alive, p, age);
                    }
                }
                if let Some(m) = first_marriage(p)
                    && let Some(age) = Age::between(b, m)
                {
                    marriage_sum += years(age);
                    g.first_marriage_count += 1;
                }
                if let Some(c) = first_child(p)
                    && let Some(age) = Age::between(b, c)
                {
                    child_sum += years(age);
                    g.first_child_count += 1;
                }
            }
            let shown = |slot: Option<(&PersonInfo, Age)>| slot.map(|(p, age)| person_age(p, age));
            [g.oldest_deceased, g.youngest_deceased] = dead.map(shown);
            [g.oldest_living, g.youngest_living] = alive.map(shown);
            g.avg_lifespan = avg(lifespan_sum, g.lifespan_count);
            g.avg_first_marriage = avg(marriage_sum, g.first_marriage_count);
            g.avg_first_child = avg(child_sum, g.first_child_count);
            (g.common_names, g.common_name_count) =
                most_common(members.iter().map(|p| p.given.as_str()));
            groups.push(g);
        }

        // Rekordy
        let mut records = Vec::new();
        // počet dětí
        let mut kids: HashMap<PersonId, HashSet<PersonId>> = HashMap::new();
        for f in &data.families {
            for parent in f.partners() {
                kids.entry(parent)
                    .or_default()
                    .extend(f.children.iter().map(|(c, _)| *c));
            }
        }
        let most_kids = kids.values().map(|k| k.len()).max().unwrap_or(0);
        if most_kids > 0 {
            let mut who: Vec<&PersonInfo> = kids
                .iter()
                .filter(|(_, k)| k.len() == most_kids)
                .filter_map(|(id, _)| data.person(*id))
                .collect();
            who.sort_by_key(|p| p.sort_name());
            records.push(Record {
                label: tr!("stats.most_children"),
                value: most_kids.to_string(),
                persons: who.into_iter().map(stat_person).collect(),
            });
        }
        let (surnames, surname_count) = most_common(data.persons.iter().map(|p| {
            if p.birth_surname.is_empty() {
                p.surname.as_str()
            } else {
                p.birth_surname.as_str()
            }
        }));
        if surname_count > 0 {
            records.push(Record {
                label: tr!("stats.common_surname"),
                value: tr!("stats.times", what = surnames.join(", "), n = surname_count),
                persons: Vec::new(),
            });
        }
        // sourozenci: nejvíce dětí v jedné rodině
        if let Some(f) = data.families.iter().max_by_key(|f| f.children.len())
            && f.children.len() > 1
        {
            records.push(Record {
                label: tr!("stats.largest_family"),
                value: trn!("stats.children", f.children.len()),
                persons: f
                    .partners()
                    .filter_map(|id| data.person(id))
                    .map(stat_person)
                    .collect(),
            });
        }

        // Měsíce a dny v týdnu
        let mut months = vec![[0usize; 3]; 12];
        let mut weekdays = vec![[0usize; 3]; 7];
        let mut count = |d: Option<PartialDate>, col: usize| {
            let Some(d) = d else { return };
            if let Some(m) = d.month {
                months[m as usize - 1][col] += 1;
                if let Some(day) = d.day
                    && let Some(ymd) = Ymd::new(d.year, m, day)
                {
                    weekdays[ymd.weekday()][col] += 1;
                }
            }
        };
        for p in &data.persons {
            count(exact(&p.birth), 0);
            count(exact(&p.death), 1);
        }
        for f in data.families.iter().filter(|f| f.is_marriage()) {
            count(exact(&f.marriage), 2);
        }
        let mut trivia = Vec::new();
        for (col, most, least) in [
            (0, tr!("stats.most_born"), tr!("stats.least_born")),
            (1, tr!("stats.most_died"), tr!("stats.least_died")),
            (2, tr!("stats.most_weddings"), tr!("stats.least_weddings")),
        ] {
            let month_names: Vec<String> = (1..=12).map(month_locative).collect();
            let weekday_names: Vec<String> = (0..7).map(weekday_locative).collect();
            let m: Vec<usize> = months.iter().map(|r| r[col]).collect();
            extremes_sentences(&m, &month_names, &most, &least, &mut trivia);
            let w: Vec<usize> = weekdays.iter().map(|r| r[col]).collect();
            extremes_sentences(&w, &weekday_names, &most, &least, &mut trivia);
        }

        // Po stoletích
        let mut by_century: HashMap<i32, (usize, f64, usize)> = HashMap::new();
        for p in &data.persons {
            let Some(b) = birth(p) else { continue };
            let c = by_century
                .entry((b.date.year - 1).div_euclid(100))
                .or_default();
            c.0 += 1;
            if p.deceased()
                && let Some(d) = p.death.moment()
                && let Some(age) = Age::between(b, d)
            {
                c.1 += years(age);
                c.2 += 1;
            }
        }
        let mut keys: Vec<i32> = by_century.keys().copied().collect();
        keys.sort();
        let centuries = keys
            .into_iter()
            .map(|k| {
                let (births, sum, n) = by_century[&k];
                CenturyStats {
                    label: century_label(k * 100 + 1),
                    births,
                    avg_lifespan: avg(sum, n),
                }
            })
            .collect();

        let with_birth: Vec<(&PersonInfo, Moment)> = data
            .persons
            .iter()
            .filter_map(|p| Some((p, birth(p)?)))
            .collect();
        let birth_years: Vec<i32> = with_birth.iter().map(|(_, d)| d.date.year).collect();
        let earliest = with_birth.iter().min_by_key(|(_, d)| d.approx_days());
        let latest = with_birth.iter().max_by_key(|(_, d)| d.approx_days());
        let born = |e: Option<&(&PersonInfo, Moment)>| {
            e.map(|(p, _)| PersonAge {
                person: stat_person(p),
                age: p.birth.text.clone(),
                years: 0.0,
            })
        };

        let places: usize = self
            .conn
            .query_row("SELECT count(*) FROM place", [], |r| r.get::<_, i64>(0))?
            as usize;
        let count_sex = |s: Sex, living: bool| {
            data.persons
                .iter()
                .filter(|p| p.sex == s && (!living || !p.deceased()))
                .count()
        };
        Ok(TreeStatistics {
            people: data.persons.len(),
            living: data.persons.iter().filter(|p| !p.deceased()).count(),
            men: count_sex(Sex::Male, false),
            men_living: count_sex(Sex::Male, true),
            women: count_sex(Sex::Female, false),
            women_living: count_sex(Sex::Female, true),
            unknown_sex: count_sex(Sex::Unknown, false),
            families: data.families.len(),
            marriages: data.families.iter().filter(|f| f.is_marriage()).count(),
            divorces: data.families.iter().filter(|f| f.divorced).count(),
            generations: generations(&data),
            places,
            earliest_birth: born(earliest),
            latest_birth: born(latest),
            groups,
            records,
            months,
            weekdays,
            centuries,
            births: births::compute(&birth_years),
            trivia,
            ignored_old_living,
            highlights: self.highlights(&data, today)?,
        })
    }
}

/// Roky slovy pro průměry („asi 64 let“).
pub fn years_text(years: f64) -> String {
    trn!("time.years", years.round() as i64)
}
