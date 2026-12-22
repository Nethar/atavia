//! Řádek „Délka života“ na stránce osoby.
//!
//! Počítá jen z událostí, které na webu po uplatnění ochrany soukromí zůstaly:
//! u osoby se skrytým narozením nebo úmrtím tedy řádek není.

use crate::calendar::{Ymd, difference};
use crate::date::PartialDate;
use crate::i18n::{Lang, language};

use super::html::h;
use super::model::exact;

/// Celý řádek jako HTML, nebo prázdný text, není-li z čeho délku přesně určit.
/// `death` je `None`, když osoba nemá událost úmrtí.
pub(super) fn lifespan(
    birth: Option<&str>,
    death: Option<&str>,
    living: bool,
    today: PartialDate,
) -> String {
    let end = match death {
        Some(date) => exact(date),
        None if living => Some(today),
        None => None,
    };
    let (Some(from), Some(to)) = (birth.and_then(exact).and_then(ymd), end.and_then(ymd)) else {
        return String::new();
    };
    let Some(time) = length(from, to) else {
        return String::new();
    };
    let line = if death.is_none() {
        tr!("web.person.lifespan_so_far", time = time)
    } else {
        tr!("web.person.lifespan", time = time)
    };
    format!(r#"<p class="lifespan">{}</p>"#, h(&line))
}

fn ymd(d: PartialDate) -> Option<Ymd> {
    Ymd::new(d.year, d.month?, d.day?)
}

/// „68 let 4 měsíce 6 dní (24 964 dní)“, do jednoho měsíce jen „6 dní“.
fn length(from: Ymd, to: Ymd) -> Option<String> {
    let d = difference(from, to);
    if d.negative || d.days == 0 {
        return None;
    }
    let mut parts = Vec::new();
    if d.years > 0 {
        parts.push(trn!("time.years", d.years));
    }
    if d.months > 0 {
        parts.push(trn!("time.months", d.months));
    }
    if parts.is_empty() {
        return Some(trn!("time.days", d.days));
    }
    if d.rest_days > 0 {
        parts.push(trn!("time.days", d.rest_days));
    }
    // tvar slova podle počtu, číslo s oddělenými tisíci
    let total = crate::i18n::fill(
        crate::i18n::text_n("time.days", d.days),
        &[("n", &grouped(d.days, language()))],
    );
    Some(format!("{} ({total})", parts.join(" ")))
}

/// Číslo s oddělenými tisíci podle zvyklosti jazyka.
fn grouped(n: i64, lang: Lang) -> String {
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

    const TODAY: PartialDate = PartialDate {
        year: 2026,
        month: Some(12),
        day: Some(17),
    };

    fn text(birth: &str, death: Option<&str>, living: bool) -> String {
        lifespan(Some(birth), death, living, TODAY).replace('\u{a0}', " ")
    }

    #[test]
    fn dead_and_living() {
        assert_eq!(
            text("28.2.1944", Some("4.7.2012"), false),
            r#"<p class="lifespan">Délka života: 68 let 4 měsíce 6 dní (24 964 dní)</p>"#
        );
        assert_eq!(
            text("9.9.1973", None, true),
            r#"<p class="lifespan">Dosavadní délka života: 53 let 3 měsíce 8 dní (19 457 dní)</p>"#
        );
        assert!(
            text("1.1.1900", Some("2.2.1901"), false).contains("1 rok 1 měsíc 1 den (397 dní)")
        );
        assert!(text("1.1.1900", Some("4.1.1900"), false).contains(": 3 dny<"));
    }

    #[test]
    fn only_exact_dates() {
        assert_eq!(text("1944", Some("4.7.2012"), false), "");
        assert_eq!(text("asi 28.2.1944", Some("4.7.2012"), false), "");
        assert_eq!(text("28.2.1944", Some("2012"), false), "");
        assert_eq!(text("28.2.1944", Some(""), false), "");
        // zemřelý bez úmrtí, úmrtí před narozením
        assert_eq!(text("28.2.1944", None, false), "");
        assert_eq!(text("28.2.1944", Some("4.7.1912"), false), "");
        assert_eq!(lifespan(None, None, true, TODAY), "");
    }

    #[test]
    fn thousands() {
        assert_eq!(grouped(397, Lang::Cs), "397");
        assert_eq!(grouped(24_964, Lang::Cs), "24\u{a0}964");
        assert_eq!(grouped(1_234_567, Lang::En), "1,234,567");
        assert_eq!(grouped(24_964, Lang::De), "24.964");
    }
}
