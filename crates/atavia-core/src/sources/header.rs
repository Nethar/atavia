//! První řádek přepisu zápisu, jak ho píší badatelé:
//! „Matrika N Zhoř 1843–1890, sign. 3095, pag. 75, snímek 79, rok 1860“.
//! Z něj se dá vyplnit pramen (název a signatura) a strana citace.

use serde::{Deserialize, Serialize};

use crate::search::fold;

/// Pramen a strana z prvního řádku přepisu.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CitationHeader {
    /// Název pramene („Matrika N Zhoř 1843–1890“).
    pub title: String,
    /// Signatura („3095“).
    pub call_number: String,
    /// Strana, folio, snímek („pag. 75, snímek 79“).
    pub page: String,
}

/// Začátky částí, které patří ke straně citace.
const PAGE_WORDS: [&str; 9] = [
    "pag", "fol", "str", "strana", "snimek", "sn", "list", "zaznam", "c. z",
];

/// Začátky částí se signaturou.
const SIGN_WORDS: [&str; 4] = ["sign", "signatura", "inv", "kniha c"];

fn starts_with_word(folded: &str, words: &[&str]) -> Option<usize> {
    words.iter().find_map(|w| {
        let rest = folded.strip_prefix(w)?;
        match rest.chars().next() {
            None => Some(w.len()),
            Some(c) if c == '.' || c == ' ' || c == ':' || c.is_ascii_digit() => Some(w.len()),
            _ => None,
        }
    })
}

/// Signatura Zemského archivu v Opavě („Ka II 26“, „Př VIII 25“), poznatelná i bez „sign.“.
fn is_opava_sign(part: &str) -> bool {
    let words: Vec<&str> = part.split_whitespace().collect();
    let [district, roman, number] = words[..] else {
        return false;
    };
    district.chars().count() <= 3
        && district.chars().next().is_some_and(char::is_uppercase)
        && district.chars().all(char::is_alphabetic)
        && roman.chars().all(|c| "IVXLC".contains(c))
        && number.starts_with(|c: char| c.is_ascii_digit())
        && number.chars().all(char::is_alphanumeric)
}

/// Rozloží první řádek přepisu. `None`, když řádek nevypadá jako popis pramene
/// (chybí strana i signatura, nebo název).
pub fn parse_header(text: &str) -> Option<CitationHeader> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let mut title: Vec<&str> = Vec::new();
    let mut call_number = String::new();
    let mut page: Vec<&str> = Vec::new();
    for part in line.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let folded = fold(part);
        // „fol. 1, č. 4“: číslo zápisu patří ke straně, před stranou by to mohla být signatura
        let entry = !page.is_empty()
            && folded
                .strip_prefix("c.")
                .is_some_and(|n| n.trim().starts_with(|c: char| c.is_ascii_digit()));
        if entry || starts_with_word(&folded, &PAGE_WORDS).is_some() {
            page.push(part);
        } else if let Some(n) = starts_with_word(&folded, &SIGN_WORDS) {
            if call_number.is_empty() {
                // „sign. 3095“ → „3095“ (fold nemění délku u ASCII začátku)
                call_number = part
                    .get(n..)
                    .unwrap_or("")
                    .trim_start_matches(['.', ':', ' '])
                    .trim()
                    .to_string();
            }
        } else if is_opava_sign(part) {
            if call_number.is_empty() {
                call_number = part.to_string();
            }
        } else if page.is_empty() && call_number.is_empty() {
            title.push(part);
        }
        // ostatní (rok zápisu, poznámky za stranou) se přeskočí
    }
    let title = title.join(", ");
    if title.is_empty() || (page.is_empty() && call_number.is_empty()) {
        return None;
    }
    Some(CitationHeader {
        title,
        call_number,
        page: page.join(", "),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_researcher_header() {
        assert_eq!(
            parse_header(
                "Matrika N Zhoř 1843–1890, sign. 3095, pag. 75, snímek 79, rok 1860\nDatum: …"
            ),
            Some(CitationHeader {
                title: "Matrika N Zhoř 1843–1890".into(),
                call_number: "3095".into(),
                page: "pag. 75, snímek 79".into(),
            })
        );
        assert_eq!(
            parse_header("Matrika O 1784–1850, Mirotice, fol. 12"),
            Some(CitationHeader {
                title: "Matrika O 1784–1850, Mirotice".into(),
                call_number: String::new(),
                page: "fol. 12".into(),
            })
        );
        // signatura z Opavy se pozná i bez „sign.“, před stranou i za ní
        for line in [
            "Gemeinde Solca 1878, V., Ka II 26, fol. 1, č. 4",
            "Gemeinde Solca 1878, V., sign. Ka II 26, fol. 1, č. 4",
            "Gemeinde Solca 1878, V., fol. 1, č. 4, Ka II 26",
        ] {
            assert_eq!(
                parse_header(line),
                Some(CitationHeader {
                    title: "Gemeinde Solca 1878, V.".into(),
                    call_number: "Ka II 26".into(),
                    page: "fol. 1, č. 4".into(),
                }),
                "{line}"
            );
        }
        assert_eq!(parse_header("Dne 3. února narozen, 4. pokřtěn"), None);
        assert_eq!(parse_header(""), None);
    }
}
