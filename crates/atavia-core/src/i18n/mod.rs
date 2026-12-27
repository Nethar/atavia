//! Překlady textů, které vytváří jádro: hlášky, kroky historie, souhrny, PDF, export.
//!
//! Zdrojem je čeština (`cs.rs`); ostatní jazyky (`sk.rs`, `en.rs` …) mají stejné
//! klíče. Chybějící text by se vzal z češtiny, úplnost hlídá test `all_texts_are_translated`.
//! Jazyk nastavuje rozhraní příkazem `set_language` při spuštění a po každé změně.
//!
//! Text je šablona s parametry v `{složených}` závorkách:
//!
//! ```ignore
//! tr!("check.max_age", max = 110)            // „Osoba by se dožila víc než {max} let.“
//! trn!("summary.months", 3)                  // množné číslo podle jazyka, {n} = 3
//! trs!("check.parent_born_after", sex, who = "Otec")  // tvar podle pohlaví
//! ```
//!
//! Množné číslo: klíče `klíč#one`, `klíč#few`, `klíč#many`, `klíč#other` (které
//! tvary jazyk má, určuje [`plural_category`]); chybí-li tvar, použije se `klíč#other`
//! a pak `klíč`. Rod: klíče `klíč@m`, `klíč@f`, `klíč@u` (neznámé pohlaví), jinak `klíč`.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::model::Sex;

mod cs;
mod de;
mod en;
mod fr;
mod pl;
mod pt;
mod sk;

/// Jazyk programu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    Cs,
    Sk,
    En,
    De,
    Pl,
    Fr,
    Pt,
}

impl Lang {
    pub const ALL: [Lang; 7] = [
        Lang::Cs,
        Lang::Sk,
        Lang::En,
        Lang::De,
        Lang::Pl,
        Lang::Fr,
        Lang::Pt,
    ];

    /// Jazyk podle kódu („cs“, „en“ …); neznámý kód je čeština.
    pub fn from_code(code: &str) -> Lang {
        match code.get(..2).unwrap_or("").to_ascii_lowercase().as_str() {
            "sk" => Lang::Sk,
            "en" => Lang::En,
            "de" => Lang::De,
            "pl" => Lang::Pl,
            "fr" => Lang::Fr,
            "pt" => Lang::Pt,
            _ => Lang::Cs,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Cs => "cs",
            Lang::Sk => "sk",
            Lang::En => "en",
            Lang::De => "de",
            Lang::Pl => "pl",
            Lang::Fr => "fr",
            Lang::Pt => "pt",
        }
    }

    fn texts(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Lang::Cs => cs::TEXTS,
            Lang::Sk => sk::TEXTS,
            Lang::En => en::TEXTS,
            Lang::De => de::TEXTS,
            Lang::Pl => pl::TEXTS,
            Lang::Fr => fr::TEXTS,
            Lang::Pt => pt::TEXTS,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// Nastaví jazyk textů jádra pro celý program.
pub fn set_language(lang: Lang) {
    let i = Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0);
    CURRENT.store(i as u8, Ordering::Relaxed);
}

/// Aktuální jazyk textů jádra.
pub fn language() -> Lang {
    Lang::ALL[CURRENT.load(Ordering::Relaxed) as usize % Lang::ALL.len()]
}

fn table(lang: Lang) -> &'static HashMap<&'static str, &'static str> {
    static TABLES: OnceLock<Vec<HashMap<&'static str, &'static str>>> = OnceLock::new();
    let tables = TABLES.get_or_init(|| {
        Lang::ALL
            .iter()
            .map(|l| l.texts().iter().copied().collect())
            .collect()
    });
    &tables[Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0)]
}

/// Text klíče v jazyce `lang`, jinak česky; neznámý klíč vrátí sám sebe.
pub fn lookup_in(lang: Lang, keys: &[&str]) -> &'static str {
    for l in [lang, Lang::Cs] {
        let t = table(l);
        if let Some(s) = keys.iter().find_map(|k| t.get(k)) {
            return s;
        }
    }
    // klíč, který chybí i v češtině, je chyba v programu; test `keys_exist` ho najde
    keys.last()
        .map(|k| Box::leak(k.to_string().into_boxed_str()) as &'static str)
        .unwrap_or("")
}

/// Kategorie množného čísla čísla `n` v jazyce (pravidla CLDR, zjednodušená na celá čísla).
pub fn plural_category(lang: Lang, n: i64) -> &'static str {
    let n = n.unsigned_abs();
    match lang {
        Lang::Cs | Lang::Sk => match n {
            1 => "one",
            2..=4 => "few",
            _ => "many",
        },
        Lang::Pl => {
            if n == 1 {
                "one"
            } else if (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100)) {
                "few"
            } else {
                "many"
            }
        }
        Lang::Fr | Lang::Pt => {
            if n <= 1 {
                "one"
            } else {
                "other"
            }
        }
        Lang::En | Lang::De => {
            if n == 1 {
                "one"
            } else {
                "other"
            }
        }
    }
}

