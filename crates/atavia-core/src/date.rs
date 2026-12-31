//! Genealogické datum: může být neúplné (jen rok), přibližné nebo rozmezí.
//! Pokrývá varianty ze staré verze (před, po, okolo, mezi, odhad, vypočteno,
//! text) a odpovídá datům v GEDCOM 7.

use serde::{Deserialize, Serialize};

pub mod unclear;

/// Jednoduché datum, ve kterém může chybět den nebo měsíc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PartialDate {
    pub year: i32,
    pub month: Option<u8>,
    pub day: Option<u8>,
}

impl PartialDate {
    pub fn year(year: i32) -> Self {
        Self {
            year,
            month: None,
            day: None,
        }
    }

    pub fn ymd(year: i32, month: u8, day: u8) -> Self {
        Self {
            year,
            month: Some(month),
            day: Some(day),
        }
    }

    /// Hodnota pro řazení: chybějící měsíc/den se bere jako začátek.
    pub fn sort_key(&self) -> i64 {
        self.year as i64 * 10_000
            + self.month.unwrap_or(0) as i64 * 100
            + self.day.unwrap_or(0) as i64
    }
}

/// Upřesnění data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DateQualifier {
    Exact,
    About,
    Estimated,
    Calculated,
    Before,
    After,
}

/// Rozmezí delší než tolik let neříká, kdy se událost stala („19xx“, „19x5“).
pub(crate) const WIDE_RANGE: i32 = 10;

/// Řadicí klíč události `e` v SQL jako [`GenDate::known_year`]: u dlouhého rozmezí NULL.
pub(crate) const KNOWN_SORT_KEY: &str = "(CASE WHEN json_extract(e.date_json, '$.Between.to.year')
    - json_extract(e.date_json, '$.Between.from.year') > 10 THEN NULL ELSE e.sort_key END)";

/// Datum události.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GenDate {
    /// Jedno datum s upřesněním.
    Single {
        date: PartialDate,
        qualifier: DateQualifier,
    },
    /// Mezi dvěma daty (GEDCOM `BET … AND …`).
    Between { from: PartialDate, to: PartialDate },
    /// Období od–do (GEDCOM `FROM … TO …`), např. bydliště.
    Period {
        from: Option<PartialDate>,
        to: Option<PartialDate>,
    },
    /// Volný text, který nejde rozumně převést.
    Text(String),
}

impl GenDate {
    pub fn exact(date: PartialDate) -> Self {
        GenDate::Single {
            date,
            qualifier: DateQualifier::Exact,
        }
    }

    /// Dny, ve kterých událost mohla být (`None` = bez hranice). „Okolo“ se počítá jen s tím,
    /// co je napsané: „okolo 1754“ je celý rok 1754.
    fn bounds(&self) -> Option<(Option<i64>, Option<i64>)> {
        let first = |d: &PartialDate| d.sort_key();
        let last = |d: &PartialDate| {
            PartialDate::ymd(d.year, d.month.unwrap_or(12), d.day.unwrap_or(31)).sort_key()
        };
        Some(match self {
            GenDate::Single { date, qualifier } => match qualifier {
                DateQualifier::Before => (None, Some(first(date) - 1)),
                DateQualifier::After => (Some(last(date) + 1), None),
                _ => (Some(first(date)), Some(last(date))),
            },
            GenDate::Between { from, to } => (Some(first(from)), Some(last(to))),
            GenDate::Period { .. } | GenDate::Text(_) => return None,
        })
    }

