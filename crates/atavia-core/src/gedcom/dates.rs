//! Převod dat mezi GEDCOM (`ABT 12 MAR 1890`) a modelem ([`GenDate`]).

use crate::date::{DateQualifier, GenDate, PartialDate, unclear};

const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

/// Měsíce i v jiných jazycích, které se v GEDCOM souborech objevují.
fn month(word: &str) -> Option<u8> {
    let w = word.trim_end_matches('.').to_uppercase();
    if let Some(i) = MONTHS.iter().position(|m| *m == w) {
        return Some(i as u8 + 1);
    }
    let prefix: String = w.chars().take(3).collect();
    let alt = [
        ("JAN", 1),
        ("FEB", 2),
        ("MÄR", 3),
        ("MRZ", 3),
        ("MAR", 3),
        ("APR", 4),
        ("MAI", 5),
        ("MAJ", 5),
        ("JUN", 6),
        ("JUL", 7),
        ("AUG", 8),
        ("SEP", 9),
        ("OKT", 10),
        ("OCT", 10),
        ("NOV", 11),
        ("DEZ", 12),
        ("DEC", 12),
        ("LED", 1),
        ("ÚNO", 2),
        ("UNO", 2),
        ("BŘE", 3),
        ("DUB", 4),
        ("KVĚ", 5),
        ("ČER", 6),
        ("SRP", 8),
        ("ZÁŘ", 9),
        ("ŘÍJ", 10),
        ("LIS", 11),
        ("PRO", 12),
    ];
    // „červen“ i „červenec“ začínají stejně
    if w.starts_with("ČERVENEC") {
        return Some(7);
    }
    alt.iter().find(|(p, _)| *p == prefix).map(|(_, m)| *m)
}

/// Jednoduché datum: `12 MAR 1890`, `MAR 1890`, `1890`, `1700/01`, i `12.3.1890`.
fn simple(words: &[&str]) -> Option<PartialDate> {
    let words: Vec<&str> = words
        .iter()
        .copied()
        .filter(|w| !w.starts_with("@#"))
        .filter(|w| {
            !matches!(
                *w,
                "GREGORIAN" | "JULIAN" | "FRENCH_R" | "HEBREW" | "BC" | "B.C."
            )
        })
        .collect();
    match words.as_slice() {
        [y] => {
            if y.contains('.') {
                return czech(y);
            }
            Some(PartialDate::year(year(y)?))
        }
        [m, y] => Some(PartialDate {
            year: year(y)?,
            month: Some(month(m)?),
            day: None,
        }),
        [d, m, y] => {
            let day: u8 = d.trim_end_matches('.').parse().ok()?;
            if !(1..=31).contains(&day) {
                return None;
            }
            Some(PartialDate::ymd(year(y)?, month(m)?, day))
        }
        _ => None,
    }
}

fn year(y: &str) -> Option<i32> {
    // dvojí rok 1700/01 → 1700
    let y = y.split('/').next()?;
    let y: i32 = y.parse().ok()?;
    (1..=9999).contains(&y).then_some(y)
}

fn czech(s: &str) -> Option<PartialDate> {
    let parts: Vec<&str> = s.split('.').filter(|p| !p.is_empty()).collect();
    let y = year(parts.last()?)?;
    let mut d = PartialDate::year(y);
    match parts.len() {
        2 => d.month = parts[0].parse().ok().filter(|m| (1..=12).contains(m)),
        3 => {
            d.day = parts[0].parse().ok().filter(|m| (1..=31).contains(m));
            d.month = parts[1].parse().ok().filter(|m| (1..=12).contains(m));
        }
        _ => {}
    }
    if d.month.is_none() {
        d.day = None;
    }
    Some(d)
}

/// Datum jen jako text: „(28.4.19xx)“ z dřívějších verzí má rozmezí, ostatní zůstane textem.
fn phrase_date(text: &str) -> (GenDate, String) {
    let date = unclear::read(text).unwrap_or_else(|| GenDate::Text(text.to_string()));
    (date, text.to_string())
}

/// `28 APR 19XX` → „28.4.19xx“ a jeho rozmezí.
fn unclear_gedcom(words: &[&str]) -> Option<(GenDate, String)> {
    let text = match words {
        [y] => y.to_lowercase(),
        [m, y] => format!("{}.{}", month(m)?, y.to_lowercase()),
        [d, m, y] => format!("{}.{}.{}", d.to_lowercase(), month(m)?, y.to_lowercase()),
        _ => return None,
    };
    unclear::read(&text).map(|d| (d, text))
}