fn sex_suffix(sex: Option<Sex>) -> &'static str {
    match sex {
        Some(Sex::Male) => "m",
        Some(Sex::Female) => "f",
        _ => "u",
    }
}

/// Text klíče v aktuálním jazyce.
pub fn text(key: &str) -> &'static str {
    lookup_in(language(), &[key])
}

/// Text klíče sestaveného za běhu (např. `event.{druh}`), `None`, když klíč není.
pub fn text_opt(key: &str) -> Option<&'static str> {
    [language(), Lang::Cs]
        .into_iter()
        .find_map(|l| table(l).get(key).copied())
}

/// Text jen v aktuálním jazyce, bez náhrady češtinou (např. lidové názvy výročí).
pub fn text_own(key: &str) -> Option<&'static str> {
    table(language()).get(key).copied()
}

/// Položka číslované řady (`month.1` … `month.12`, `weekday.1` …).
pub fn indexed(prefix: &str, i: usize) -> String {
    text_opt(&format!("{prefix}.{i}"))
        .unwrap_or_default()
        .to_string()
}

/// Název události nebo údaje (`birth` → „Narození“); neznámý druh vrátí beze změny.
pub fn event_label(kind: &str) -> String {
    text_opt(&format!("event.{kind}")).map_or_else(|| kind.to_string(), str::to_string)
}

/// Výčet „a, b a c“ podle jazyka.
pub fn join_and(mut parts: Vec<String>) -> String {
    let Some(last) = parts.pop() else {
        return String::new();
    };
    if parts.is_empty() {
        last
    } else {
        crate::tr!("common.list_and", list = parts.join(", "), last = last)
    }
}

/// Tvar textu pro číslo `n` (množné číslo).
pub fn text_n(key: &str, n: i64) -> &'static str {
    let lang = language();
    lookup_text_n(lang, key, plural_category(lang, n))
}

fn lookup_text_n(lang: Lang, key: &str, cat: &str) -> &'static str {
    let exact = format!("{key}#{cat}");
    let other = format!("{key}#other");
    let many = format!("{key}#many");
    for l in [lang, Lang::Cs] {
        let keys: [&str; 4] = [&exact, &other, &many, key];
        let t = table(l);
        if let Some(s) = keys.iter().find_map(|k| t.get(k)) {
            return s;
        }
    }
    lookup_in(lang, &[key])
}

/// Tvar textu podle pohlaví.
pub fn text_sex(key: &str, sex: Option<Sex>) -> &'static str {
    let k = format!("{key}@{}", sex_suffix(sex));
    let lang = language();
    for l in [lang, Lang::Cs] {
        let t = table(l);
        if let Some(s) = t.get(k.as_str()).or_else(|| t.get(key)) {
            return s;
        }
    }
    lookup_in(lang, &[key])
}