    /// Pořadové číslo dne, je-li datum celé a jisté (pro počet dní mezi dvěma daty).
    pub fn exact_day(&self) -> Option<i64> {
        let GenDate::Single {
            date:
                PartialDate {
                    year,
                    month: Some(month),
                    day: Some(day),
                },
            qualifier: DateQualifier::Exact,
        } = self
        else {
            return None;
        };
        // rok začínající březnem, aby přestupný den byl na konci
        let (month, day) = (i64::from(*month), i64::from(*day));
        let year = i64::from(*year) - i64::from(month <= 2);
        let days = (153 * ((month + 9) % 12) + 2) / 5 + day;
        Some(365 * year + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400) + days)
    }

    /// Zpřesňuje toto datum starší údaj `old`, aniž by mu odporovalo („3.11.1754“ a „okolo 1754“,
    /// „4.5.1806“ a „před 1807“)?
    pub fn refines(&self, old: &GenDate) -> bool {
        let exact = |d: &GenDate| {
            matches!(
                d,
                GenDate::Single {
                    qualifier: DateQualifier::Exact,
                    ..
                }
            )
        };
        let (Some((from, to)), Some((old_from, old_to))) = (self.bounds(), old.bounds()) else {
            return false;
        };
        let inside = old_from.is_none_or(|o| from.is_some_and(|f| f >= o))
            && old_to.is_none_or(|o| to.is_some_and(|t| t <= o));
        let narrower = (from, to) != (old_from, old_to);
        // „1754“ a „okolo 3.11.1754“: přesnější den, ale méně jistý
        inside && (exact(self) || narrower && !exact(old))
    }

    /// Nejstarší a nejnovější možné datum; u jednoho data a období (podle jeho začátku) totéž.
    pub fn ends(&self) -> Option<(PartialDate, PartialDate)> {
        match self {
            GenDate::Single { date, .. } => Some((*date, *date)),
            GenDate::Between { from, to } => Some((*from, *to)),
            GenDate::Period { from, to } => from.or(*to).map(|d| (d, d)),
            GenDate::Text(_) => None,
        }
    }

    /// Rok události, je-li znám aspoň zhruba; rozmezí delší než [`WIDE_RANGE`] let rok neurčuje.
    pub fn known_year(&self) -> Option<i32> {
        let (from, to) = self.ends()?;
        (to.year - from.year <= WIDE_RANGE).then_some(from.year)
    }

    /// Rok z textu data tak, jak se má ukázat: „1890“, u nečitelné číslice „19xx“, u data
    /// s jedinou hranicí i s ní („po 1908“, s pevnou mezerou).
    pub fn shown_year(text: &str) -> Option<String> {
        let date = GenDate::parse_legacy(text)?;
        let year = match unclear::year_text(text) {
            Some(year) => year.to_string(),
            None => date.ends()?.0.year.to_string(),
        };
        let year = match date {
            GenDate::Single {
                qualifier: DateQualifier::Before,
                ..
            } => crate::tr!("gdate.before", date = year),
            GenDate::Single {
                qualifier: DateQualifier::After,
                ..
            } => crate::tr!("gdate.after", date = year),
            _ => year,
        };
        Some(year.replace(' ', "\u{a0}"))
    }

    /// Roky od–do: „1867–1908“, s hranicí „1867 – po 1908“ (pomlčka mezi víc slovy má mezery).
    pub(crate) fn year_span(from: &str, to: &str) -> String {
        if from.contains('\u{a0}') || to.contains('\u{a0}') {
            format!("{from} – {to}")
        } else {
            format!("{from}–{to}")
        }
    }

    /// Je známá jen jedna hranice („před 1908“, „po 1908“)?
    pub(crate) fn one_sided(&self) -> bool {
        matches!(
            self,
            GenDate::Single {
                qualifier: DateQualifier::Before | DateQualifier::After,
                ..
            }
        )
    }

    /// Klíč pro chronologické řazení (`None` u čistého textu).
    pub fn sort_key(&self) -> Option<i64> {
        match self {
            GenDate::Single { date, .. } => Some(date.sort_key()),
            GenDate::Between { from, .. } => Some(from.sort_key()),
            GenDate::Period { from, to } => from.or(*to).map(|d| d.sort_key()),
            GenDate::Text(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finer_date_agrees_with_the_old_one() {
        let refines = |old: &str, new: &str| {
            let d = |t: &str| GenDate::parse_legacy(t).unwrap();
            d(new).refines(&d(old))
        };
        for (old, new) in [
            ("okolo 1754", "okolo 3.11.1754"),
            ("okolo 1754", "3.11.1754"),
            ("okolo 1754", "1754"),
            ("1754", "3.11.1754"),
            ("11.1754", "3.11.1754"),
            ("před 1807", "4.5.1806"),
            ("po 1754", "1755"),
        ] {
            assert!(refines(old, new), "{old} → {new}");
            assert!(!refines(new, old), "{new} → {old}");
        }
        for (old, new) in [
            ("okolo 1754", "3.11.1755"),
            ("1754", "okolo 3.11.1754"),
            ("před 1807", "4.5.1807"),
            ("po 1754", "3.11.1754"),
            ("1754", "1754"),
        ] {
            assert!(old == new || !refines(old, new), "{old} → {new}");
        }
    }

    #[test]
    fn partial_dates_sort_chronologically() {
        let a = GenDate::exact(PartialDate::year(1890));
        let b = GenDate::exact(PartialDate::ymd(1890, 3, 12));
        let c = GenDate::Between {
            from: PartialDate::year(1891),
            to: PartialDate::year(1893),
        };
        assert!(a.sort_key() < b.sort_key());
        assert!(b.sort_key() < c.sort_key());
        assert_eq!(GenDate::Text("za Rakouska".into()).sort_key(), None);
    }
}

/// Odstraní diakritiku z písmen jazyků programu (pro porovnávání klíčových slov).
fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'ä' | 'à' | 'â' | 'ã' | 'ą' => 'a',
            'č' | 'ç' | 'ć' => 'c',
            'ď' => 'd',
            'é' | 'ě' | 'è' | 'ê' | 'ë' | 'ę' => 'e',
            'í' | 'î' | 'ï' => 'i',
            'ľ' | 'ĺ' | 'ł' => 'l',
            'ň' | 'ń' => 'n',
            'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ř' | 'ŕ' => 'r',
            'š' | 'ś' => 's',
            'ť' => 't',
            'ú' | 'ů' | 'ü' | 'û' | 'ù' => 'u',
            'ý' => 'y',
            'ž' | 'ź' | 'ż' => 'z',
            c => c,
        })
        .collect()
}

