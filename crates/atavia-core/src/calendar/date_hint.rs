//! Nápověda k poli data: jak program napsané datum pochopil, co je na něm
//! špatně a jak by vypadalo s jiným upřesněním (okolo, před, po, mezi …).

use serde::Serialize;

use crate::check::check_date;
use crate::date::{DateQualifier, GenDate, PartialDate, unclear};
use crate::gedcom::dates::date_text;

/// Druh data, jak ho uživatel zapsal (a jak ho volí štítky pod polem).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DateKind {
    Exact,
    About,
    Before,
    After,
    Between,
    Estimated,
    Calculated,
    Period,
    /// Některá číslice je nečitelná („28.4.19xx“).
    Unclear,
    /// Text, kterému program nerozumí.
    Text,
}

/// Stejné datum s jiným upřesněním (pro štítek pod polem).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DateVariant {
    pub kind: DateKind,
    /// Nový text pole.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DateHint {
    /// `None` u prázdného pole.
    pub kind: Option<DateKind>,
    /// Jak program datum chápe („rok 1890, přibližně“).
    pub meaning: Option<String>,
    /// Co je na datu špatně (stejná hláška jako u kontroly rodokmenu).
    pub problem: Option<String>,
    /// Přepsání pro štítky přesně · okolo · před · po · mezi · odhadem.
    pub variants: Vec<DateVariant>,
}

/// Štítky pod polem data v tomto pořadí.
const CHIPS: [DateKind; 6] = [
    DateKind::Exact,
    DateKind::About,
    DateKind::Before,
    DateKind::After,
    DateKind::Between,
    DateKind::Estimated,
];

/// Datum, jak ho uživatel píše (`12.3.1890`, `3.1890`, `1890`).
fn plain(d: &PartialDate) -> String {
    date_text(&GenDate::exact(*d))
}

/// Datum slovy podle toho, co je známo: „12. března 1890“, „březen 1890“, „rok 1890“.
fn words(d: &PartialDate) -> String {
    match (d.day, d.month) {
        (None, None) => tr!("datehint.year", year = d.year),
        _ => in_range(d),
    }
}

/// Totéž v rozmezí, kde stačí samotný rok („v rozmezí 1885 až 1890“).
fn in_range(d: &PartialDate) -> String {
    match (d.day, d.month) {
        (Some(day), Some(m)) => tr!(
            "date.long",
            day = day,
            month = crate::i18n::text(&format!("month_of.{m}")),
            year = d.year
        ),
        (None, Some(m)) => tr!(
            "datehint.month",
            month = crate::i18n::text(&format!("month.{m}")),
            year = d.year
        ),
        _ => d.year.to_string(),
    }
}

fn kind_of(date: &GenDate) -> DateKind {
    match date {
        GenDate::Single { qualifier, .. } => match qualifier {
            DateQualifier::Exact => DateKind::Exact,
            DateQualifier::About => DateKind::About,
            DateQualifier::Estimated => DateKind::Estimated,
            DateQualifier::Calculated => DateKind::Calculated,
            DateQualifier::Before => DateKind::Before,
            DateQualifier::After => DateKind::After,
        },
        GenDate::Between { .. } => DateKind::Between,
        GenDate::Period { .. } => DateKind::Period,
        GenDate::Text(_) => DateKind::Text,
    }
}

fn meaning(date: &GenDate) -> Option<String> {
    Some(match date {
        GenDate::Single { date, qualifier } => {
            let d = words(date);
            match qualifier {
                DateQualifier::Exact => d,
                DateQualifier::About => tr!("datehint.about", date = d),
                DateQualifier::Estimated => tr!("datehint.estimated", date = d),
                DateQualifier::Calculated => tr!("datehint.calculated", date = d),
                DateQualifier::Before => tr!("datehint.before", date = d),
                DateQualifier::After => tr!("datehint.after", date = d),
            }
        }
        GenDate::Between { from, to } => {
            tr!("datehint.between", from = in_range(from), to = in_range(to))
        }
        GenDate::Period { from, to } => match (from, to) {
            (Some(f), Some(t)) => tr!("datehint.period", from = in_range(f), to = in_range(t)),
            (Some(f), None) => tr!("datehint.period_from", date = words(f)),
            (None, Some(t)) => tr!("datehint.period_to", date = words(t)),
            (None, None) => return None,
        },
        GenDate::Text(_) => return None,
    })
}

/// Začátek šablony před prvním dosazeným datem („okolo “, „mezi “).
fn prefix(template: String) -> String {
    template
        .split('\u{1}')
        .next()
        .unwrap_or_default()
        .to_string()
}

/// „mezi 1890 a “: rozmezí, kde druhé datum teprve uživatel dopíše.
fn between_open(from: &PartialDate) -> String {
    let t = tr!("gdate.between", from = plain(from), to = '\u{1}');
    prefix(t)
}