/// Anglická řadová číslovka: 1st, 2nd, 3rd, 4th, 11th, 21st …
fn english_ordinal(n: i64) -> String {
    let suffix = match (n.unsigned_abs() % 10, n.unsigned_abs() % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// Dosadí parametry do šablony: `{jméno}` → hodnota; `{nth}` je anglická řadová
/// číslovka z parametru `n`.
pub fn fill(template: &str, args: &[(&str, &dyn Display)]) -> String {
    if args.is_empty() || !template.contains('{') {
        return template.to_string();
    }
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('}') {
            Some(end) => {
                let name = &after[..end];
                match args.iter().find(|(n, _)| *n == name) {
                    Some((_, v)) => out.push_str(&v.to_string()),
                    // {nth} = anglická řadová číslovka z {n}: 1st, 2nd, 3rd, 21st …
                    None if name == "nth"
                        && let Some(n) = args
                            .iter()
                            .find(|(k, _)| *k == "n")
                            .and_then(|(_, v)| v.to_string().parse::<i64>().ok()) =>
                    {
                        out.push_str(&english_ordinal(n))
                    }
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Text v aktuálním jazyce s parametry: `tr!("klíč", jmeno = hodnota, …)`.
#[macro_export]
macro_rules! tr {
    ($key:literal $(, $name:ident = $val:expr)* $(,)?) => {
        $crate::i18n::fill(
            $crate::i18n::text($key),
            &[$((stringify!($name), &$val as &dyn ::std::fmt::Display)),*],
        )
    };
}

/// Text s množným číslem podle `n` (dosadí se i jako `{n}`): `trn!("klíč", n, …)`.
#[macro_export]
macro_rules! trn {
    ($key:literal, $n:expr $(, $name:ident = $val:expr)* $(,)?) => {{
        let n: i64 = ($n) as i64;
        $crate::i18n::fill(
            $crate::i18n::text_n($key, n),
            &[("n", &n as &dyn ::std::fmt::Display) $(, (stringify!($name), &$val as &dyn ::std::fmt::Display))*],
        )
    }};
}

/// Text ve tvaru podle pohlaví (`Option<Sex>`): `trs!("klíč", sex, …)`.
#[macro_export]
macro_rules! trs {
    ($key:literal, $sex:expr $(, $name:ident = $val:expr)* $(,)?) => {
        $crate::i18n::fill(
            $crate::i18n::text_sex($key, $sex),
            &[$((stringify!($name), &$val as &dyn ::std::fmt::Display)),*],
        )
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_english_ordinal() {
        for (n, want) in [
            (1, "1st"),
            (2, "2nd"),
            (3, "3rd"),
            (4, "4th"),
            (11, "11th"),
            (12, "12th"),
            (13, "13th"),
            (21, "21st"),
            (102, "102nd"),
        ] {
            assert_eq!(fill("{nth}", &[("n", &n)]), want);
        }
    }

    #[test]
    fn fill_replaces_known_params() {
        assert_eq!(
            fill("Rok {rok} je za mezí {x}.", &[("rok", &1890)]),
            "Rok 1890 je za mezí {x}."
        );
        assert_eq!(fill("bez parametrů", &[]), "bez parametrů");
        assert_eq!(
            fill("nedokončená {závorka", &[("závorka", &1)]),
            "nedokončená {závorka"
        );
    }

    #[test]
    fn plural_rules() {
        let cs: Vec<_> = [0, 1, 2, 4, 5, 22]
            .iter()
            .map(|n| plural_category(Lang::Cs, *n))
            .collect();
        assert_eq!(cs, ["many", "one", "few", "few", "many", "many"]);
        let pl: Vec<_> = [1, 2, 5, 12, 22, 25]
            .iter()
            .map(|n| plural_category(Lang::Pl, *n))
            .collect();
        assert_eq!(pl, ["one", "few", "many", "many", "few", "many"]);
        assert_eq!(plural_category(Lang::En, 0), "other");
        assert_eq!(plural_category(Lang::Fr, 0), "one");
    }

    #[test]
    fn missing_translation_falls_back_to_czech() {
        // první klíč, který některému jazyku chybí (katalogy se plní postupně)
        let missing = Lang::ALL.iter().find_map(|&l| {
            let t = table(l);
            cs::TEXTS
                .iter()
                .find(|(k, _)| !k.starts_with("wedding.") && !t.contains_key(k))
                .map(|&(k, v)| (l, k, v))
        });
        if let Some((lang, key, czech)) = missing {
            assert_eq!(lookup_in(lang, &[key]), czech);
        }
    }

    /// Vytáhne z textu šablony názvy parametrů.
    fn params(s: &str) -> Vec<&str> {
        let mut out: Vec<&str> = s
            .split('{')
            .skip(1)
            .filter_map(|p| p.split_once('}').map(|(n, _)| n))
            .collect();
        out.sort();
        out.dedup();
        out
    }

    fn base(key: &str) -> &str {
        key.split(['#', '@']).next().unwrap_or(key)
    }

    #[test]
    fn translations_match_czech() {
        let cs_keys: HashMap<&str, &str> = cs::TEXTS.iter().copied().collect();
        assert_eq!(cs_keys.len(), cs::TEXTS.len(), "klíč je v cs.rs dvakrát");
        let bases: std::collections::HashSet<&str> =
            cs::TEXTS.iter().map(|(k, _)| base(k)).collect();
        for lang in Lang::ALL {
            let t: HashMap<&str, &str> = lang.texts().iter().copied().collect();
            assert_eq!(
                t.len(),
                lang.texts().len(),
                "klíč je v {}.rs dvakrát",
                lang.code()
            );
            for (key, value) in lang.texts() {
                assert!(
                    bases.contains(base(key)),
                    "{}.rs: klíč {key} v češtině není",
                    lang.code()
                );
                // parametry překladu musí být podmnožinou parametrů některého českého tvaru
                let allowed: Vec<&str> = cs::TEXTS
                    .iter()
                    .filter(|(k, _)| base(k) == base(key))
                    .flat_map(|(_, v)| params(v))
                    .chain(["n", "nth"])
                    .collect();
                for p in params(value) {
                    assert!(
                        allowed.contains(&p),
                        "{}.rs: {key} má neznámý parametr {{{p}}}",
                        lang.code()
                    );
                }
            }
        }
    }

    /// Chybějící klíč by se tiše vzal z češtiny, takže se tu hlídá, aby žádný jazyk nic
    /// nevynechal. Texty rozhraní hlídá `.github/scripts/translations.mjs --strict`.
    #[test]
    fn all_texts_are_translated() {
        let mut missing = Vec::new();
        for lang in Lang::ALL {
            let keys: std::collections::HashSet<&str> =
                lang.texts().iter().map(|(k, _)| *k).collect();
            let bases: std::collections::HashSet<&str> = keys.iter().map(|k| base(k)).collect();
            for (key, _) in cs::TEXTS {
                // lidové názvy výročí má každý jazyk jen ty, které jeho tradice zná
                if key.starts_with("wedding.") {
                    continue;
                }
                // tvary podle pohlaví: buď stejný tvar, nebo základní klíč bez tvaru
                // (ten může jazyk nahradit všemi třemi tvary);
                // množné číslo má každý jazyk vlastní, stačí některý tvar
                let ok = if key.contains('@') {
                    keys.contains(key) || keys.contains(base(key))
                } else {
                    bases.contains(base(key))
                };
                if !ok {
                    missing.push(format!("{}.rs: {key}", lang.code()));
                }
            }
        }
        assert!(
            missing.is_empty(),
            "chybí překlady:\n{}",
            missing.join("\n")
        );
    }

    /// Každý klíč použitý v kódu (`tr!("…")`, `trn!`, `trs!`) je v češtině.
    #[test]
    fn error_messages_fill_fields() {
        let e = crate::store::StoreError::TooNew(99).to_string();
        assert!(e.contains("(99)"), "{e}");
        let e = crate::legacy::LegacyError::Xml("xyz".into()).to_string();
        assert!(e.contains("xyz"), "{e}");
    }

    /// Druhy událostí, které zná rozhraní, mají název i v jádru (životopis, web, PDF, video);
    /// jinak by se tam ukázal jejich anglický kód.
    #[test]
    fn event_names_match_interface() {
        let file =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/lib/i18n/cs.ts");
        let Ok(src) = std::fs::read_to_string(file) else {
            return; // jádro samotné, bez rozhraní
        };
        let events = src.split("\n    events: {").nth(1).unwrap();
        let events = events.split("\n    }").next().unwrap();
        let kinds: Vec<&str> = events
            .lines()
            .filter_map(|l| l.trim().split_once(": \"").map(|(k, _)| k))
            .collect();
        assert!(kinds.len() > 30, "{kinds:?}");
        let known: std::collections::HashSet<&str> = cs::TEXTS.iter().map(|(k, _)| *k).collect();
        let missing: Vec<_> = kinds
            .iter()
            .filter(|k| !known.contains(format!("event.{k}").as_str()))
            .collect();
        assert!(missing.is_empty(), "chybí {missing:?}");
    }

    #[test]
    fn keys_exist() {
        let bases: std::collections::HashSet<&str> =
            cs::TEXTS.iter().map(|(k, _)| base(k)).collect();
        let mut missing = Vec::new();
        let crate_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        // i příkazy okna programu (Tauri) berou texty z jádra
        let tauri = crate_dir.join("../../app/src-tauri/src");
        let mut stack = vec![crate_dir.join("src")];
        if tauri.is_dir() {
            stack.push(tauri);
        }
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().is_none_or(|e| e != "rs") || path.ends_with("i18n/mod.rs") {
                    continue;
                }
                let src = std::fs::read_to_string(&path).unwrap();
                for mac in [
                    "tr!(\"",
                    "trn!(\"",
                    "trs!(\"",
                    "i18n::text(\"",
                    "l10n(\"",
                    "l10n_sex(\"",
                ] {
                    let mut parts = src.split(mac);
                    let mut before = parts.next().unwrap_or("");
                    for part in parts {
                        // „include_str!(“ apod. není makro překladu
                        let ident = before
                            .chars()
                            .last()
                            .is_some_and(|c| c.is_alphanumeric() || c == '_');
                        let key = part.split('"').next().unwrap_or("");
                        if !ident && !bases.contains(key) {
                            missing.push(format!("{}: {key}", path.display()));
                        }
                        before = part;
                    }
                }
            }
        }
        assert!(
            missing.is_empty(),
            "klíče chybí v i18n/cs.rs:\n{}",
            missing.join("\n")
        );
    }
}
