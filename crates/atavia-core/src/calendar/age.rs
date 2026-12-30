//! Věk a doba mezi dvěma daty i tehdy, když je znám jen rok: přesně na dny, jinak „±1 rok“.
//! Společné pro statistiku v programu i na webu.

use std::cmp::Ordering;

use crate::date::{DateQualifier, GenDate, PartialDate};
use crate::i18n::{Lang, language};

use super::gregorian::{Ymd, days_in_month, difference};

/// Bod v čase, ze kterého se počítá věk. Rozmezí, „před“ a „po“ bodem nejsou.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Moment {
    pub date: PartialDate,
    /// Datum je jen přibližné („asi“, odhad, výpočet).
    pub about: bool,
}

impl Moment {
    pub fn of(date: &GenDate) -> Option<Self> {
        match date {
            GenDate::Single { date, qualifier } => match qualifier {
                DateQualifier::Before | DateQualifier::After => None,
                q => Some(Self {
                    date: *date,
                    about: *q != DateQualifier::Exact,
                }),
            },
            _ => None,
        }
    }

    pub fn exact(date: PartialDate) -> Self {
        Self { date, about: false }
    }

    fn ymd(self) -> Option<Ymd> {
        if self.about {
            return None;
        }
        Ymd::new(self.date.year, self.date.month?, self.date.day?)
    }

    /// Porovná jen to, co je u obou dat známé: stejný rok bez měsíce je `Equal`.
    pub fn compare(self, other: Self) -> Ordering {
        let (a, b) = (self.date, other.date);
        a.year.cmp(&b.year).then_with(|| match (a.month, b.month) {
            (Some(x), Some(y)) => x.cmp(&y).then_with(|| match (a.day, b.day) {
                (Some(x), Some(y)) => x.cmp(&y),
                _ => Ordering::Equal,
            }),
            _ => Ordering::Equal,
        })
    }

    /// Přibližný počet dní pro řazení (chybějící měsíc = polovina roku).
    pub fn approx_days(self) -> i64 {
        approx_days(self.date)
    }
}

/// Přibližný počet dní pro řazení a průměry (chybějící měsíc = polovina roku).
pub(crate) fn approx_days(d: PartialDate) -> i64 {
    let month = d.month.unwrap_or(7);
    let day = if d.month.is_some() {
        d.day.unwrap_or(15)
    } else {
        1
    };
    Ymd {
        year: d.year,
        month,
        day: day.min(days_in_month(d.year, month)),
    }
    .to_days()
}

/// Data, mezi kterými se počítá věk: nejstarší a nejnovější možné.
pub(crate) type Ends = (PartialDate, PartialDate);

/// Nejstarší a nejnovější možné datum z textu.
pub(crate) fn ends(text: &str) -> Option<Ends> {
    GenDate::parse_legacy(text)?.ends()
}

/// Datum, je-li jen jedno možné (ne rozmezí).
pub(crate) fn single(ends: Ends) -> Option<PartialDate> {
    (ends.0 == ends.1).then_some(ends.0)
}

/// Nejnižší a nejvyšší možný počet let mezi dvěma daty; `whole` počítá celé roky a vrátí
/// `None`, když je druhé datum dřív.
pub(crate) fn years_range<N: Ord + From<u8>>(
    from: Ends,
    to: Ends,
    whole: impl Fn(PartialDate, PartialDate) -> Option<N>,
) -> Option<(N, N)> {
    let max = whole(from.0, to.1)?;
    let min = whole(from.1, to.0).unwrap_or_else(|| N::from(0));
    Some((min, max))
}

/// „44“ nebo „35–44“.
pub(crate) fn range_text<N: PartialEq + std::fmt::Display>((min, max): (N, N)) -> String {
    if min == max {
        max.to_string()
    } else {
        format!("{min}–{max}")
    }
}

/// Počet let v textu `key` („{n} let“); z rozmezí „35–44 let“, tvar slova podle vyššího.
pub(crate) fn years_text(key: &str, (min, max): (i64, i64)) -> String {
    crate::i18n::fill(
        crate::i18n::text_n(key, max),
        &[("n", &range_text((min, max)))],
    )
}

/// Celé roky mezi dvěma daty, z nichž některé může být „před“ nebo „po“.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Years {
    /// Nejnižší a nejvyšší možný počet (u přesných dat stejný).
    Between(i64, i64),
    AtLeast(i64),
    AtMost(i64),
}

impl Years {
    /// Jen počet: „41“, „35–44“, „nejméně 41“.
    pub fn count(self) -> String {
        match self {
            Years::Between(min, max) => range_text((min, max)),
            Years::AtLeast(n) => tr!("bio.at_least", n = n),
            Years::AtMost(n) => tr!("bio.at_most", n = n),
        }
    }

