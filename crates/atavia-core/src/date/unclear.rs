//! Data s nečitelnou číslicí („28.4.19xx“, „2x.4.1945“, „28.4.19x5“, „18??“): místo číslice,
//! kterou na pomníku nebo v matrice nejde přečíst, se píše „x“ nebo „?“.
//!
//! Uloží se jako rozmezí od nejstaršího po nejnovější možný den ([`GenDate::Between`]), takže mu
//! rozumí i starší verze programu a jiné programy; původní zápis zůstává v textu data. Možné dny
//! nemusí jít za sebou (19x5 je 1905, 1915 …), rozmezí je jen jejich obal. Kde na tom záleží,
//! rozhoduje [`allows`].

use rusqlite::{Connection, params};

use super::{GenDate, PartialDate, Read, fold};

/// Číslice čísla zleva; `None` = nečitelná.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Digits(Vec<Option<u8>>);

impl Digits {
    /// Číslo o `len` číslicích, kratší se doplní nulou („5“ → „05“).
    fn parse(text: &str, len: usize) -> Option<Self> {
        let mut out = Vec::with_capacity(len);
        for c in text.chars() {
            out.push(match c {
                'x' | 'X' | '?' => None,
                c => Some(c.to_digit(10)? as u8),
            });
        }
        if out.is_empty() || out.len() > len {
            return None;
        }
        // samotné „x“ je celé neznámé číslo, ne jen jednociferné
        let pad = if out.iter().all(Option::is_none) {
            None
        } else {
            Some(0)
        };
        while out.len() < len {
            out.insert(0, pad);
        }
        Some(Self(out))
    }

    fn unknown(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }

    fn partial(&self) -> bool {
        !self.unknown() && self.0.iter().any(Option::is_none)
    }

    fn matches(&self, mut n: u32) -> bool {
        for d in self.0.iter().rev() {
            if d.is_some_and(|d| u32::from(d) != n % 10) {
                return false;
            }
            n /= 10;
        }
        n == 0
    }
}

/// Datum s nečitelnými číslicemi; den a měsíc `None` = neznámé celé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Mask {
    day: Option<Digits>,
    month: Option<Digits>,
    year: Digits,
}

/// Rok s nečitelnou číslicí: čtyři znaky a tisíciletí je čitelné („950?“ je „asi 950“).
fn year_digits(text: &str) -> Option<Digits> {
    (text.len() == 4 && text.starts_with(['1', '2']))
        .then(|| Digits::parse(text, 4))
        .flatten()
}

impl Mask {
    /// `None`, když je datum celé čitelné, nesmyslné nebo to datum není.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let parts = super::parts(text);
        let (year, rest) = parts.split_last()?;
        let year = match year.parse::<u32>() {
            Ok(y) if (1..=9999).contains(&y) => Digits::parse(&format!("{y:04}"), 4)?,
            _ => year_digits(year)?,
        };
        let (day, month) = match rest {
            [] => (None, None),
            [m] => (None, Some(*m)),
            [d, m] => (Some(*d), Some(*m)),
            _ => return None,
        };
        let field = |t: Option<&str>| match t {
            None => Some(None),
            Some(t) => Digits::parse(t, 2).map(|d| (!d.unknown()).then_some(d)),
        };
        let month = field(month)?;
        // den bez měsíce nic neříká, stejně jako u „12.?.1890“
        let day = field(day)?.filter(|_| month.is_some());
        let mask = Self { day, month, year };
        let partial = |d: &Option<Digits>| d.as_ref().is_some_and(Digits::partial);
        (partial(&mask.day) || partial(&mask.month) || mask.year.partial()).then_some(mask)
    }

    /// Nejstarší a nejnovější možné datum; `None`, když žádné takové neexistuje (30.2.19xx).
    pub(super) fn ends(&self) -> Option<(PartialDate, PartialDate)> {
        let first = (1..=9999).find_map(|y| self.in_year(y, false))?;
        let last = (1..=9999).rev().find_map(|y| self.in_year(y, true))?;
        Some((first, last))
    }

    /// První (nebo poslední) možné datum roku.
    fn in_year(&self, year: i32, last: bool) -> Option<PartialDate> {
        if !self.year.matches(year as u32) {
            return None;
        }
        let Some(month) = &self.month else {
            return Some(PartialDate::year(year));
        };
        let mut months: Vec<u8> = (1..=12).filter(|m| month.matches(u32::from(*m))).collect();
        if last {
            months.reverse();
        }
        months.into_iter().find_map(|m| {
            let Some(day) = &self.day else {
                return Some(PartialDate {
                    year,
                    month: Some(m),
                    day: None,
                });
            };
            let mut days = 1..=crate::calendar::gregorian::days_in_month(year, m);
            let fits = |d: &u8| day.matches(u32::from(*d));
            let found = if last {
                days.rfind(fits)
            } else {
                days.find(fits)
            };
            found.map(|d| PartialDate::ymd(year, m, d))
        })
    }

    /// Souhlasí datum se všemi čitelnými číslicemi? Co v datu chybí, neodporuje.
    fn allows(&self, d: &PartialDate) -> bool {
        let fits = |mask: &Option<Digits>, n: Option<u8>| match (mask, n) {
            (Some(m), Some(n)) => m.matches(u32::from(n)),
            _ => true,
        };
        self.year.matches(d.year as u32) && fits(&self.month, d.month) && fits(&self.day, d.day)
    }
}

/// Datum, ve kterém je některá číslice nečitelná; `None` u všeho ostatního.
pub fn read(text: &str) -> Option<GenDate> {
    match super::read(text)? {
        Read {
            date,
            unclear: true,
        } => Some(date),
        _ => None,
    }
}

