//! První řádek přepisu zápisu, jak ho píší badatelé:
//! „Matrika N Zhoř 1843–1890, sign. 3095, pag. 75, snímek 79, rok 1860“, případně
//! i s inventárním číslem a archivem. Z něj se dá najít nebo vyplnit pramen a strana citace.

use serde::{Deserialize, Serialize};

use super::known::find_book;
use super::{SourceData, SourceId, guess_scope};
use crate::search::fold;
use crate::store::{Store, StoreError};

/// Pramen a strana z prvního řádku přepisu.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CitationHeader {
    /// Název pramene („Matrika N Zhoř 1843–1890“).
    pub title: String,
    /// Signatura („3095“).
    pub call_number: String,
    /// Strana, folio, snímek („pag. 75, snímek 79“).
    pub page: String,
    /// Archiv („Zemský archiv v Opavě“).
    pub repository: String,
    /// Inventární číslo vedle signatury („inv. č. 3021“); bez signatury je v ní.
    pub note: String,
    /// Kniha, která už v rodokmenu je.
    pub existing: Option<SourceId>,
}

/// Začátky částí, které patří ke straně citace.
const PAGE_WORDS: [&str; 9] = [
    "pag", "fol", "str", "strana", "snimek", "sn", "list", "zaznam", "c. z",
];

/// Začátky částí se signaturou.
const SIGN_WORDS: [&str; 3] = ["sign", "signatura", "kniha c"];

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

/// Název archivu („Zemský archiv v Opavě“, „MZA Brno“).
fn is_archive(part: &str) -> bool {
    let first = part.split_whitespace().next().unwrap_or("");
    ["SOA", "MZA", "ZA", "ZAO", "AHMP"].contains(&first)
        || fold(part)
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w.ends_with("archiv") || ["archive", "archives", "archiwum"].contains(&w))
}

/// Rozloží první řádek přepisu. `None`, když řádek nevypadá jako popis pramene
/// (chybí strana i signatura, nebo název).
pub fn parse_header(text: &str) -> Option<CitationHeader> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let mut title: Vec<&str> = Vec::new();
    let mut call_number = String::new();
    let mut page: Vec<&str> = Vec::new();
    let mut repository = String::new();
    let mut inventory = String::new();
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
        } else if starts_with_word(&folded, &["inv"]).is_some() {
            if inventory.is_empty() {
                inventory = part.to_string();
            }
        } else if is_archive(part) {
            if repository.is_empty() {
                repository = part.to_string();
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
    if call_number.is_empty() {
        call_number = std::mem::take(&mut inventory);
    }
    // samotný archiv v textu ještě není popis knihy, ten má i období
    let book = !repository.is_empty() && guess_scope(&title).from.is_some();
    if title.is_empty() || (page.is_empty() && call_number.is_empty() && !book) {
        return None;
    }
    Some(CitationHeader {
        title,
        call_number,
        page: page.join(", "),
        repository,
        note: inventory,
        existing: None,
    })
}

impl Store {
    /// Rozloží řádek s popisem zápisu a najde knihu, kterou už rodokmen má.
    pub fn source_from_line(&self, text: &str) -> Result<Option<CitationHeader>, StoreError> {
        let Some(mut found) = parse_header(text) else {
            return Ok(None);
        };
        let wanted = SourceData {
            title: found.title.clone(),
            repository: found.repository.clone(),
            call_number: found.call_number.clone(),
            note: found.note.clone(),
            scope: guess_scope(&found.title),
            ..SourceData::default()
        };
        found.existing = find_book(&self.sources()?, &wanted).map(|b| b.id);
        Ok(Some(found))
    }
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
                ..CitationHeader::default()
            })
        );
        assert_eq!(
            parse_header("Matrika O 1784–1850, Mirotice, fol. 12"),
            Some(CitationHeader {
                title: "Matrika O 1784–1850, Mirotice".into(),
                call_number: String::new(),
                page: "fol. 12".into(),
                ..CitationHeader::default()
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
                    ..CitationHeader::default()
                }),
                "{line}"
            );
        }
        // celý popis knihy i s archivem; bez signatury je signaturou inventární číslo
        assert_eq!(
            parse_header(
                "Matrika O 1878–1899, Albrechtice, Karviná, Solca, sign. Ka II 26, inv. č. 3021, Zemský archiv v Opavě"
            ),
            Some(CitationHeader {
                title: "Matrika O 1878–1899, Albrechtice, Karviná, Solca".into(),
                call_number: "Ka II 26".into(),
                note: "inv. č. 3021".into(),
                repository: "Zemský archiv v Opavě".into(),
                ..CitationHeader::default()
            })
        );
        assert_eq!(
            parse_header("Matrika N Telč 1880–1890, MZA Brno, inv. č. 12"),
            Some(CitationHeader {
                title: "Matrika N Telč 1880–1890".into(),
                call_number: "inv. č. 12".into(),
                repository: "MZA Brno".into(),
                ..CitationHeader::default()
            })
        );
        assert_eq!(
            parse_header(
                "Matrika N Lhota 1837–1890, Státní oblastní archiv v Hradci Králové, sign. 3134, str. 50"
            ),
            Some(CitationHeader {
                title: "Matrika N Lhota 1837–1890".into(),
                call_number: "3134".into(),
                page: "str. 50".into(),
                repository: "Státní oblastní archiv v Hradci Králové".into(),
                ..CitationHeader::default()
            })
        );
        assert_eq!(parse_header("Dopis, který poslal archiv"), None);
        assert_eq!(parse_header("Dne 3. února narozen, 4. pokřtěn"), None);
        assert_eq!(parse_header(""), None);
    }

    #[test]
    fn finds_known_book() {
        let mut store = Store::in_memory().unwrap();
        let id = store
            .create_source(&SourceData {
                title: "Matrika O Solca 1878–1899".into(),
                repository: "ZA Opava".into(),
                call_number: "Ka II 26".into(),
                ..SourceData::default()
            })
            .unwrap();
        let find = |line: &str| store.source_from_line(line).unwrap().unwrap().existing;
        assert_eq!(
            find("Matrika O 1878–1899, Karviná, Solca, sign. Ka II 26, Zemský archiv v Opavě"),
            Some(id)
        );
        assert_eq!(find("matrika o solca 1878–1899, fol. 3"), Some(id));
        assert_eq!(find("Matrika O 1878–1899, Solca, sign. Ka II 27"), None);
    }
}