/// Měsíc slovem v jazycích programu (1. i 2. pád, bez diakritiky, obvyklé zkratky).
const MONTHS: [&str; 12] = [
    "leden ledna januar januara january jan janner jannera jaenner styczen stycznia janvier janeiro",
    "unor unora februar feber februara february feb luty lutego fevrier fevereiro",
    "brezen brezna marec marca march mar marz maerz marzec mars marco",
    "duben dubna april aprila apr kwiecien kwietnia avril abril",
    "kveten kvetna maj maja may mai maio",
    "cerven cervna jun juna june juni czerwiec czerwca juin junho",
    "cervenec cervence jul jula july juli lipiec lipca juillet julho",
    "srpen srpna august augusta aug sierpien sierpnia aout agosto",
    "zari september septembra sept sep wrzesien wrzesnia septembre setembro",
    "rijen rijna oktober oktobra october oct okt pazdziernik pazdziernika octobre outubro",
    "listopad listopadu november novembra nov listopada novembre novembro",
    "prosinec prosince december decembra dec dezember dez grudzien grudnia decembre dezembro",
];

const NUMBERS: [&str; 12] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12",
];

/// Číslo měsíce zapsaného slovem nebo římskou číslicí („12 V 1870“). Samotné „x“ je i nečitelná
/// číslice, jako říjen se proto bere jen mezi mezerami (`spaced`), ne v „12.x.1870“.
fn month_word(word: &str, spaced: bool) -> Option<&'static str> {
    if !word.chars().all(char::is_alphabetic) {
        return None;
    }
    let word = fold(&word.to_lowercase());
    const ROMAN: [&str; 12] = [
        "i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii",
    ];
    let roman = ROMAN
        .iter()
        .position(|r| *r == word && (spaced || word != "x"));
    roman
        .or_else(|| {
            MONTHS
                .iter()
                .position(|m| m.split(' ').any(|name| name == word))
        })
        .map(|i| NUMBERS[i])
}