    /// Počet i se slovem: „41 let“, „35–44 let“, „nejméně 41 let“.
    pub fn text(self) -> String {
        match self {
            Years::Between(min, max) => years_text("time.years", (min, max)),
            Years::AtLeast(n) => tr!("bio.at_least", n = trn!("time.years", n)),
            Years::AtMost(n) => tr!("bio.at_most", n = trn!("time.years", n)),
        }
    }

    /// Číslo pro řazení: známá hranice, u rozmezí nižší.
    pub fn known(self) -> i64 {
        match self {
            Years::Between(n, _) | Years::AtLeast(n) | Years::AtMost(n) => n,
        }
    }

    /// Nejvyšší možný počet; `None` u „nejméně“.
    pub fn max(self) -> Option<i64> {
        match self {
            Years::Between(_, max) | Years::AtMost(max) => Some(max),
            Years::AtLeast(_) => None,
        }
    }
}

/// Nejstarší a nejnovější možný den; `None` = bez hranice.
fn days_of(date: &GenDate) -> Option<(Option<Ymd>, Option<Ymd>)> {
    let first = |d: PartialDate| Ymd::new(d.year, d.month.unwrap_or(1), d.day.unwrap_or(1));
    let last = |d: PartialDate| {
        let month = d.month.unwrap_or(12);
        let day = d.day.unwrap_or_else(|| days_in_month(d.year, month));
        Ymd::new(d.year, month, day)
    };
    Some(match date {
        GenDate::Single {
            date,
            qualifier: DateQualifier::Before,
        } => (None, Some(first(*date)?.add_days(-1))),
        GenDate::Single {
            date,
            qualifier: DateQualifier::After,
        } => (Some(last(*date)?.add_days(1)), None),
        other => {
            let (from, to) = other.ends()?;
            (Some(first(from)?), Some(last(to)?))
        }
    })
}

/// Dřívější ze dvou dat, i když některé je „před“ nebo „po“ (konec manželství při dvou úmrtích).
pub(crate) fn earlier(a: GenDate, b: GenDate) -> Option<GenDate> {
    if !a.one_sided() && !b.one_sided() {
        let first = |a: PartialDate, b: PartialDate| {
            if a.sort_key() < b.sort_key() { a } else { b }
        };
        let (a, b) = (a.ends()?, b.ends()?);
        return Some(GenDate::Between {
            from: first(a.0, b.0),
            to: first(a.1, b.1),
        });
    }
    let (da, db) = (days_of(&a)?, days_of(&b)?);
    // jedno je určitě dřív než druhé
    if matches!((da.1, db.0), (Some(end), Some(start)) if end < start) {
        return Some(a);
    }
    if matches!((db.1, da.0), (Some(end), Some(start)) if end < start) {
        return Some(b);
    }
    let day = |d: Ymd| PartialDate::ymd(d.year, d.month, d.day);
    let from = da.0.zip(db.0).map(|(x, y)| x.min(y));
    let to = match (da.1, db.1) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (x, y) => x.or(y),
    };
    match (from, to) {
        (Some(from), Some(to)) => Some(GenDate::Between {
            from: day(from),
            to: day(to),
        }),
        (Some(from), None) => Some(GenDate::Single {
            date: day(from.add_days(-1)),
            qualifier: DateQualifier::After,
        }),
        (None, Some(to)) => Some(GenDate::Single {
            date: day(to.add_days(1)),
            qualifier: DateQualifier::Before,
        }),
        (None, None) => None,
    }
}

/// Počet let mezi daty z textu, viz [`years_of`].
pub(crate) fn years_between(
    from: &str,
    to: &str,
    whole: impl Fn(PartialDate, PartialDate) -> Option<i64>,
) -> Option<Years> {
    years_of(
        &GenDate::parse_legacy(from)?,
        &GenDate::parse_legacy(to)?,
        whole,
    )
}

/// Počet let mezi daty. Je-li některé „před“ nebo „po“, je známá jen jedna hranice
/// (narozen 1867, zemřel po 1908 = nejméně 41); `None`, když z dat neplyne žádná.
pub(crate) fn years_of(
    from: &GenDate,
    to: &GenDate,
    whole: impl Fn(PartialDate, PartialDate) -> Option<i64>,
) -> Option<Years> {
    if !from.one_sided() && !to.one_sided() {
        let (min, max) = years_range(from.ends()?, to.ends()?, whole)?;
        return Some(Years::Between(min, max));
    }
    let years = |a: Option<Ymd>, b: Option<Ymd>| {
        let (a, b) = (a?, b?);
        (a <= b).then(|| difference(a, b).years)
    };
    let (born, at) = (days_of(from)?, days_of(to)?);
    // hranice „nejméně 0“ nic neříká, „nejvýš 0“ je přesně 0
    match (years(born.1, at.0), years(born.0, at.1)) {
        (Some(min), None) if min > 0 => Some(Years::AtLeast(min)),
        (None, Some(0)) => Some(Years::Between(0, 0)),
        (None, Some(max)) => Some(Years::AtMost(max)),
        _ => None,
    }
}