fn variant(kind: DateKind, base: Option<&PartialDate>, current: &Option<GenDate>) -> String {
    let single = |q| match base {
        Some(d) => date_text(&GenDate::Single {
            date: *d,
            qualifier: q,
        }),
        None => match q {
            DateQualifier::Exact => String::new(),
            DateQualifier::About => prefix(tr!("gdate.about", date = '\u{1}')),
            DateQualifier::Estimated => prefix(tr!("gdate.estimated", date = '\u{1}')),
            DateQualifier::Calculated => prefix(tr!("gdate.calculated", date = '\u{1}')),
            DateQualifier::Before => prefix(tr!("gdate.before", date = '\u{1}')),
            DateQualifier::After => prefix(tr!("gdate.after", date = '\u{1}')),
        },
    };
    match kind {
        DateKind::Exact => single(DateQualifier::Exact),
        DateKind::About => single(DateQualifier::About),
        DateKind::Before => single(DateQualifier::Before),
        DateKind::After => single(DateQualifier::After),
        DateKind::Estimated => single(DateQualifier::Estimated),
        DateKind::Calculated => single(DateQualifier::Calculated),
        DateKind::Between => match (current, base) {
            (Some(d @ GenDate::Between { .. }), _) => date_text(d),
            (_, Some(d)) => between_open(d),
            (_, None) => prefix(tr!("gdate.between", from = '\u{1}', to = '\u{2}')),
        },
        DateKind::Period | DateKind::Unclear | DateKind::Text => String::new(),
    }
}

/// Rozebere text pole data pro nápovědu pod polem.
pub fn date_hint(text: &str) -> DateHint {
    let date = GenDate::parse_legacy(text);
    let base = match &date {
        Some(GenDate::Single { date, .. }) => Some(*date),
        Some(GenDate::Between { from, .. }) => Some(*from),
        Some(GenDate::Period { from, to }) => from.or(*to),
        _ => None,
    };
    // štítky by nečitelné číslice přepsaly prvním možným datem
    let unclear = unclear::read(text);
    let understood = unclear.is_none() && !matches!(date, Some(GenDate::Text(_)));
    let variants = if understood {
        CHIPS
            .iter()
            .map(|&kind| DateVariant {
                kind,
                text: variant(kind, base.as_ref(), &date),
            })
            .collect()
    } else {
        Vec::new()
    };
    DateHint {
        kind: if unclear.is_some() {
            Some(DateKind::Unclear)
        } else {
            date.as_ref().map(kind_of)
        },
        meaning: match unclear {
            // možné dny nemusí jít za sebou, proto ne „někdy v rozmezí“
            Some(GenDate::Between { from, to }) => Some(tr!(
                "datehint.unclear",
                from = in_range(&from),
                to = in_range(&to)
            )),
            _ => date.as_ref().and_then(meaning),
        },
        problem: check_date(text),
        variants,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_of(h: &DateHint, kind: DateKind) -> &str {
        &h.variants.iter().find(|v| v.kind == kind).unwrap().text
    }

    #[test]
    fn explains_and_rewrites_dates() {
        let h = date_hint("okolo 1890");
        assert_eq!(h.kind, Some(DateKind::About));
        assert_eq!(h.meaning.as_deref(), Some("rok 1890, přibližně"));
        assert_eq!(h.problem, None);
        assert_eq!(text_of(&h, DateKind::Exact), "1890");
        assert_eq!(text_of(&h, DateKind::Before), "před 1890");
        assert_eq!(text_of(&h, DateKind::Between), "mezi 1890 a ");

        let h = date_hint("12.3.1890");
        assert_eq!(h.kind, Some(DateKind::Exact));
        assert_eq!(h.meaning.as_deref(), Some("12. března 1890"));
        assert_eq!(text_of(&h, DateKind::About), "okolo 12.3.1890");

        let h = date_hint("před 3.1890");
        assert_eq!(h.meaning.as_deref(), Some("březen 1890 nebo dříve"));

        let h = date_hint("mezi 1885 a 1890");
        assert_eq!(h.kind, Some(DateKind::Between));
        assert_eq!(text_of(&h, DateKind::Between), "mezi 1885 a 1890");
        assert_eq!(text_of(&h, DateKind::Exact), "1885");
        assert_eq!(h.meaning.as_deref(), Some("někdy v rozmezí 1885 až 1890"));
    }

    #[test]
    fn explains_unreadable_digits() {
        let h = date_hint("28.4.19x5");
        assert_eq!(h.kind, Some(DateKind::Unclear));
        assert_eq!(
            h.meaning.as_deref(),
            Some("nejdříve 28. dubna 1905, nejpozději 28. dubna 1995")
        );
        assert_eq!(h.problem, None);
        assert!(h.variants.is_empty());
        assert_eq!(date_hint("20xx").problem, None);
    }

    #[test]
    fn empty_field_offers_words_only() {
        let h = date_hint("");
        assert_eq!(h.kind, None);
        assert_eq!(h.meaning, None);
        assert_eq!(text_of(&h, DateKind::About), "okolo ");
        assert_eq!(text_of(&h, DateKind::Between), "mezi ");
        assert_eq!(text_of(&h, DateKind::Exact), "");
    }

    #[test]
    fn unknown_text_has_a_problem_and_no_chips() {
        let h = date_hint("za Rakouska");
        assert_eq!(h.kind, Some(DateKind::Text));
        assert!(h.problem.unwrap().contains("okolo 1890"));
        assert!(h.variants.is_empty());
        let h = date_hint("31.2.1890");
        assert!(h.problem.unwrap().contains("neexistuje"));
    }
}