/// Den, měsíc a rok, jak jsou napsané; měsíc slovem nebo římsky převedený na číslo.
fn parts(s: &str) -> Vec<&str> {
    let s = s.trim();
    let s = s.strip_prefix("r.").unwrap_or(s).trim();
    let s = s.strip_prefix("roku").unwrap_or(s).trim();
    let spaced = !s.contains(['.', ':', '/']);
    let mut parts: Vec<&str> = s
        .split(|c: char| c == '.' || c == ':' || c == '/' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect();
    // „12 maja 1870 r.“, portugalsky „12 de maio de 1870“
    if parts.len() > 2 && matches!(parts.last(), Some(&("r" | "roku"))) {
        parts.pop();
    }
    if parts.len() > 2 {
        parts.retain(|p| *p != "de");
    }
    if let [.., month, _] = parts.as_mut_slice()
        && let Some(n) = month_word(month, spaced)
    {
        *month = n;
    }
    parts
}

/// Přečtené datum a zda je v něm některá číslice nečitelná („19xx“).
struct Read {
    date: GenDate,
    unclear: bool,
}

/// Rozebere datum typu `26.6.1917`, `?.6.1917`, `6.1917`, `1917`, `r. 1712`.
/// Toleruje chyby ze staré verze (`12.3..1890`, `3.4 .1890`, `12.3:1890`).
fn parse_simple(s: &str) -> Option<PartialDate> {
    let parts = parts(s);
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    let num = |p: &str| -> Option<Option<u32>> {
        if p.chars().all(|c| c == '?') {
            Some(None)
        } else {
            p.parse::<u32>().ok().map(Some)
        }
    };
    let year = parts.last()?.parse::<i32>().ok()?;
    if !(1..=9999).contains(&year) {
        return None;
    }
    let mut date = PartialDate::year(year);
    match parts.len() {
        2 => date.month = num(parts[0])?.map(|m| m as u8),
        3 => {
            date.day = num(parts[0])?.map(|d| d as u8);
            date.month = num(parts[1])?.map(|m| m as u8);
        }
        _ => {}
    }
    if date.month.is_some_and(|m| !(1..=12).contains(&m))
        || date.day.is_some_and(|d| !(1..=31).contains(&d))
    {
        return None;
    }
    if date.month.is_none() {
        date.day = None;
    }
    Some(date)
}

impl GenDate {
    /// Převede datum zapsané v Ancestry 1 (česky i ve tvaru GEDCOM) nebo ve formuláři.
    /// Vrátí `None` pro prázdný text nebo samotný otazník. Datum s nečitelnou číslicí
    /// („28.4.19xx“) je rozmezí možných dnů, viz [`unclear`].
    pub fn parse_legacy(text: &str) -> Option<GenDate> {
        read(text).map(|r| r.date)
    }

    /// Totéž; `unclear` se nastaví, když je v datu nečitelná číslice.
    fn read_text(text: &str, unclear: &std::cell::Cell<bool>) -> Option<GenDate> {
        let ends = |s: &str| {
            parse_simple(s).map(|d| (d, d)).or_else(|| {
                let found = unclear::Mask::parse(s)?.ends()?;
                unclear.set(true);
                Some(found)
            })
        };
        let from_end = |s: &str| ends(s).map(|e| e.0);
        let to_end = |s: &str| ends(s).map(|e| e.1);
        let raw = text.trim();
        if raw.is_empty() || raw.chars().all(|c| c == '?') {
            return None;
        }
        let folded = fold(&raw.to_lowercase());
        let words: Vec<&str> = folded.split_whitespace().collect();

        // mezi X a Y / BET X AND Y (i slovensky, německy, polsky, francouzsky, portugalsky)
        if matches!(
            words.first(),
            Some(&("mezi" | "bet" | "between" | "medzi" | "zwischen" | "miedzy" | "entre"))
        ) {
            let rest = words[1..].join(" ");
            // „mezi 1885-1890“, „mezi 1885–1890“
            for sep in [
                " a ", " and ", " und ", " et ", " e ", "-", "–", " – ", " - ",
            ] {
                if let Some((a, b)) = rest.split_once(sep)
                    && let (Some(from), Some(to)) = (from_end(a), to_end(b))
                {
                    return Some(GenDate::Between { from, to });
                }
            }
            return Some(GenDate::Text(raw.to_string()));
        }
        // od X do Y / FROM X TO Y (von X bis Y, de X à Y, de X até Y)
        if matches!(words.first(), Some(&("od" | "from" | "von" | "de"))) {
            let rest = words[1..].join(" ");
            for sep in [" do ", " to ", " bis ", " a ", " ate "] {
                if let Some((a, b)) = rest.split_once(sep) {
                    return Some(GenDate::Period {
                        from: from_end(a),
                        to: to_end(b),
                    });
                }
            }
            if let Some(from) = from_end(&rest) {
                return Some(GenDate::Period {
                    from: Some(from),
                    to: None,
                });
            }
        }
        // do Y / TO Y (bis Y, jusqu'à Y, até Y)
        if matches!(
            words.first(),
            Some(&("do" | "to" | "bis" | "jusqu'a" | "jusqu’a" | "jusqu'au" | "jusqu'en" | "ate"))
        ) && let Some(to) = to_end(&words[1..].join(" "))
        {
            return Some(GenDate::Period {
                from: None,
                to: Some(to),
            });
        }
        // X – Y (tak období zapisuje import ze staré verze), i bez mezer „1885–1890“
        for sep in [" – ", " - ", " — ", "–", "—", "-"] {
            if let Some((a, b)) = folded.split_once(sep)
                && let (Some(from), Some(to)) = (from_end(a), to_end(b))
            {
                return Some(GenDate::Period {
                    from: Some(from),
                    to: Some(to),
                });
            }
        }

        // „odvozeno 12.3.1890 (z textu matriky)“: datum odvozené z textu (GEDCOM `INT`)
        // se počítá jako přesné, vysvětlení v závorce se pro řazení vynechá
        if matches!(
            words.first(),
            Some(
                &("odvozeno"
                    | "odvodene"
                    | "int"
                    | "interpreted"
                    | "abgeleitet"
                    | "wywodzone"
                    | "retirado"
                    | "interprete"
                    | "interpretado")
            )
        ) {
            let rest = words[1..].join(" ");
            let date = rest.split('(').next().unwrap_or_default();
            return Some(match parse_simple(date) {
                Some(date) => GenDate::exact(date),
                None => GenDate::Text(raw.to_string()),
            });
        }

        // Upřesnění data v jazycích programu (cs, sk, en/GEDCOM, de, pl, fr, pt).
        let qualifier = match words.first() {
            Some(&("pred" | "bef" | "before" | "vor" | "przed" | "avant" | "antes")) => {
                Some(DateQualifier::Before)
            }
            Some(&("po" | "aft" | "after" | "nach" | "apres" | "depois")) => {
                Some(DateQualifier::After)
            }
            Some(
                &("okolo" | "asi" | "cca" | "cca." | "kolem" | "kol." | "kol" | "priblizne"
                | "abt" | "about" | "um" | "etwa" | "ca" | "ca." | "ok." | "vers" | "env."
                | "environ" | "cerca" | "c."),
            ) => Some(DateQualifier::About),
            Some(
                &("odhadem" | "odhadom" | "est" | "estimated" | "geschatzt" | "estime"
                | "estimado" | "szacunkowo"),
            ) => Some(DateQualifier::Estimated),
            Some(
                &("spocteno" | "vypocteno" | "vypocitane" | "cal" | "calculated" | "berechnet"
                | "calcule" | "calculado" | "obliczono" | "wyliczono"),
            ) => Some(DateQualifier::Calculated),
            _ => None,
        };
        let (qualifier, rest) = match qualifier {
            // „antes de 1890“, „cerca de 1890“ (portugalsky)
            Some(q) if words.get(1) == Some(&"de") => (q, words[2..].join(" ")),
            Some(q) => (q, words[1..].join(" ")),
            None => (DateQualifier::Exact, words.join(" ")),
        };
        // „1890 ?“ = nejisté datum
        let (rest, uncertain) = match rest.strip_suffix('?') {
            Some(r)
                if !r.trim().is_empty()
                    && !r.trim_end().ends_with('.')
                    && unclear::Mask::parse(&rest).is_none() =>
            {
                (r.trim().to_string(), true)
            }
            _ => (rest, false),
        };
        // „okolo 185x“, „před 195x“
        if parse_simple(&rest).is_none()
            && let Some((from, to)) = ends(&rest)
        {
            return Some(match qualifier {
                DateQualifier::Before => GenDate::Single {
                    date: to,
                    qualifier,
                },
                DateQualifier::After => GenDate::Single {
                    date: from,
                    qualifier,
                },
                _ if from == to => GenDate::Single {
                    date: from,
                    qualifier,
                },
                _ => GenDate::Between { from, to },
            });
        }
        match parse_simple(&rest) {
            Some(date) => {
                let qualifier = if uncertain && qualifier == DateQualifier::Exact {
                    DateQualifier::About
                } else {
                    qualifier
                };
                Some(GenDate::Single { date, qualifier })
            }
            None => Some(GenDate::Text(raw.to_string())),
        }
    }
}

fn read(text: &str) -> Option<Read> {
    let unclear = std::cell::Cell::new(false);
    let date = GenDate::read_text(text, &unclear)?;
    let unclear = unclear.get() && !matches!(date, GenDate::Text(_));
    Some(Read { date, unclear })
}

#[cfg(test)]
mod legacy_tests {
    use super::*;

    #[test]
    fn month_written_as_a_word_or_roman_number() {
        let exact = |y, m, d| Some(GenDate::exact(PartialDate::ymd(y, m, d)));
        for text in [
            "12 maja 1870",
            "12 V 1870",
            "12.V.1870",
            "12 maja 1870 r.",
            "12. května 1870",
            "12 May 1870",
            "12. Mai 1870",
            "12 de maio de 1870",
        ] {
            assert_eq!(GenDate::parse_legacy(text), exact(1870, 5, 12), "{text}");
        }
        assert_eq!(
            GenDate::parse_legacy("3 października 1901"),
            exact(1901, 10, 3)
        );
        assert_eq!(GenDate::parse_legacy("3 X 1901"), exact(1901, 10, 3));
        // „x“ mezi tečkami je dál nečitelný měsíc
        assert_ne!(GenDate::parse_legacy("3.x.1901"), exact(1901, 10, 3));
        assert_eq!(
            GenDate::parse_legacy("około maja 1870"),
            GenDate::parse_legacy("około 5.1870")
        );
        assert_eq!(
            GenDate::parse_legacy("neznámo kdy 1870"),
            Some(GenDate::Text("neznámo kdy 1870".into()))
        );
    }

    #[test]
    fn interpreted_dates_are_exact() {
        for text in [
            "odvozeno 12.3.1890 (z matriky)",
            "odvodené 12.3.1890",
            "INT 12.3.1890 (text)",
            "abgeleitet 12.3.1890",
        ] {
            assert_eq!(
                single(text),
                (PartialDate::ymd(1890, 3, 12), DateQualifier::Exact),
                "{text}"
            );
        }
        assert!(matches!(
            GenDate::parse_legacy("odvozeno z matriky"),
            Some(GenDate::Text(_))
        ));
    }

    fn single(text: &str) -> (PartialDate, DateQualifier) {
        match GenDate::parse_legacy(text) {
            Some(GenDate::Single { date, qualifier }) => (date, qualifier),
            other => panic!("{text:?} -> {other:?}"),
        }
    }

    /// Upřesnění dat zapsaná v jiných jazycích programu se poznají stejně jako česká.
    #[test]
    fn parses_qualifiers_in_other_languages() {
        for (text, q) in [
            ("um 1890", DateQualifier::About),
            ("ca. 1890", DateQualifier::About),
            ("vers 1890", DateQualifier::About),
            ("około 1890", DateQualifier::About),
            ("cerca de 1890", DateQualifier::About),
            ("vor 1890", DateQualifier::Before),
            ("avant 1890", DateQualifier::Before),
            ("przed 1890", DateQualifier::Before),
            ("antes de 1890", DateQualifier::Before),
            ("nach 1890", DateQualifier::After),
            ("après 1890", DateQualifier::After),
            ("depois de 1890", DateQualifier::After),
            ("geschätzt 1890", DateQualifier::Estimated),
            ("estimé 1890", DateQualifier::Estimated),
            ("berechnet 1890", DateQualifier::Calculated),
            ("odhadom 1890", DateQualifier::Estimated),
            ("estimated 1890", DateQualifier::Estimated),
            ("vypočítané 1890", DateQualifier::Calculated),
            ("calculated 1890", DateQualifier::Calculated),
            ("szacunkowo 1890", DateQualifier::Estimated),
            ("obliczono 1890", DateQualifier::Calculated),
            ("estimado 1890", DateQualifier::Estimated),
            ("calculado 1890", DateQualifier::Calculated),
        ] {
            assert_eq!(single(text), (PartialDate::year(1890), q), "{text}");
        }
        let between = GenDate::Between {
            from: PartialDate::year(1850),
            to: PartialDate::year(1860),
        };
        for text in [
            "zwischen 1850 und 1860",
            "entre 1850 et 1860",
            "entre 1850 e 1860",
            "między 1850 a 1860",
            "medzi 1850 a 1860",
        ] {
            assert_eq!(GenDate::parse_legacy(text), Some(between.clone()), "{text}");
        }
        let period = GenDate::Period {
            from: Some(PartialDate::year(1850)),
            to: Some(PartialDate::year(1860)),
        };
        for text in [
            "von 1850 bis 1860",
            "de 1850 à 1860",
            "de 1850 a 1860",
            "de 1850 até 1860",
            "od 1850 do 1860",
        ] {
            assert_eq!(GenDate::parse_legacy(text), Some(period.clone()), "{text}");
        }
        for text in ["bis 1860", "jusqu'à 1860", "jusqu’à 1860", "até 1860"] {
            assert_eq!(
                GenDate::parse_legacy(text),
                Some(GenDate::Period {
                    from: None,
                    to: Some(PartialDate::year(1860))
                }),
                "{text}"
            );
        }
    }

    /// Slova, kterými program v každém jazyce zapisuje upřesnění data (`gdate.*`),
    /// musí jít přečíst zpět.
    #[test]
    fn reads_back_dates_written_in_every_language() {
        use crate::i18n::{Lang, lookup_in};
        let fill = |key: &str, lang: Lang| {
            lookup_in(lang, &[key])
                .replace("{date}", "1890")
                .replace("{from}", "1850")
                .replace("{to}", "1860")
        };
        for lang in Lang::ALL {
            for (key, q) in [
                ("gdate.about", DateQualifier::About),
                ("gdate.estimated", DateQualifier::Estimated),
                ("gdate.calculated", DateQualifier::Calculated),
                ("gdate.before", DateQualifier::Before),
                ("gdate.after", DateQualifier::After),
            ] {
                let text = fill(key, lang);
                assert_eq!(
                    single(&text),
                    (PartialDate::year(1890), q),
                    "{lang:?} {text}"
                );
            }
            let text = fill("gdate.between", lang);
            assert_eq!(
                GenDate::parse_legacy(&text),
                Some(GenDate::Between {
                    from: PartialDate::year(1850),
                    to: PartialDate::year(1860)
                }),
                "{lang:?} {text}"
            );
            let text = fill("gdate.from", lang);
            assert_eq!(
                GenDate::parse_legacy(&text),
                Some(GenDate::Period {
                    from: Some(PartialDate::year(1890)),
                    to: None
                }),
                "{lang:?} {text}"
            );
            let text = fill("gdate.to", lang);
            assert_eq!(
                GenDate::parse_legacy(&text),
                Some(GenDate::Period {
                    from: None,
                    to: Some(PartialDate::year(1890))
                }),
                "{lang:?} {text}"
            );
        }
    }

    #[test]
    fn reads_common_shortcuts() {
        assert_eq!(
            single("kol. 1890"),
            (PartialDate::year(1890), DateQualifier::About)
        );
        let between = Some(GenDate::Between {
            from: PartialDate::year(1885),
            to: PartialDate::year(1890),
        });
        assert_eq!(GenDate::parse_legacy("mezi 1885-1890"), between);
        assert_eq!(GenDate::parse_legacy("mezi 1885–1890"), between);
        let period = Some(GenDate::Period {
            from: Some(PartialDate::year(1885)),
            to: Some(PartialDate::year(1890)),
        });
        assert_eq!(GenDate::parse_legacy("1885-1890"), period);
        assert_eq!(GenDate::parse_legacy("1885–1890"), period);
        assert_eq!(
            GenDate::parse_legacy("12-3-1890"),
            Some(GenDate::Text("12-3-1890".into()))
        );
    }

    #[test]
    fn parses_old_formats() {
        assert_eq!(
            single("26.6.1917"),
            (PartialDate::ymd(1917, 6, 26), DateQualifier::Exact)
        );
        assert_eq!(single("1917").0, PartialDate::year(1917));
        assert_eq!(
            single("?.6.1917").0,
            PartialDate {
                year: 1917,
                month: Some(6),
                day: None
            }
        );
        assert_eq!(
            single("6.1917").0,
            PartialDate {
                year: 1917,
                month: Some(6),
                day: None
            }
        );
        assert_eq!(
            single("okolo 1850"),
            (PartialDate::year(1850), DateQualifier::About)
        );
        assert_eq!(
            single(" před r.1712"),
            (PartialDate::year(1712), DateQualifier::Before)
        );
        assert_eq!(single("pred r.1712").1, DateQualifier::Before);
        assert_eq!(single("12.3..1890").0, PartialDate::ymd(1890, 3, 12));
        assert_eq!(single("3.4 .1890").0, PartialDate::ymd(1890, 4, 3));
        assert_eq!(single("12.3:1890").0, PartialDate::ymd(1890, 3, 12));
        assert_eq!(
            single("1890 ?"),
            (PartialDate::year(1890), DateQualifier::About)
        );
        assert_eq!(single("ABT 1850").1, DateQualifier::About);
        assert_eq!(single("about 1850").1, DateQualifier::About);
        assert_eq!(single("približne 1850").1, DateQualifier::About);
        assert_eq!(single("before 1850").1, DateQualifier::Before);
    }

    #[test]
    fn parses_ranges_and_text() {
        for text in ["medzi 1850 a 1860", "between 1850 and 1860"] {
            assert_eq!(
                GenDate::parse_legacy(text),
                Some(GenDate::Between {
                    from: PartialDate::year(1850),
                    to: PartialDate::year(1860)
                }),
                "{text}"
            );
        }
        assert_eq!(
            GenDate::parse_legacy("mezi 1850 a 1860"),
            Some(GenDate::Between {
                from: PartialDate::year(1850),
                to: PartialDate::year(1860)
            })
        );
        assert_eq!(
            GenDate::parse_legacy("do 1980"),
            Some(GenDate::Period {
                from: None,
                to: Some(PartialDate::year(1980))
            })
        );
        assert_eq!(
            GenDate::parse_legacy("1970 – 3.1980"),
            Some(GenDate::Period {
                from: Some(PartialDate::year(1970)),
                to: Some(PartialDate {
                    year: 1980,
                    month: Some(3),
                    day: None
                })
            })
        );
        assert_eq!(GenDate::parse_legacy("?"), None);
        assert_eq!(GenDate::parse_legacy(""), None);
        assert_eq!(
            GenDate::parse_legacy("za Rakouska"),
            Some(GenDate::Text("za Rakouska".into()))
        );
    }
}
