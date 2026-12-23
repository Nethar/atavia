//! Řádek „Délka života“ na stránce osoby.
//!
//! Počítá jen z událostí, které na webu po uplatnění ochrany soukromí zůstaly:
//! u osoby se skrytým narozením nebo úmrtím tedy řádek není.

use crate::calendar::Ymd;
use crate::calendar::age::length;
use crate::date::PartialDate;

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
    if to <= from {
        return String::new();
    }
    let time = length(from, to);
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
}
