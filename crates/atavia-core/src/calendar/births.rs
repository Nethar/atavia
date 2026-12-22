//! Graf narození po desetiletích a po stoletích (společný pro program i web).

use serde::{Deserialize, Serialize};

use crate::date::GenDate;

use super::data::Fact;
use super::stats::century_label;

/// Tolik prázdných období za sebou se ještě kreslí; delší mezera se zkrátí na jeden
/// sloupec „…“, aby jedno dávné (nebo chybné) datum graf neroztáhlo.
const MAX_EMPTY: i32 = 8;

/// Sloupec grafu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BirthPeriod {
    /// Popisek pod sloupcem: „1850“, „19. století“, u vynechané mezery „…“.
    pub label: String,
    /// Celé období: „1850–1859“, „19. století“, u mezery její rozsah.
    pub title: String,
    pub count: usize,
    /// Zkrácená řada období bez narození.
    pub gap: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Births {
    pub decades: Vec<BirthPeriod>,
    pub centuries: Vec<BirthPeriod>,
    /// Kolik osob má známý rok narození.
    pub total: usize,
}

/// Rok narození pro graf: i přibližný; rozmezí, „před“ a „po“ se nepočítají.
pub(crate) fn birth_year(date: GenDate) -> Option<i32> {
    let fact = Fact {
        date: Some(date),
        ..Default::default()
    };
    fact.point().map(|d| d.year)
}

pub(crate) fn compute(years: &[i32]) -> Births {
    // roky před naším letopočtem jsou jedno společné období (-1)
    let decade = |y: i32| if y > 0 { y / 10 } else { -1 };
    let century = |y: i32| if y > 0 { (y - 1) / 100 } else { -1 };
    let decade_title = |a: i32, b: i32| {
        if b < 0 {
            tr!("stats.bc")
        } else {
            format!("{}–{}", (a * 10).max(1), b * 10 + 9)
        }
    };
    let century_title = |a: i32, b: i32| {
        let name = |k: i32| century_label(if k < 0 { 0 } else { k * 100 + 1 });
        if a == b {
            name(a)
        } else {
            format!("{} – {}", name(a), name(b))
        }
    };
    let decade_name = |k: i32| {
        if k < 0 {
            tr!("stats.bc")
        } else {
            (k * 10).to_string()
        }
    };
    Births {
        decades: periods(years.iter().map(|y| decade(*y)), decade_name, decade_title),
        centuries: periods(
            years.iter().map(|y| century(*y)),
            |k| century_title(k, k),
            century_title,
        ),
        total: years.len(),
    }
}

/// Souvislá řada období od prvního po poslední i s prázdnými mezi nimi.
fn periods(
    keys: impl Iterator<Item = i32>,
    label: impl Fn(i32) -> String,
    title: impl Fn(i32, i32) -> String,
) -> Vec<BirthPeriod> {
    let mut counts = std::collections::BTreeMap::new();
    for k in keys {
        *counts.entry(k).or_insert(0usize) += 1;
    }
    let period = |k: i32, count: usize| BirthPeriod {
        label: label(k),
        title: title(k, k),
        count,
        gap: false,
    };
    let mut out = Vec::new();
    let mut last: Option<i32> = None;
    for (k, count) in counts {
        if let Some(l) = last {
            if k - l - 1 > MAX_EMPTY {
                out.push(BirthPeriod {
                    label: "…".into(),
                    title: title(l + 1, k - 1),
                    count: 0,
                    gap: true,
                });
            } else {
                out.extend((l + 1..k).map(|e| period(e, 0)));
            }
        }
        out.push(period(k, count));
        last = Some(k);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn short(p: &[BirthPeriod]) -> Vec<(&str, usize)> {
        p.iter().map(|p| (p.label.as_str(), p.count)).collect()
    }

    #[test]
    fn decades_and_centuries() {
        let b = compute(&[1859, 1850, 1871, 1900, 1901]);
        assert_eq!(b.total, 5);
        assert_eq!(
            short(&b.decades),
            [
                ("1850", 2),
                ("1860", 0),
                ("1870", 1),
                ("1880", 0),
                ("1890", 0),
                ("1900", 2)
            ]
        );
        assert_eq!(b.decades[0].title, "1850–1859");
        // rok 1900 patří ještě do 19. století
        assert_eq!(
            short(&b.centuries),
            [("19. století", 4), ("20. století", 1)]
        );
        assert_eq!(compute(&[]), Births::default());
    }

    #[test]
    fn long_gap_is_shortened() {
        let b = compute(&[-40, -5, 18, 1850]);
        assert_eq!(
            short(&b.decades),
            [
                ("před naším letopočtem", 2),
                ("0", 0),
                ("10", 1),
                ("…", 0),
                ("1850", 1)
            ]
        );
        assert_eq!(b.decades[3].title, "20–1849");
        assert!(b.decades[3].gap);
    }

    #[test]
    fn uncertain_dates() {
        let year = |t: &str| birth_year(GenDate::parse_legacy(t).unwrap());
        assert_eq!(year("asi 1850"), Some(1850));
        assert_eq!(year("před 1850"), None);
        assert_eq!(year("1850 – 1860"), None);
    }
}
