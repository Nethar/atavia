//! Pramen z názvu souboru staženého z webu archivu. Názvy skládají samy weby archivů:
//!
//! - `soa856_sign_l1835_inv_c_8903_1763_1784_n_deber_donin_0063.jpg` (SOA v Litoměřicích)
//! - `zao165_inv_c_9942_sign_pr_viii_18_1860_1904_n_rokytnice_0141.jpg` (ZA v Opavě)
//! - `CZ_215000010_00190_HDLW6HCN_00234_sign-6496.jpg` (SOA v Hradci Králové)
//! - `…/actapublica/matrika/detail/8871?image=216000010-000253-003374-000000-007858-000000-VR-B08346-00690.jp2`
//!   (Acta Publica, MZA v Brně): snímek nejde stáhnout, ale jeho adresa říká číslo knihy a snímku
//!
//! První dva stačí i na založení pramene, z ostatních se pozná jen signatura a číslo snímku.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::archive::{book_contents, join_filled};
use super::scope::SourceScope;
use super::{SourceData, SourceId};
use crate::places::gazetteer::lookup;
use crate::search::fold;
use crate::store::{Store, StoreError};

/// Kolik slov může mít název obce („Vrbno nad Lesy“, „Nové Město na Moravě“).
const MAX_PLACE_WORDS: usize = 5;

/// Co říká název souboru.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageName {
    /// Údaje knihy. Název se nevyplňuje, skládá ho rozhraní z rozsahu.
    pub data: SourceData,
    /// Kniha je rejstřík (index), ne matrika.
    pub index: bool,
    /// Číslo snímku.
    pub image: Option<u32>,
    /// Údajů je dost na založení pramene.
    pub complete: bool,
    /// Pramen, který už v rodokmenu je.
    pub existing: Option<SourceId>,
}

/// Rozebere název souboru. `place` vrátí správně napsanou obec pro název bez diakritiky.
pub fn parse_image_name(
    file_name: &str,
    place: impl Fn(&str) -> Option<String>,
) -> Option<ImageName> {
    let stem = match file_name.rsplit_once('.') {
        Some((stem, ext)) if (2..=4).contains(&ext.len()) => stem,
        _ => file_name,
    };
    // druhé stažení téhož souboru: „… (1)“
    let stem = stem.split(" (").next().unwrap_or(stem).trim();
    parse_brno(stem)
        .or_else(|| parse_hradec(stem))
        .or_else(|| parse_keyed(&stem.to_lowercase(), place))
}

/// Adresa snímku v Acta Publica: `216000010-<fond>-…-<číslo knihy>-…-<snímek * 10>.jp2`.
fn parse_brno(text: &str) -> Option<ImageName> {
    let code = &text[text.find("216000010-000253-")?..];
    let code = code.split(['.', '&', '#', ' ']).next()?;
    let parts: Vec<&str> = code.split('-').collect();
    if parts.len() != 9 {
        return None;
    }
    // „007858“, „10757a“
    let book = parts[4].trim_start_matches('0');
    if !book.starts_with(|c: char| c.is_ascii_digit()) || !book.chars().all(char::is_alphanumeric) {
        return None;
    }
    // snímky se číslují po desítkách (00690 = 69. snímek), jiné číslo pořadí neříká; některé
    // knihy začínají od 00000, proto rozhraní radí číslo porovnat s webem
    let image = number(parts[8]).filter(|n| *n > 0 && n % 10 == 0);
    Some(ImageName {
        data: SourceData {
            repository: "Moravský zemský archiv v Brně".into(),
            call_number: book.to_string(),
            ..Default::default()
        },
        index: false,
        image: image.map(|n| n / 10),
        complete: false,
        existing: None,
    })
}

/// `CZ_<archiv>_<fond>_<kniha>_<snímek>_sign-<signatura>`
fn parse_hradec(stem: &str) -> Option<ImageName> {
    let (head, sign) = stem.rsplit_once("_sign-")?;
    let parts: Vec<&str> = head.split('_').collect();
    if parts.len() < 4 || parts[0] != "CZ" || parts[1] != "215000010" || sign.is_empty() {
        return None;
    }
    Some(ImageName {
        data: SourceData {
            repository: "Státní oblastní archiv v Hradci Králové".into(),
            call_number: sign.replace('_', " "),
            ..Default::default()
        },
        index: false,
        image: parts.get(4).and_then(|n| number(n)),
        complete: false,
        existing: None,
    })
}