/// Rozebere datum GEDCOM. Vrací datum a jeho českou podobu pro zobrazení.
/// Nepřevoditelné datum se vrátí jako text.
pub fn from_gedcom(value: &str, phrase: &str) -> Option<(GenDate, String)> {
    let raw = value.trim();
    let phrase = phrase.trim();
    if raw.is_empty() {
        if phrase.is_empty() {
            return None;
        }
        return Some(phrase_date(phrase));
    }
    // „INT 1890 (podle matriky)“ nebo jen „(text)“
    let (raw, interp) = match raw.find('(') {
        Some(i) => (
            raw[..i].trim(),
            raw[i + 1..].trim_end_matches(')').trim().to_string(),
        ),
        None => (raw, String::new()),
    };
    if raw.is_empty() {
        let t = if interp.is_empty() {
            phrase.to_string()
        } else {
            interp
        };
        return (!t.is_empty()).then(|| phrase_date(&t));
    }
    let upper = raw.to_uppercase();
    let words: Vec<&str> = upper.split_whitespace().collect();
    let text_fallback = || {
        // „28 APR 19xx“ z jiného programu
        if let Some(found) = unclear_gedcom(&words) {
            let text = if phrase.is_empty() {
                found.1
            } else {
                phrase.into()
            };
            return Some((found.0, text));
        }
        let t = if phrase.is_empty() { raw } else { phrase };
        Some((GenDate::Text(t.to_string()), t.to_string()))
    };
    let date = match words.first().copied() {
        Some("BET") => {
            let rest = &words[1..];
            let Some(i) = rest.iter().position(|w| *w == "AND") else {
                return text_fallback();
            };
            match (simple(&rest[..i]), simple(&rest[i + 1..])) {
                (Some(from), Some(to)) => GenDate::Between { from, to },
                _ => return text_fallback(),
            }
        }
        Some("FROM") | Some("TO") => {
            let rest = &words[1..];
            if words[0] == "TO" {
                GenDate::Period {
                    from: None,
                    to: simple(rest),
                }
            } else {
                match rest.iter().position(|w| *w == "TO") {
                    Some(i) => GenDate::Period {
                        from: simple(&rest[..i]),
                        to: simple(&rest[i + 1..]),
                    },
                    None => GenDate::Period {
                        from: simple(rest),
                        to: None,
                    },
                }
            }
        }
        first => {
            let (qualifier, rest) = match first {
                Some("ABT" | "ABOUT" | "CA" | "CA." | "CIRCA") => {
                    (DateQualifier::About, &words[1..])
                }
                Some("EST") => (DateQualifier::Estimated, &words[1..]),
                Some("CAL") => (DateQualifier::Calculated, &words[1..]),
                Some("BEF" | "BEFORE") => (DateQualifier::Before, &words[1..]),
                Some("AFT" | "AFTER") => (DateQualifier::After, &words[1..]),
                Some("INT") => (DateQualifier::Exact, &words[1..]),
                _ => (DateQualifier::Exact, &words[..]),
            };
            match simple(rest) {
                Some(date) => GenDate::Single { date, qualifier },
                None => return text_fallback(),
            }
        }
    };
    if matches!(
        &date,
        GenDate::Period {
            from: None,
            to: None
        }
    ) {
        return text_fallback();
    }
    // vlastní podoba data (např. „pred r.1911“) má přednost před vytvořeným textem
    let text = if phrase.is_empty() {
        date_text(&date)
    } else {
        phrase.to_string()
    };
    Some((date, text))
}

fn cz(d: &PartialDate) -> String {
    match (d.day, d.month) {
        (Some(day), Some(m)) => format!("{day}.{m}.{}", d.year),
        (None, Some(m)) => format!("{m}.{}", d.year),
        _ => d.year.to_string(),
    }
}

/// Podoba data v jazyce programu, jak ji zapisuje i uživatel (`okolo 1850`,
/// `mezi 1850 a 1860`); slova umí přečíst `GenDate::parse_legacy`.
pub fn date_text(date: &GenDate) -> String {
    match date {
        GenDate::Single { date, qualifier } => {
            let d = cz(date);
            match qualifier {
                DateQualifier::Exact => d,
                DateQualifier::About => tr!("gdate.about", date = d),
                DateQualifier::Estimated => tr!("gdate.estimated", date = d),
                DateQualifier::Calculated => tr!("gdate.calculated", date = d),
                DateQualifier::Before => tr!("gdate.before", date = d),
                DateQualifier::After => tr!("gdate.after", date = d),
            }
        }
        GenDate::Between { from, to } => tr!("gdate.between", from = cz(from), to = cz(to)),
        GenDate::Period { from, to } => match (from, to) {
            (Some(f), Some(t)) => format!("{} – {}", cz(f), cz(t)),
            (Some(f), None) => tr!("gdate.from", date = cz(f)),
            (None, Some(t)) => tr!("gdate.to", date = cz(t)),
            (None, None) => String::new(),
        },
        GenDate::Text(t) => t.clone(),
    }
}

