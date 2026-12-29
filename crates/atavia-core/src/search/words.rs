//! Hledaná slova. Celé datum („16. 8. 1898“ i „16.8.1898“) je jedno slovo a najde se
//! v obou zápisech.
//!
//! Číslo se najde jen celé: „Sytová 2“ není v „Sytová 26“ ani „Sytová 12“, ale je
//! v „Sytová čp. 2“ i „Sytová 2/15“. Stejné pravidlo má okno (`app/src/lib/wordMatch.ts`).

use super::{fold, fold_into};

#[derive(Clone)]
pub(super) struct Word {
    /// Zápisy, ve kterých se slovo hledá (u data s mezerami i bez nich).
    forms: Vec<String>,
    /// Jak bylo slovo napsané (datum s mezerami má víc částí).
    typed: Vec<String>,
    /// Krátké číslo vedle slova („Sytová 2“) je číslo domu, ne den nebo měsíc v datu.
    not_in_dates: bool,
}

fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}

/// Kde je napsaná část v textu (obojí bez diakritiky). Delší řada číslic (telefon) se hledá
/// i po částech, v datu (`in_date`) stačí začátek letopočtu: „187“ najde roky 1870–1879.
fn find_part<'a>(text: &'a str, part: &'a str, in_date: bool) -> impl Iterator<Item = usize> + 'a {
    let short = |digits: usize| (1..=4).contains(&digits);
    let whole_start = short(part.chars().take_while(|c| is_digit(*c)).count());
    let last = part.chars().rev().take_while(|c| is_digit(*c)).count();
    let decade = in_date && last == 3 && part.len() == 3;
    // číslo přilepené k písmenům je označení („I12“) a hledá se po částech jako písmena
    let code = part[..part.len() - last].ends_with(char::is_alphabetic);
    let whole_end = short(last) && !code && !is_date(part);
    text.match_indices(part)
        .map(|(at, _)| at)
        .filter(move |&at| {
            let after = &text[at + part.len()..];
            let more = after.chars().take_while(|c| is_digit(*c)).count();
            !(whole_start && text[..at].ends_with(is_digit))
                && (!whole_end || more == 0 || decade && more == 1)
        })
}

impl Word {
    fn plain(text: &str) -> Self {
        Word {
            forms: vec![text.to_string()],
            typed: vec![text.to_string()],
            not_in_dates: false,
        }
    }

    /// Kde slovo v textu je; text už musí být bez diakritiky.
    pub(super) fn positions<'a>(
        &'a self,
        text: &'a str,
        in_date: bool,
    ) -> impl Iterator<Item = usize> + 'a {
        self.forms
            .iter()
            .filter(move |_| !(in_date && self.not_in_dates))
            .flat_map(move |form| find_part(text, form, in_date))
    }
}

/// Nejvýš 32 různých slov; pozice slova je jeho bit v masce.
#[derive(Clone)]
pub(super) struct Words(pub(super) Vec<Word>);

impl Words {
    pub(super) fn parse(query: &str) -> Self {
        let query = fold(query);
        let parts: Vec<&str> = query.split_whitespace().collect();
        let mut words: Vec<Word> = Vec::new();
        let mut i = 0;
        while i < parts.len() {
            let from = i;
            // „16. 8. 1898“: číslo s tečkou, za kterým pokračuje další číslo
            while is_day(parts[i])
                && parts
                    .get(i + 1)
                    .is_some_and(|p| p.starts_with(|c: char| c.is_ascii_digit()))
            {
                i += 1;
            }
            i += 1;
            let compact = parts[from..i].concat();
            let word = if is_date(&compact) {
                Word {
                    forms: vec![compact.replace('.', ". ").trim_end().to_string(), compact],
                    typed: parts[from..i].iter().map(|p| p.to_string()).collect(),
                    not_in_dates: false,
                }
            } else {
                Word {
                    typed: parts[from..i].iter().map(|p| p.to_string()).collect(),
                    ..Word::plain(&parts[from..i].join(" "))
                }
            };
            if words.len() < 32 && !words.iter().any(|w| w.forms == word.forms) {
                words.push(word);
            }
        }
        if query.contains(char::is_alphabetic) {
            for w in &mut words {
                w.not_in_dates = w.forms[0].len() <= 2 && w.forms[0].chars().all(is_digit);
            }
        }
        Words(words)
    }