/// Může být `date` tím datem, které je v `text` zapsané s nečitelnou číslicí? U textu bez
/// nečitelné číslice vždy ano.
pub fn allows(text: &str, date: &GenDate) -> bool {
    match (Mask::parse(&fold(&text.trim().to_lowercase())), date) {
        (Some(mask), GenDate::Single { date, .. }) => mask.allows(date),
        _ => true,
    }
}

/// Rok tak, jak je napsaný („19xx“, „18??“); `None`, když je celý čitelný.
pub fn year_text(text: &str) -> Option<&str> {
    let year = text
        .split(|c: char| !(c.is_ascii_digit() || matches!(c, 'x' | 'X' | '?')))
        .find(|w| year_digits(w).is_some_and(|d| d.partial()))?;
    read(text).map(|_| year)
}

/// Data s nečitelnou číslicí uložená dřívější verzí jen jako text dostanou rozmezí, aby se
/// podle nich dalo řadit a počítat. Text data se nemění.
pub(crate) fn refresh(conn: &Connection) -> rusqlite::Result<()> {
    let rows: Vec<(i64, String)> = conn
        .prepare(
            // „189?“ se dřív četlo jako rok 189
            "SELECT id, date_text FROM event
             WHERE (sort_key IS NULL OR sort_key < 10000000) AND date_text GLOB '*[0-9xX?][xX?]*'
                OR (sort_key IS NULL AND date_text GLOB '*[xX?][0-9]*')",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (id, text) in rows {
        let Some(date) = read(&text) else { continue };
        conn.execute(
            "UPDATE event SET date_json = ?2, sort_key = ?3 WHERE id = ?1",
            params![
                id,
                serde_json::to_string(&date).expect("datum jde serializovat"),
                date.sort_key()
            ],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn between(text: &str) -> (PartialDate, PartialDate) {
        match read(text) {
            Some(GenDate::Between { from, to }) => (from, to),
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn unreadable_digits_become_a_range() {
        let (y, d) = (PartialDate::year, PartialDate::ymd);
        let my = |year, month| PartialDate {
            year,
            month: Some(month),
            day: None,
        };
        for (text, from, to) in [
            ("28.4.19xx", d(1900, 4, 28), d(1999, 4, 28)),
            ("28. 4. 19??", d(1900, 4, 28), d(1999, 4, 28)),
            ("28.4.19X5", d(1905, 4, 28), d(1995, 4, 28)),
            ("2x.4.1945", d(1945, 4, 20), d(1945, 4, 29)),
            ("x5.4.1945", d(1945, 4, 5), d(1945, 4, 25)),
            ("2?.2.1945", d(1945, 2, 20), d(1945, 2, 28)),
            ("15.1x.1945", d(1945, 10, 15), d(1945, 12, 15)),
            ("1x.1945", my(1945, 10), my(1945, 12)),
            ("x.4.194x", my(1940, 4), my(1949, 4)),
            ("29.2.19xx", d(1904, 2, 29), d(1996, 2, 29)),
            ("18??", y(1800), y(1899)),
            ("189?", y(1890), y(1899)),
            ("r. 19x5", y(1905), y(1995)),
            ("okolo 185x", y(1850), y(1859)),
            ("mezi 185x a 1862", y(1850), y(1862)),
        ] {
            assert_eq!(between(text), (from, to), "{text}");
        }
        assert_eq!(
            read("od 185x do 186x"),
            Some(GenDate::Period {
                from: Some(y(1850)),
                to: Some(y(1869))
            })
        );
        // „před 195x“ mohlo být nejpozději před koncem padesátých let
        let bounds = |t: &str| read(t).and_then(|d| crate::check::date_span(&d)).unwrap();
        assert_eq!(bounds("před 195x").1, 19591231);
        assert_eq!(bounds("po 195x").0, 19500101);
        // jediná možnost
        assert_eq!(read("3x.4.1945"), Some(GenDate::exact(d(1945, 4, 30))));
    }

    #[test]
    fn other_dates_keep_their_meaning() {
        for text in [
            "1890?",
            "1890 ?",
            "950?",
            "?.6.1917",
            "?.?.1917",
            "x",
            "?",
            "xxxx",
            "????",
            "28.4.xxxx",
            "30.2.19xx",
            "3x.2.1945",
            "4x.4.1945",
            "xix",
            "x. 1945 x",
            "19x",
            "Praha 19xx",
            "28.4.1945",
            "za Rakouska",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
        assert_eq!(
            GenDate::parse_legacy("950?"),
            GenDate::parse_legacy("okolo 950")
        );
    }

    #[test]
    fn range_may_have_gaps() {
        let d = |t: &str| GenDate::parse_legacy(t).unwrap();
        for (text, date, ok) in [
            ("28.4.19x5", "28.4.1945", true),
            ("28.4.19x5", "28.4.1946", false),
            ("28.4.19xx", "1.5.1946", false),
            ("28.4.19xx", "1946", true),
            ("2x.4.1945", "29.4.1945", true),
            ("okolo 1945", "1.1.1800", true),
        ] {
            assert_eq!(allows(text, &d(date)), ok, "{text} {date}");
        }
    }

    #[test]
    fn year_is_shown_as_written() {
        assert_eq!(year_text("28.4.19xx"), Some("19xx"));
        assert_eq!(year_text("okolo 18??"), Some("18??"));
        for text in ["2x.4.1945", "1890?", "okolo 950?", "xx19", "dům 19xx"] {
            assert_eq!(year_text(text), None, "{text}");
        }
    }
}
