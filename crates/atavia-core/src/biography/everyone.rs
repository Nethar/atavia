//! Abecední kniha rodu: všechny osoby rodokmenu podle příjmení a jména pod písmeny abecedy.

use crate::calendar::collate_key;
use crate::i18n::Lang;
use crate::model::PersonId;
use crate::store::{Store, StoreError};

/// Písmeno abecedy (nadpis) a osoby pod ním.
type Letter = (String, Vec<PersonId>);

/// Klíč pro řazení podle abecedy jazyka knihy.
fn key(text: &str, lang: Lang) -> String {
    match lang {
        Lang::Cs | Lang::Sk => collate_key(text),
        // písmena s diakritikou mají v polštině vlastní místo za základním
        Lang::Pl => text
            .to_lowercase()
            .chars()
            .flat_map(|c| {
                let (base, extra) = match c {
                    'ą' => ('a', Some('\u{7f}')),
                    'ć' => ('c', Some('\u{7f}')),
                    'ę' => ('e', Some('\u{7f}')),
                    'ł' => ('l', Some('\u{7f}')),
                    'ń' => ('n', Some('\u{7f}')),
                    'ó' => ('o', Some('\u{7f}')),
                    'ś' => ('s', Some('\u{7f}')),
                    'ź' => ('z', Some('\u{7f}')),
                    'ż' => ('z', Some('\u{80}')),
                    c => (c, None),
                };
                std::iter::once(base).chain(extra)
            })
            .collect(),
        _ => crate::search::fold(text),
    }
}

/// Písmeno, pod kterým příjmení s klíčem `key` v knize je („Dvořák“ D, „Říha“ Ř, „Chalupa“ Ch).
fn letter(key: &str, lang: Lang) -> String {
    let mut chars = key.chars();
    let Some(first) = chars.next() else {
        return tr!("bio.no_surname");
    };
    if !first.is_alphabetic() {
        return "#".into();
    }
    let polish = lang == Lang::Pl;
    let own = match (first, chars.next()) {
        ('h', Some('\u{7f}')) => "Ch",
        ('c', Some('\u{7f}')) if !polish => "Č",
        ('r', Some('\u{7f}')) => "Ř",
        ('s', Some('\u{7f}')) if !polish => "Š",
        ('z', Some('\u{7f}')) if !polish => "Ž",
        ('a', Some('\u{7f}')) => "Ą",
        ('c', Some('\u{7f}')) => "Ć",
        ('e', Some('\u{7f}')) => "Ę",
        ('l', Some('\u{7f}')) => "Ł",
        ('n', Some('\u{7f}')) => "Ń",
        ('o', Some('\u{7f}')) => "Ó",
        ('s', Some('\u{7f}')) => "Ś",
        ('z', Some('\u{7f}')) => "Ź",
        ('z', Some('\u{80}')) => "Ż",
        _ => return first.to_uppercase().collect(),
    };
    own.into()
}

impl Store {
    /// Všechny osoby pod písmeny; příjmení podle volby Jména žen. Kdo příjmení nemá, je na konci.
    pub(super) fn book_everyone(&self, birth_surnames: bool) -> Result<Vec<Letter>, StoreError> {
        let lang = crate::i18n::language();
        let mut people: Vec<_> = self
            .person_summaries()?
            .into_iter()
            .map(|p| {
                let surname =
                    crate::names::pick(birth_surnames, p.surname.trim(), p.birth_surname.trim());
                (
                    surname.is_empty(),
                    key(surname, lang),
                    key(p.given.trim(), lang),
                    p.birth_sort.unwrap_or(i64::MAX),
                    p.id,
                )
            })
            .collect();
        people.sort();
        let mut out: Vec<Letter> = Vec::new();
        for (_, surname, _, _, id) in people {
            let letter = letter(&surname, lang);
            match out.last_mut() {
                Some((last, ids)) if *last == letter => ids.push(id),
                _ => out.push((letter, vec![id])),
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_follow_the_language() {
        let of = |name: &str, lang| letter(&key(name, lang), lang);
        for (name, cs, pl, en) in [
            ("Dvořák", "D", "D", "D"),
            ("Chalupa", "Ch", "C", "C"),
            ("Čermák", "Č", "Č", "C"),
            ("Říha", "Ř", "Ř", "R"),
            ("Šimek", "Š", "Š", "S"),
            ("Žák", "Ž", "Ž", "Z"),
            ("Ďurica", "D", "Ď", "D"),
            ("Úlehla", "U", "Ú", "U"),
            ("Łukasik", "Ł", "Ł", "L"),
            ("Żak", "Ż", "Ż", "Z"),
            ("de Witt", "D", "D", "D"),
            ("(neznámý)", "#", "#", "#"),
        ] {
            assert_eq!(of(name, Lang::Cs), cs, "{name}");
            assert_eq!(of(name, Lang::Pl), pl, "{name}");
            assert_eq!(of(name, Lang::En), en, "{name}");
        }
        assert_eq!(of("", Lang::Cs), "(bez příjmení)");
    }
}