/// Názvy s klíči `sign` a `inv_c` v libovolném pořadí, za nimi období, druh, obce a snímek.
fn parse_keyed(stem: &str, place: impl Fn(&str) -> Option<String>) -> Option<ImageName> {
    let mut words: Vec<&str> = stem.split('_').filter(|w| !w.is_empty()).collect();
    let fund = *words.first()?;
    let is_fund = |prefix: &str| {
        fund.strip_prefix(prefix)
            .is_some_and(|n| number(n).is_some())
    };
    let repository = if is_fund("zao") {
        "Zemský archiv v Opavě"
    } else if fund == "soa856" {
        "Státní oblastní archiv v Litoměřicích"
    } else if is_fund("soa") {
        "" // jiný fond: archiv z názvu nejde určit
    } else {
        return None;
    };
    words.remove(0);
    let image = match words.last() {
        Some(w) if w.len() >= 3 => number(w),
        _ => None,
    };
    if image.is_some() {
        words.pop();
    }

    // „1763_1784_n“ nebo „1860_n“: rok, za kterým je (po případném druhém roce) druh knihy
    let period = (0..words.len()).find_map(|i| {
        let from = year(words[i])?;
        let (to, next) = match words.get(i + 1).and_then(|w| year(w)) {
            Some(to) => (to, i + 2),
            None => (from, i + 1),
        };
        book_kind(words.get(next..)?).map(|_| (i, from, to, next))
    });
    let keys = &words[..period.map_or(words.len(), |(i, ..)| i)];
    let (mut sign, mut inventory): (Vec<String>, &str) = (Vec::new(), "");
    let mut i = 0;
    while i < keys.len() {
        match keys[i] {
            "inv" => {
                i += if keys.get(i + 1) == Some(&"c") { 2 } else { 1 };
                inventory = keys.get(i).copied().unwrap_or("");
                i += 1;
            }
            "sign" => {
                i += 1;
                while i < keys.len() && keys[i] != "inv" {
                    sign.push(keys[i].to_uppercase());
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    // opavské signatury „Př VIII 18“ mají v názvu souboru „pr_viii_18“
    if is_fund("zao")
        && let Some(first) = sign.first_mut()
        && first == "PR"
    {
        *first = "Př".into();
    }
    if sign.is_empty() && inventory.is_empty() {
        return None;
    }

    let mut scope = SourceScope::default();
    let mut index = false;
    let mut indexed = String::new();
    if let Some((_, from, to, start)) = period {
        (scope.from, scope.to) = (Some(from), Some(to));
        let mut rest = &words[start..];
        // „n_i_n_valasske_mezirici“: matrika i rejstřík, obce začínají až za všemi druhy
        let mut parts = Vec::new();
        while let Some((used, is_index, kinds)) = book_kind(rest) {
            parts.push((is_index, kinds));
            rest = &rest[used..];
        }
        (index, scope.kinds, indexed) = book_contents(parts);
        scope.places = places(rest, place);
    }
    Some(ImageName {
        data: SourceData {
            repository: repository.into(),
            call_number: sign.join(" "),
            note: join_filled(&[
                if inventory.is_empty() {
                    String::new()
                } else {
                    format!("inv. č. {inventory}")
                },
                indexed,
            ]),
            scope: scope.cleaned(),
            ..Default::default()
        },
        index,
        image,
        complete: period.is_some(),
        existing: None,
    })
}

fn number(s: &str) -> Option<u32> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

fn year(s: &str) -> Option<i32> {
    let n = (s.len() == 4).then(|| number(s)).flatten()? as i32;
    (1500..=2100).contains(&n).then_some(n)
}

/// Druh knihy na začátku slov: „n“, „noz“, u rejstříku „in“, „ioz“ nebo „i_n“. Vrátí, kolik
/// slov zabírá, jestli je to rejstřík, a druhy zápisů.
fn book_kind(words: &[&str]) -> Option<(usize, bool, Vec<String>)> {
    let word = *words.first()?;
    let (used, index, letters) = match word.strip_prefix('i') {
        Some("") => (2, true, *words.get(1)?),
        Some(rest) => (1, true, rest),
        None => (1, false, word),
    };
    let kinds: Option<Vec<String>> = letters
        .chars()
        .map(|c| match c {
            'n' => Some("birth".to_string()),
            'o' => Some("marriage".to_string()),
            'z' => Some("death".to_string()),
            _ => None,
        })
        .collect();
    kinds
        .filter(|k| (1..=3).contains(&k.len()))
        .map(|k| (used, index, k))
}

/// Obce ze slov bez diakritiky a bez oddělení víceslovných názvů: nejdelší známý název
/// má přednost, neznámé slovo je obec samo (jen s velkým písmenem).
fn places(words: &[&str], known: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let longest = words.len().min(i + MAX_PLACE_WORDS);
        let found = (i + 1..=longest)
            .rev()
            .find_map(|end| known(&words[i..end].join(" ")).map(|name| (name, end)));
        let (name, end) = found.unwrap_or_else(|| {
            // „x nad y“, které seznam nezná, zůstane pohromadě
            let joined = matches!(words.get(i + 1), Some(&("nad" | "pod" | "u" | "v" | "na")))
                && i + 2 < words.len();
            let end = if joined { i + 3 } else { i + 1 };
            let name = words[i..end]
                .iter()
                .enumerate()
                .map(|(k, w)| {
                    if joined && k == 1 {
                        w.to_string()
                    } else {
                        capitalized(w)
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");
            (name, end)
        });
        out.push(name);
        i = end;
    }
    out
}

fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Název obce ze seznamu obcí podle tvaru bez diakritiky.
fn gazetteer_name(folded: &str) -> Option<String> {
    lookup(folded, 20)
        .into_iter()
        .find(|h| fold(&h.name) == folded)
        .map(|h| h.name)
}

impl Store {
    /// Pramen a snímek podle názvu souboru z webu archivu. Obce se píšou podle rodokmenu
    /// (místa a prameny), jinak podle přibaleného seznamu obcí.
    pub fn source_from_image_name(&self, file_name: &str) -> Result<Option<ImageName>, StoreError> {
        // většina souborů z archivu není, místa se kvůli nim nečtou
        if parse_image_name(file_name, |_| None).is_none() {
            return Ok(None);
        }
        let mut known: HashMap<String, String> = HashMap::new();
        for name in self.place_town_names()?.into_values().chain(
            self.sources()?
                .into_iter()
                .flat_map(|s| s.data.scope.places),
        ) {
            known.entry(fold(&name)).or_insert(name);
        }
        let mut found = parse_image_name(file_name, |p| {
            known.get(p).cloned().or_else(|| gazetteer_name(p))
        });
        if let Some(f) = &mut found {
            f.existing = self.same_source(&f.data)?;
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LITOMERICE: &str =
        "soa856_sign_l1835_inv_c_8903_1763_1784_n_deber_donin_hrivcice_vrbno_nad_lesy_0063.jpg";
    const OPAVA: &str = "zao165_inv_c_9942_sign_pr_viii_18_1860_1904_n_rokytnice_0141";
    const HRADEC: &str = "CZ_215000010_00190_HDLW6HCN_00234_sign-6496.jpg";

    fn parse(name: &str) -> ImageName {
        parse_image_name(name, gazetteer_name).unwrap()
    }

    #[test]
    fn litomerice() {
        let f = parse(LITOMERICE);
        assert_eq!(f.data.repository, "Státní oblastní archiv v Litoměřicích");
        assert_eq!(f.data.call_number, "L1835");
        assert_eq!(f.data.note, "inv. č. 8903");
        assert_eq!(f.data.scope.kinds, ["birth"]);
        assert_eq!(
            (f.data.scope.from, f.data.scope.to),
            (Some(1763), Some(1784))
        );
        assert_eq!(
            f.data.scope.places,
            ["Deber", "Donín", "Hřivčice", "Vrbno nad Lesy"]
        );
        assert_eq!((f.image, f.complete, f.index), (Some(63), true, false));
    }

    #[test]
    fn opava_keys_in_other_order() {
        let f = parse(OPAVA);
        assert_eq!(f.data.repository, "Zemský archiv v Opavě");
        assert_eq!(f.data.call_number, "Př VIII 18");
        // jiné předpony jsou velkými písmeny, „pr“ jinde než na začátku také
        for (name, sign) in [
            ("vm_iv_3", "VM IV 3"),
            ("o_ii_12", "O II 12"),
            ("n_pr_1", "N PR 1"),
        ] {
            let f = parse(&OPAVA.replace("pr_viii_18", name));
            assert_eq!(f.data.call_number, sign);
        }
        assert_eq!(f.data.note, "inv. č. 9942");
        assert_eq!(
            (f.data.scope.from, f.data.scope.to),
            (Some(1860), Some(1904))
        );
        assert_eq!(f.data.scope.places, ["Rokytnice"]);
        assert_eq!((f.image, f.complete), (Some(141), true));
    }

    #[test]
    fn hradec_has_only_signature_and_image() {
        let f = parse(HRADEC);
        assert_eq!(f.data.call_number, "6496");
        assert_eq!((f.image, f.complete), (Some(234), false));
        assert!(f.data.scope.is_empty());
        // soubor celé knihy bez čísla snímku
        assert_eq!(
            parse("CZ_215000010_00190_M2GBEAHE_sign-3095.jpg").image,
            None
        );
    }

    #[test]
    fn brno_address_of_image() {
        let url = "https://www.mza.cz/actapublica/matrika/detail/8871?image=216000010-000253-003374-000000-007858-000000-VR-B08346-00690.jp2";
        for text in [url.to_string(), format!("{url}&lang=cs"), format!("{url}#")] {
            let f = parse(&text);
            assert_eq!(f.data.repository, "Moravský zemský archiv v Brně");
            assert_eq!(f.data.call_number, "7858");
            assert_eq!((f.image, f.complete), (Some(69), false));
        }
        let f = parse(&url.replace("007858", "10757a").replace("00690", "00695"));
        assert_eq!((f.data.call_number.as_str(), f.image), ("10757a", None));
        for bad in [
            "…/detail/8871",
            "216000010-000253-003374-000000-000000-000000-VR-B-00690",
        ] {
            assert_eq!(parse_image_name(bad, |_| None), None);
        }
        let mut store = Store::in_memory().unwrap();
        let id = store
            .create_source(&SourceData {
                title: "Kniha".into(),
                repository: "MZA Brno".into(),
                call_number: "7858".into(),
                ..Default::default()
            })
            .unwrap();
        let found = store.source_from_image_name(url).unwrap().unwrap();
        assert_eq!(found.existing, Some(id));
    }

    #[test]
    fn kinds_indexes_and_odd_names() {
        let kinds = |k: &str| {
            let f = parse(&OPAVA.replace("_n_", &format!("_{k}_")));
            (f.index, f.data.scope.kinds)
        };
        assert_eq!(kinds("noz").1, ["birth", "marriage", "death"]);
        assert_eq!(kinds("n_o_z").1, ["birth", "marriage", "death"]);
        for (k, kind) in [("in", "birth"), ("io", "marriage"), ("iz", "death")] {
            assert_eq!(kinds(k), (true, vec![kind.to_string()]));
        }
        // signatura, která vypadá jako rok, a kniha z jediného roku
        let f = parse("zao165_sign_1784_1784_1830_n_rokytnice_0001.jpg");
        assert_eq!(f.data.call_number, "1784");
        assert_eq!(
            (f.data.scope.from, f.data.scope.to),
            (Some(1784), Some(1830))
        );
        let f = parse("zao165_sign_a_1_1860_z_rokytnice_0001 (1).jpg");
        assert_eq!(
            (f.data.scope.from, f.data.scope.to),
            (Some(1860), Some(1860))
        );
        assert_eq!(f.image, Some(1));
        // neznámé obce
        let f = parse("zao165_sign_a_1860_1870_n_xqa_nad_xqb_xqc_0001.jpg");
        assert_eq!(f.data.scope.places, ["Xqa nad Xqb", "Xqc"]);
    }

    #[test]
    fn other_files_say_nothing() {
        for name in [
            "",
            "IMG_0063.jpg",
            "Snímek obrazovky 2026-12-22.png",
            "soa.jpg",
            "soa856.jpg",
            "narozeni_1860_n_rokytnice_0141.jpg",
            "sign_l1835_1763_1784_n.jpg",
            "CZ_999_00190_X_00234_sign-6496.jpg",
        ] {
            assert_eq!(parse_image_name(name, gazetteer_name), None, "{name}");
        }
    }

    #[test]
    fn register_with_index_and_more_kinds() {
        let book = |k: &str| {
            let f = parse(&format!(
                "zao165_inv_c_1_sign_vm_iv_3_1881_1905_{k}_valasske_mezirici_0012.jpg"
            ));
            assert_eq!(f.data.scope.places, ["Valašské Meziříčí"], "{k}");
            assert_eq!(
                (f.data.scope.from, f.data.scope.to),
                (Some(1881), Some(1905))
            );
            (f.index, f.data.scope.kinds.join(" "), f.data.note)
        };
        let n = |index, kinds: &str, note: &str| (index, kinds.to_string(), note.to_string());
        let births = n(false, "birth", "inv. č. 1, obsahuje rejstřík narozených");
        for k in ["n_i_n", "i_n_n", "n_in"] {
            assert_eq!(book(k), births, "{k}");
        }
        assert_eq!(book("n_o"), n(false, "birth marriage", "inv. č. 1"));
        assert_eq!(
            book("n_o_z_i_n_i_z"),
            n(
                false,
                "birth marriage death",
                "inv. č. 1, obsahuje rejstřík narozených a zemřelých"
            )
        );
        assert_eq!(
            book("z_i_n_i_o_i_z"),
            n(
                false,
                "death",
                "inv. č. 1, obsahuje rejstřík narozených, oddaných a zemřelých"
            )
        );
        // jen rejstřík
        assert_eq!(book("i_o"), n(true, "marriage", "inv. č. 1"));
        assert_eq!(book("i_n_i_o"), n(true, "birth marriage", "inv. č. 1"));
    }

    /// Pramen založený z názvu souboru najde i zkopírovaná stránka a naopak, ať je signatura
    /// zapsaná jakkoli.
    #[test]
    fn same_book_from_file_name_and_from_page() {
        let page = "ArchivZA v Opavě\nInventární číslo9942\nSignaturaPř VIII 18\n\
Popis obsahuN • 1860-1904\nMísto uloženíZemský archiv v Opavě, pobočka Olomouc";
        for sign in ["PR VIII 18", "Př VIII 18", "př. viii/18", "PřVIII18"] {
            let mut store = Store::in_memory().unwrap();
            let id = store
                .create_source(&SourceData {
                    title: "Kniha".into(),
                    repository: "Zemský archiv v Opavě".into(),
                    call_number: sign.into(),
                    ..Default::default()
                })
                .unwrap();
            let by_name = store.source_from_image_name(OPAVA).unwrap().unwrap();
            let by_page = store.archive_record(page).unwrap().unwrap();
            assert_eq!(by_name.existing, Some(id), "{sign}");
            assert_eq!(by_page.existing, Some(id), "{sign}");
        }
    }

    #[test]
    fn finds_source_and_spells_places_as_in_tree() {
        let mut store = Store::in_memory().unwrap();
        let book = |repository: &str, call: &str, note: &str, places: &[&str]| SourceData {
            title: "Kniha".into(),
            repository: repository.into(),
            call_number: call.into(),
            note: note.into(),
            scope: SourceScope {
                places: places.iter().map(|p| p.to_string()).collect(),
                ..Default::default()
            },
            ..Default::default()
        };
        let find = |s: &Store, n: &str| s.source_from_image_name(n).unwrap().unwrap();
        assert_eq!(find(&store, OPAVA).existing, None);
        let opava = store
            .create_source(&book(
                "Zemský archiv v Opavě, pobočka Olomouc",
                "Př VIII 18",
                "",
                &["Děbeř"],
            ))
            .unwrap();
        let hradec = store
            .create_source(&book("SOA v Hradci Králové", "6496 (poř. č. 12)", "", &[]))
            .unwrap();
        assert_eq!(find(&store, OPAVA).existing, Some(opava));
        assert_eq!(find(&store, HRADEC).existing, Some(hradec));
        let found = find(&store, LITOMERICE);
        assert_eq!(found.existing, None);
        assert_eq!(found.data.scope.places[0], "Děbeř");
        // signatura psaná s lomítkem; pramen jen s inventárním číslem
        let l = store
            .create_source(&book("SOA Litoměřice", "L 183/5", "", &[]))
            .unwrap();
        assert_eq!(find(&store, LITOMERICE).existing, Some(l));
        store.delete_source(l).unwrap();
        let l = store
            .create_source(&book("SOA Litoměřice", "", "inv. č. 8903", &[]))
            .unwrap();
        assert_eq!(find(&store, LITOMERICE).existing, Some(l));
        assert_eq!(store.source_from_image_name("foto.jpg").unwrap(), None);
    }
}
