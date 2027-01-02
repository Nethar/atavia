//! Rozšířené hledání, skupiny, hromadné úpravy a mazání, oddělení rodokmenu a kontrola celého rodokmenu.
//!
//! - [`detail`]: podrobné hledání (slova ve všech údajích a léta událostí),
//! - [`find`]: pole, ve kterých se hledá,
//! - [`groups`]: skupiny osob (správce, naplnění, hromadné vyplnění, uzamčení),
//! - [`selection`]: výběr osob (předci, potomci …), nepřipojené osoby,
//!   hromadné mazání a nový rodokmen z vybraných osob,
//! - [`quick`]: hledání ve všech údajích při psaní v rychlém skoku,
//! - [`list_extras`]: místo narození a otec pro seznam osob vlevo.

pub mod cutoff;
pub mod detail;
mod duplicate_parents;
pub mod duplicates;
pub mod find;
pub mod groups;
pub mod list_extras;
pub mod merge_persons;
pub mod quick;
pub mod selection;
mod words;

pub use cutoff::{Cutoff, MissingPerson, SelectionPart};
pub use detail::{DetailQuery, HitMatch, SearchHit, SearchResult};
pub use duplicates::DuplicatePair;
pub use find::TextField;
pub use groups::{FillField, GroupFill, GroupId, GroupInfo};
pub use merge_persons::{MergeFact, MergeSide, PersonMergePreview};
pub use quick::{QuickHit, QuickMatch};
pub use selection::Expand;

/// Převede text na malá písmena bez diakritiky (pro hledání nezávislé na háčcích a čárkách).
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    fold_into(s, &mut out);
    out
}

/// Jako [`fold`], ale do připraveného textu. Prochází se tak celý rodokmen i s dlouhými
/// poznámkami, proto se běžná česká písmena převádějí tabulkou po bajtech.
pub(crate) fn fold_into(s: &str, out: &mut String) {
    let mut buf = std::mem::take(out).into_bytes();
    buf.clear();
    buf.resize(s.len(), 0);
    // `o` je délka výsledku; převod tabulkou text nikdy neprodlouží
    let mut o = 0;
    let bytes = s.as_bytes();
    let latin = &*LATIN;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 0x80 {
            buf[o] = b.to_ascii_lowercase();
            o += 1;
            i += 1;
            continue;
        }
        // dvoubajtová písmena U+00C0–U+017F (á, Č, ř, ł …)
        if (0xC3..=0xC5).contains(&b) {
            let plain = latin[usize::from(b - 0xC3) * 64 + usize::from(bytes[i + 1] & 0x3F)];
            if plain != 0 {
                buf[o] = plain;
                o += 1;
                i += 2;
                continue;
            }
        }
        let c = s[i..].chars().next().unwrap_or_default();
        for l in c.to_lowercase().map(plain) {
            let mut utf8 = [0; 4];
            let l = l.encode_utf8(&mut utf8).as_bytes();
            // vzácná písmena, která jsou malá delší než velká
            if o + l.len() + (bytes.len() - i) > buf.len() {
                buf.resize(buf.len() + 8, 0);
            }
            buf[o..o + l.len()].copy_from_slice(l);
            o += l.len();
        }
        i += c.len_utf8();
    }
    buf.truncate(o);
    *out = String::from_utf8(buf).unwrap_or_default();
}

/// Písmena U+00C0–U+017F, ze kterých zbude jedno písmeno bez diakritiky; 0 = jiný znak.
static LATIN: std::sync::LazyLock<[u8; 192]> = std::sync::LazyLock::new(|| {
    std::array::from_fn(|i| {
        let c = char::from_u32(0xC0 + i as u32).unwrap_or_default();
        let mut low = c.to_lowercase().map(plain);
        match (low.next(), low.next()) {
            (Some(l), None) if l.is_ascii() => l as u8,
            _ => 0,
        }
    })
});

/// Malé písmeno bez diakritiky.
fn plain(c: char) -> char {
    match c {
        'á' | 'ä' | 'à' | 'â' | 'ã' | 'å' | 'ą' | 'ă' => 'a',
        'č' | 'ć' | 'ç' => 'c',
        'ď' | 'đ' => 'd',
        'é' | 'ě' | 'ë' | 'è' | 'ê' | 'ę' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ľ' | 'ĺ' | 'ł' => 'l',
        'ň' | 'ń' | 'ñ' => 'n',
        'ó' | 'ö' | 'ô' | 'ò' | 'õ' | 'ő' => 'o',
        'ř' | 'ŕ' => 'r',
        'š' | 'ś' | 'ş' | 'ș' => 's',
        'ť' | 'ţ' | 'ț' => 't',
        'ú' | 'ů' | 'ü' | 'ù' | 'û' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ž' | 'ź' | 'ż' => 'z',
        c => c,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn folds_diacritics() {
        assert_eq!(super::fold("Žluťoučký KŮŇ"), "zlutoucky kun");
        assert_eq!(super::fold("Łódź Müller"), "lodz muller");
        // každý znak jako při převodu po jednom, i mimo tabulku
        for c in ('\0'..'\u{3000}').chain("İ–„ẞ😀".chars()) {
            let slow: String = c.to_lowercase().map(super::plain).collect();
            assert_eq!(super::fold(&format!("x{c}Y")), format!("x{slow}y"), "{c:?}");
        }
    }
}