/// Jak přesně je věk znám; přesnější je menší.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Precision {
    /// Obě data jsou úplná.
    Days,
    /// Některému datu chybí den nebo měsíc: ±1 rok.
    Year,
    /// Některé datum je jen přibližné.
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Age {
    /// Celé roky.
    pub years: i32,
    /// Počet dní, u neúplných dat jen přibližný.
    pub days: i64,
    precision: Precision,
    span: Option<(Ymd, Ymd)>,
}

impl Age {
    /// `None`, když je druhé datum dřív než první.
    pub fn between(from: Moment, to: Moment) -> Option<Self> {
        if to.compare(from) == Ordering::Less {
            return None;
        }
        if let (Some(a), Some(b)) = (from.ymd(), to.ymd()) {
            let d = difference(a, b);
            return Some(Self {
                years: d.years as i32,
                days: d.days,
                precision: Precision::Days,
                span: Some((a, b)),
            });
        }
        let mut years = to.date.year - from.date.year;
        if let (Some(a), Some(b)) = (from.date.month, to.date.month)
            && b < a
        {
            years -= 1;
        }
        Some(Self {
            years,
            days: (to.approx_days() - from.approx_days()).max(0),
            precision: if from.about || to.about {
                Precision::About
            } else {
                Precision::Year
            },
            span: None,
        })
    }

    /// Pořadí pro nejvyšší (`highest`) nebo nejnižší věk; `Less` je lepší. Rozhodují celé
    /// roky, při stejných má přednost přesnější datum a teprve pak dny.
    pub fn rank(&self, other: &Self, highest: bool) -> Ordering {
        let by = |o: Ordering| if highest { o.reverse() } else { o };
        by(self.years.cmp(&other.years))
            .then_with(|| self.precision.cmp(&other.precision))
            .then_with(|| by(self.days.cmp(&other.days)))
    }

    /// „38 let 3 měsíce 12 dní (13 982 dní)“, z neúplných dat „103 ±1 rok“ nebo „asi 103 let“.
    pub fn detailed(&self) -> String {
        match self.span {
            Some((a, b)) => length(a, b),
            None => self.short(),
        }
    }

    /// „72 let, 3 měsíce a 5 dní“, z neúplných dat jako [`Age::detailed`].
    pub fn phrase(&self) -> String {
        match self.span {
            Some((a, b)) => difference(a, b).text,
            None => self.short(),
        }
    }

    /// Jen celé roky: „103 let“, „103 ±1 rok“, „asi 103 let“.
    pub fn short(&self) -> String {
        let years = trn!("time.years", self.years as i64);
        match self.precision {
            Precision::Days => years,
            Precision::Year => tr!("time.plus_minus_year", n = self.years),
            Precision::About => tr!("time.about", time = years),
        }
    }
}

/// „68 let 4 měsíce 6 dní (24 964 dní)“, do jednoho měsíce jen „6 dní“.
pub(crate) fn length(from: Ymd, to: Ymd) -> String {
    let d = difference(from, to);
    let mut parts = Vec::new();
    if d.years > 0 {
        parts.push(trn!("time.years", d.years));
    }
    if d.months > 0 {
        parts.push(trn!("time.months", d.months));
    }
    if parts.is_empty() {
        return trn!("time.days", d.days);
    }
    if d.rest_days > 0 {
        parts.push(trn!("time.days", d.rest_days));
    }
    // tvar slova podle počtu, číslo s oddělenými tisíci
    let total = crate::i18n::fill(
        crate::i18n::text_n("time.days", d.days),
        &[("n", &grouped(d.days, language()))],
    );
    format!("{} ({total})", parts.join(" "))
}