fn ged(d: &PartialDate) -> String {
    match (d.day, d.month) {
        (Some(day), Some(m)) => format!("{day} {} {}", MONTHS[m as usize - 1], d.year),
        (None, Some(m)) => format!("{} {}", MONTHS[m as usize - 1], d.year),
        _ => d.year.to_string(),
    }
}

/// Datum ve tvaru GEDCOM. Text se vrací jako fráze (druhá hodnota).
pub fn to_gedcom(date: &GenDate) -> (String, Option<String>) {
    let v = match date {
        GenDate::Single { date, qualifier } => {
            let prefix = match qualifier {
                DateQualifier::Exact => "",
                DateQualifier::About => "ABT ",
                DateQualifier::Estimated => "EST ",
                DateQualifier::Calculated => "CAL ",
                DateQualifier::Before => "BEF ",
                DateQualifier::After => "AFT ",
            };
            format!("{prefix}{}", ged(date))
        }
        GenDate::Between { from, to } => format!("BET {} AND {}", ged(from), ged(to)),
        GenDate::Period { from, to } => match (from, to) {
            (Some(f), Some(t)) => format!("FROM {} TO {}", ged(f), ged(t)),
            (Some(f), None) => format!("FROM {}", ged(f)),
            (None, Some(t)) => format!("TO {}", ged(t)),
            (None, None) => String::new(),
        },
        GenDate::Text(t) => return (String::new(), Some(t.clone())),
    };
    (v, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conv(s: &str) -> (GenDate, String) {
        from_gedcom(s, "").unwrap()
    }

    #[test]
    fn reads_gedcom_dates() {
        assert_eq!(conv("12 MAR 1890").1, "12.3.1890");
        assert_eq!(conv("ABT 1850").1, "okolo 1850");
        assert_eq!(conv("bef Jun 1700/01").1, "před 6.1700");
        assert_eq!(conv("BET 1850 AND 1860").1, "mezi 1850 a 1860");
        assert_eq!(conv("FROM 1900 TO 3 FEB 1910").1, "1900 – 3.2.1910");
        assert_eq!(conv("@#DJULIAN@ 1 JAN 1600").1, "1.1.1600");
        assert_eq!(conv("JULIAN 1 JAN 1600").1, "1.1.1600");
        assert_eq!(conv("INT 1890 (podle matriky)").1, "1890");
        assert_eq!(conv("(za Rakouska)").0, GenDate::Text("za Rakouska".into()));
        assert_eq!(conv("12.3.1890").1, "12.3.1890");
        assert_eq!(conv("1. března 1890").1, "1.3.1890");
        assert_eq!(
            conv("nějak"),
            (GenDate::Text("nějak".into()), "nějak".into())
        );
        assert_eq!(from_gedcom("", "jaro 1900").unwrap().1, "jaro 1900");
        assert_eq!(from_gedcom("", ""), None);
    }

    #[test]
    fn reads_unreadable_digits() {
        for (value, phrase, text) in [
            ("28 APR 19xx", "", "28.4.19xx"),
            ("(28.4.19x5)", "", "28.4.19x5"),
            ("", "18??", "18??"),
            ("BET 28 APR 1900 AND 28 APR 1999", "28.4.19xx", "28.4.19xx"),
        ] {
            let (date, shown) = from_gedcom(value, phrase).unwrap();
            assert_eq!(shown, text);
            assert_eq!(Some(date), GenDate::parse_legacy(text), "{value} {phrase}");
        }
    }

    #[test]
    fn roundtrips_through_gedcom() {
        for s in [
            "12 MAR 1890",
            "2 APR 748",
            "BET 948 AND 1002",
            "ABT 1850",
            "EST JUN 1700",
            "CAL 1800",
            "BEF 1712",
            "AFT 2 JAN 1900",
            "BET 1850 AND 1860",
            "FROM 1900 TO 1910",
            "FROM 1900",
            "TO 1910",
        ] {
            let (d, text) = conv(s);
            assert_eq!(to_gedcom(&d).0, s);
            // česká podoba se přečte stejně jako ve staré verzi
            if !matches!(d, GenDate::Period { .. }) {
                assert_eq!(GenDate::parse_legacy(&text), Some(d), "{text}");
            }
        }
    }
}
