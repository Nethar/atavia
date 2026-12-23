//! Hledaná slova. Celé datum („16. 8. 1898“ i „16.8.1898“) je jedno slovo a najde se
//! v obou zápisech.

use super::{fold, fold_into};

#[derive(Clone)]
pub(super) struct Word {
    /// Zápisy, ve kterých se slovo hledá (u data s mezerami i bez nich).
    forms: Vec<String>,
    /// Jak bylo slovo napsané (datum s mezerami má víc částí).
    typed: Vec<String>,
}

impl Word {
    fn plain(text: &str) -> Self {
        Word {
            forms: vec![text.to_string()],
            typed: vec![text.to_string()],
        }
    }

    /// Kde slovo v textu je; text už musí být bez diakritiky.
    pub(super) fn positions<'a>(&'a self, text: &'a str) -> impl Iterator<Item = usize> + 'a {
        let date = self.forms.len() > 1;
        self.forms.iter().flat_map(move |form| {
            text.match_indices(form.as_str())
                .map(|(at, _)| at)
                // „6.8.1898“ není v „16.8.1898“
                .filter(move |&at| !date || !text[..at].ends_with(|c: char| c.is_ascii_digit()))
        })
    }

    pub(super) fn is_in(&self, text: &str) -> bool {
        self.positions(text).next().is_some()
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
        Words(words)
    }

    /// Všechna slova.
    pub(super) fn all(&self) -> u32 {
        u32::MAX.checked_shr(32 - self.0.len() as u32).unwrap_or(0)
    }

    /// Slova, která jsou v textu. Text bez diakritiky zůstane v `buf`.
    pub(super) fn mask(&self, buf: &mut String, text: &str) -> u32 {
        fold_into(text, buf);
        bits(self.0.iter().map(|w| w.is_in(buf)))
    }

    /// Slova, která v textu najde i seznam osob v okně: ten hledá každou napsanou část zvlášť.
    pub(super) fn typed_mask(&self, buf: &mut String, text: &str) -> u32 {
        fold_into(text, buf);
        bits(
            self.0
                .iter()
                .map(|w| w.typed.iter().all(|t| buf.contains(t.as_str()))),
        )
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
        words.mask(&mut String::new(), text) == words.all()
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