/// Číslo s oddělenými tisíci podle zvyklosti jazyka.
pub(crate) fn grouped(n: i64, lang: Lang) -> String {
    let separator = match lang {
        Lang::En => ',',
        Lang::De => '.',
        _ => '\u{a0}',
    };
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(separator);
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn age(from: &str, to: &str) -> Option<Age> {
        let m = |t: &str| Moment::of(&GenDate::parse_legacy(t)?);
        Age::between(m(from)?, m(to)?)
    }

    #[test]
    fn texts_by_precision() {
        let text = |a, b| age(a, b).unwrap().detailed().replace('\u{a0}', " ");
        assert_eq!(
            text("28.2.1944", "4.7.2012"),
            "68 let 4 měsíce 6 dní (24 964 dní)"
        );
        assert_eq!(text("1.1.1900", "1.1.1900"), "0 dní");
        assert_eq!(text("1923", "23.12.2026"), "103 ±1 rok");
        assert_eq!(text("asi 1923", "23.12.2026"), "asi 103 let");
        assert_eq!(age("28.2.1944", "4.7.2012").unwrap().short(), "68 let");
        // známé měsíce věk zpřesní
        assert_eq!(age("12.1900", "3.5.1950").unwrap().years, 49);
        assert_eq!(age("1900", "3.5.1950").unwrap().years, 50);
    }

    #[test]
    fn impossible_or_unknown() {
        assert!(age("2.1.1900", "1.1.1900").is_none());
        assert!(age("1901", "1900").is_none());
        assert!(age("před 1900", "1950").is_none());
        // týž rok bez měsíce může být obojí
        assert_eq!(age("10.5.1900", "1900").unwrap().years, 0);
    }

    #[test]
    fn precise_date_wins_a_tie() {
        let exact = age("1.1.1900", "1.6.1950").unwrap();
        let year = age("1900", "1950").unwrap();
        let about = age("asi 1900", "1950").unwrap();
        for highest in [true, false] {
            assert_eq!(exact.rank(&year, highest), Ordering::Less);
            assert_eq!(year.rank(&about, highest), Ordering::Less);
        }
        let older = age("1899", "1950").unwrap();
        assert_eq!(older.rank(&exact, true), Ordering::Less);
        assert_eq!(exact.rank(&older, false), Ordering::Less);
    }

    #[test]
    fn one_known_limit() {
        let whole = |a: PartialDate, b: PartialDate| Some(i64::from(b.year - a.year));
        let years = |a, b| years_between(a, b, whole);
        assert_eq!(years("5.9.1867", "po 1908"), Some(Years::AtLeast(41)));
        assert_eq!(years("5.9.1867", "před 1908"), Some(Years::AtMost(40)));
        assert_eq!(years("5.9.1867", "před 6.9.1908"), Some(Years::AtMost(41)));
        assert_eq!(years("1867", "po 3.3.1908"), Some(Years::AtLeast(40)));
        assert_eq!(years("1867", "po 3.1908"), Some(Years::AtLeast(40)));
        // nepřesné narození
        assert_eq!(years("před 1867", "5.6.1908"), Some(Years::AtLeast(41)));
        assert_eq!(years("po 1867", "1908"), Some(Years::AtMost(40)));
        assert_eq!(
            years("mezi 1860 a 1867", "po 1908"),
            Some(Years::AtLeast(41))
        );
        assert_eq!(years("před 1867", "po 1908"), Some(Years::AtLeast(42)));
        // žádná hranice, nic neříkající hranice a nesmysl
        assert_eq!(years("po 1867", "po 1908"), None);
        assert_eq!(years("před 1867", "před 1908"), None);
        assert_eq!(years("5.9.1867", "po 1867"), None);
        assert_eq!(years("5.9.1867", "před 1850"), None);
        assert_eq!(years("5.9.1867", "před 1868"), Some(Years::Between(0, 0)));
        assert_eq!(years("1867", "1908"), Some(Years::Between(41, 41)));
    }

    #[test]
    fn earlier_of_two_dates() {
        let d = |t: &str| GenDate::parse_legacy(t).unwrap();
        // délka manželství od 1890 do dřívějšího z obou úmrtí
        let length = |a: &str, b: &str| {
            let whole = |a: PartialDate, b: PartialDate| Some(i64::from(b.year - a.year));
            let years = years_of(&d("1890"), &earlier(d(a), d(b))?, whole)?;
            Some(years.count())
        };
        for (a, b, expected) in [
            ("1908", "1920", Some("18")),
            ("mezi 1908 a 1910", "1920", Some("18–20")),
            ("po 1908", "1900", Some("10")),
            ("před 1908", "1920", Some("nejvýš 17")),
            ("po 1908", "po 1920", Some("nejméně 18")),
            ("před 1908", "před 1920", Some("nejvýš 17")),
            ("po 1908", "1920", Some("19–30")),
            ("po 1908", "před 1920", Some("nejvýš 29")),
        ] {
            assert_eq!(length(a, b).as_deref(), expected, "{a}, {b}");
            assert_eq!(length(b, a).as_deref(), expected, "{b}, {a}");
        }
    }

    #[test]
    fn thousands() {
        assert_eq!(grouped(397, Lang::Cs), "397");
        assert_eq!(grouped(24_964, Lang::Cs), "24\u{a0}964");
        assert_eq!(grouped(1_234_567, Lang::En), "1,234,567");
        assert_eq!(grouped(24_964, Lang::De), "24.964");
    }
}