    /// Všechna slova.
    pub(super) fn all(&self) -> u32 {
        u32::MAX.checked_shr(32 - self.0.len() as u32).unwrap_or(0)
    }

    /// Slova, která jsou v textu (`in_date`: text je datum). Text bez diakritiky zůstane v `buf`.
    pub(super) fn mask(&self, buf: &mut String, text: &str, in_date: bool) -> u32 {
        fold_into(text, buf);
        bits(
            self.0
                .iter()
                .map(|w| w.positions(buf, in_date).next().is_some()),
        )
    }

    /// Slova, která v textu najde i seznam osob v okně: ten hledá každou napsanou část zvlášť.
    pub(super) fn typed_mask(&self, buf: &mut String, text: &str, in_date: bool) -> u32 {
        fold_into(text, buf);
        bits(self.0.iter().map(|w| {
            !(in_date && w.not_in_dates)
                && w.typed
                    .iter()
                    .all(|t| find_part(buf, t, in_date).next().is_some())
        }))
    }
}

fn bits(found: impl Iterator<Item = bool>) -> u32 {
    found
        .enumerate()
        .fold(0, |mask, (i, f)| mask | u32::from(f) << i)
}

/// Den nebo měsíc s tečkou: „16.“, i začátek „16.8.“
fn is_day(part: &str) -> bool {
    part.ends_with('.') && is_date(part.trim_end_matches('.'))
        || part
            .strip_suffix('.')
            .is_some_and(|n| (1..=2).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Datum bez mezer: čísla oddělená tečkami („16.8.1898“, „8.1898“).
fn is_date(text: &str) -> bool {
    text.contains('.')
        && text
            .split('.')
            .all(|n| (1..=4).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::Words;

    fn finds(query: &str, text: &str) -> bool {
        let words = Words::parse(query);
        words.mask(&mut String::new(), text, false) == words.all()
    }

    #[test]
    fn numbers_match_only_whole() {
        for text in [
            "Sytová 2",
            "Sytová čp. 2",
            "Sytová č.p.2",
            "Sytová 2/15",
            "2, Sytová",
        ] {
            assert!(finds("sytova 2", text), "{text}");
        }
        for text in [
            "Sytová 26",
            "Sytová 52",
            "Sytová 12",
            "Sytová 1/20",
            "Sytová 200",
        ] {
            assert!(!finds("sytova 2", text), "{text}");
        }
        assert!(finds("sytova 2/15", "Sytová 2/15"));
        assert!(!finds("sytova 2/1", "Sytová 2/15"));
        assert!(!finds("187", "Sytová 1872"));
        // slova dál po částech, dlouhá čísla také
        assert!(finds("syt", "Sytová 26"));
        assert!(finds("osoba85", "Osoba851"));
        assert!(!finds("cp.2", "čp.26"));
        assert!(finds("777123456", "+420777123456"));
    }

    #[test]
    fn numbers_in_dates() {
        let finds = |query: &str, date: &str| {
            let words = Words::parse(query);
            let buf = &mut String::new();
            let found = words.mask(buf, date, true);
            assert_eq!(found, words.typed_mask(buf, date, true), "{query}");
            found != 0
        };
        // číslo domu není den ani měsíc
        assert!(!finds("sytova 2", "2.2.1880"));
        assert!(finds("2", "2.2.1880"));
        assert!(finds("novak 1880", "2.2.1880"));
        assert!(finds("novak 188", "2.2.1880"));
        assert!(!finds("novak 880", "2.2.1880"));
    }

    #[test]
    fn dates_match_with_and_without_spaces() {
        for query in ["16.8.1898", "16. 8. 1898", "16.8. 1898", "8. 1898", "1898"] {
            assert!(finds(query, "16.8.1898"), "{query}");
            assert!(finds(query, "Oddáni 16. 8. 1898 v Brně"), "{query}");
        }
        assert!(!finds("6.8.1898", "16.8.1898"));
        assert!(!finds("16. 8. 1898", "8.1.1898, 16.3.1898"));
        assert!(finds("16. 8. 1898 havíř", "HAVÍŘ od 16.8.1898"));
        assert_eq!(Words::parse("dům č. 12 kovář kovar").0.len(), 4);
        assert_eq!(Words::parse("").all(), 0);
    }
}
