//! Rodná příjmení žen ze souborů, které je nijak neoznačují.
//!
//! GEDCOM má v `NAME` jméno, pod kterým se osoba narodila. Příjmení po sňatku je zvlášť
//! (`TYPE married`, `_MARNM`) a řada programů ho vůbec nezapíše. Vdaná žena má pak
//! v souboru jediné příjmení, o kterém nic neříká, že je rodné. Tady se to pozná podle
//! příjmení manžela: jediné příjmení se uloží jako rodné a příjmení se doplní po manželovi.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params};

use crate::calendar::names::male_forms;
use crate::model::{Name, NameKind, PersonId};
use crate::store::{StoreError, insert_names};

/// Co je v souboru o jménu ženy.
struct Woman {
    names: Vec<Name>,
    /// Soubor jméno výslovně označuje jako rodné (`TYPE birth`).
    said_birth: bool,
}

struct Wedding {
    wife: PersonId,
    husband: PersonId,
    date: Option<i64>,
    /// Pořadí svazku u ženy (`FAMS`).
    position: i64,
}

/// Podklady sebrané při načítání osob a rodin.
#[derive(Default)]
pub(super) struct MaidenNames {
    /// Ženy s jediným příjmením bez údaje o příjmení po sňatku.
    women: HashMap<PersonId, Woman>,
    /// Hlavní příjmení mužů.
    men: HashMap<PersonId, String>,
    weddings: Vec<Wedding>,
    /// Kolik žen má v souboru příjmení, a z toho v ženském tvaru (-á).
    surnames: usize,
    feminine: usize,
    /// Soubor má ženy s příjmením na -ska, -cka (Kowalska).
    polish: bool,
    /// Ženské tvary použité v souboru (třeba u dcer) podle možného mužského: Havel → Havlová.
    used_forms: HashMap<String, String>,
}

impl MaidenNames {
    /// Zapamatuje si osobu se jmény tak, jak se ukládají. `married_known` = soubor u ní
    /// uvádí příjmení po sňatku, `said_birth` = jméno je v souboru označené jako rodné.
    pub fn person(
        &mut self,
        id: PersonId,
        sex: &str,
        names: &[Name],
        married_known: bool,
        said_birth: bool,
    ) {
        let surname = names[0].surname.trim();
        if surname.is_empty() {
            return;
        }
        if sex == "M" {
            self.men.insert(id, surname.to_string());
        }
        if sex != "F" {
            return;
        }
        self.surnames += 1;
        self.feminine += usize::from(is_feminine(surname));
        self.polish |= is_polish_feminine(surname);
        for man in male_forms(surname) {
            let form = || surname.to_string();
            self.used_forms.entry(man).or_insert_with(form);
        }
        let single = names.iter().skip(1).all(|n| n.surname.trim().is_empty());
        if single && !married_known {
            let names = names.to_vec();
            self.women.insert(id, Woman { names, said_birth });
        }
    }

    /// Zapamatuje si sňatek (ne soužití bez něj).
    pub fn wedding(&mut self, wife: PersonId, husband: PersonId, date: Option<i64>, position: i64) {
        self.weddings.push(Wedding {
            wife,
            husband,
            date,
            position,
        });
    }

    /// Uloží rodná příjmení a doplní příjmení po manželovi; vrátí, u kolika žen.
    /// `female_forms` = převádět příjmení na ženský tvar (Novák → Nováková).
    pub fn apply(mut self, conn: &Connection, female_forms: bool) -> Result<usize, StoreError> {
        let mut by_wife: HashMap<PersonId, Vec<Wedding>> = HashMap::new();
        for w in self.weddings.drain(..) {
            by_wife.entry(w.wife).or_default().push(w);
        }
        // Ženy zapsané rovnou příjmením některého z manželů rodné příjmení v souboru nemají
        let mut after_husband: HashSet<PersonId> = HashSet::new();
        let mut differing = 0usize;
        for (wife, weddings) in &by_wife {
            let Some(woman) = self.women.get(wife) else {
                continue;
            };
            let own = &woman.names[0].surname;
            let mut husbands = weddings
                .iter()
                .filter_map(|w| self.men.get(&w.husband))
                .peekable();
            if husbands.peek().is_none() {
                continue;
            }
            if husbands.any(|h| same_surname(own, h)) {
                after_husband.insert(*wife);
            } else {
                differing += 1;
            }
        }
        // Zapisuje-li soubor většinu vdaných žen příjmením po manželovi, je i jiné příjmení
        // spíš po manželovi, který v něm chybí; hádat by se pak nemělo.
        let file_says_birth = differing >= after_husband.len();
        let mostly_feminine = self.feminine * 2 >= self.surnames;

        let mut filled = 0;
        for (wife, mut weddings) in by_wife {
            let Some(woman) = self.women.remove(&wife) else {
                continue;
            };
            if after_husband.contains(&wife) || !(file_says_birth || woman.said_birth) {
                continue;
            }
            // poslední sňatek: podle data, a chybí-li některé, podle pořadí v souboru
            weddings.sort_by_key(|w| w.position);
            if weddings.iter().all(|w| w.date.is_some()) {
                weddings.sort_by_key(|w| w.date);
            }
            let Some(husband) = weddings.last().and_then(|w| self.men.get(&w.husband)) else {
                continue;
            };
            let mut names = woman.names;
            let own = names[0].surname.clone();
            names[0].surname = if female_forms && (mostly_feminine || is_feminine(&own)) {
                let used = self.used_forms.get(husband).cloned();
                used.unwrap_or_else(|| female_surname(husband))
            } else if female_forms && self.polish && is_polish_adjective(husband) {
                female_surname(husband)
            } else {
                husband.clone()
            };
            names.insert(
                1,
                Name {
                    surname: own,
                    kind: NameKind::Birth,
                    ..Default::default()
                },
            );
            conn.execute(
                "DELETE FROM person_name WHERE person_id = ?1",
                params![wife],
            )?;
            insert_names(conn, wife, &names)?;
            filled += 1;
        }
        Ok(filled)
    }
}

fn is_feminine(surname: &str) -> bool {
    surname.trim().to_lowercase().ends_with('á')
}

/// Polské ženské příjmení (Kowalska, Zawadzka). Mužská příjmení Laska a Placka mezi ně nepatří.
fn is_polish_feminine(surname: &str) -> bool {
    let lower = surname.trim().to_lowercase();
    let long = lower.chars().count() > 6;
    lower.ends_with("dzka") || (long && (lower.ends_with("ska") || lower.ends_with("cka")))
}

/// Polské přídavné jméno (Kowalski, Wysocki, Zawadzki).
fn is_polish_adjective(surname: &str) -> bool {
    let lower = surname.trim().to_lowercase();
    ["ski", "cki", "dzki"].iter().any(|e| lower.ends_with(e))
}

/// Je příjmení ženy příjmením manžela (stejné, nebo v ženském tvaru)?
fn same_surname(wife: &str, husband: &str) -> bool {
    let (w, h) = (wife.trim().to_lowercase(), husband.trim().to_lowercase());
    w == h
        || w == female_surname(&h)
        || male_forms(&w).contains(&h)
        // Ivanov → Ivanova, Kowalski → Kowalska
        || w.strip_suffix('a').is_some_and(|stem| {
            h == stem || h.strip_suffix(['i', 'y']).is_some_and(|s| s == stem)
        })
}

/// Ženská podoba příjmení; stejná pravidla má rozhraní
/// (`femaleSurname` v `features/surname-rules/forms.ts`).
fn female_surname(surname: &str) -> String {
    let s = surname.trim();
    let lower = s.to_lowercase();
    // celé příjmení velkými písmeny (NOVÁK → NOVÁKOVÁ)
    if s.chars().count() > 1 && s != lower && s == s.to_uppercase() {
        return female_surname(&lower).to_uppercase();
    }
    // přídavná jména na -í (Krejčí, Jarní) mají stejný tvar pro muže i ženy
    if s.is_empty() || lower.ends_with(['á', 'í']) {
        return s.to_string();
    }
    if let Some(stem) = s.strip_suffix('ý') {
        return format!("{stem}á");
    }
    if is_polish_adjective(s) {
        return format!("{}a", &s[..s.len() - 1]);
    }
    // příjmení s písmeny, která má jen polština (Zięba, Wałęsa), je pro ženy stejné
    if lower.contains(['ą', 'ę', 'ł', 'ń', 'ś', 'ź', 'ż', 'ć']) {
        return s.to_string();
    }
    if is_slovak_adjective(s) {
        return format!("{}a", &s[..s.len() - 1]);
    }
    // pohyblivé e: Kurek → Kurková, Hájek → Hájková (krátká jako Bek beze změny)
    if s.chars().count() > 4
        && let Some(stem) = s.strip_suffix("ek")
    {
        return format!("{stem}ková");
    }
    if let Some(stem) = s.strip_suffix("ec")
        && drops_e(stem)
    {
        return format!("{stem}cová");
    }
    if ["havel", "pavel", "karel", "kozel", "orel"].contains(&lower.as_str()) {
        return format!("{}lová", &s[..s.len() - 2]);
    }
    let stem = s.strip_suffix(['a', 'e', 'ě', 'o']).unwrap_or(s);
    format!("{stem}ová")
}

fn is_vowel(c: char) -> bool {
    "aáeéěiíoóuúůyý".contains(c)
}

/// Pohyblivé e v -ec vypadne po jediné souhlásce (Vrabec → Vrabcová), jinak zůstane
/// (Kadlec → Kadlecová). `stem` je příjmení bez -ec.
fn drops_e(stem: &str) -> bool {
    let mut end = stem.chars().rev().flat_map(char::to_lowercase);
    end.next()
        .is_some_and(|c| c.is_alphabetic() && !is_vowel(c))
        && end.next().is_some_and(is_vowel)
}

/// Slovenské přídavné jméno s krátkým -y po dlouhé slabice (Čierny, Biely, Krásny, Slánsky).
/// Maďarská příjmení (Nagy, Király, Csáky, Pálffy) mezi ně nepatří.
pub(crate) fn is_slovak_adjective(surname: &str) -> bool {
    let lower = surname.trim().to_lowercase();
    let Some(stem) = lower.strip_suffix('y') else {
        return false;
    };
    // souhlásky před -y a dlouhá slabika před nimi
    let vowels =
        stem.trim_end_matches(|c: char| c.is_alphabetic() && !is_vowel(c) && !"ĺŕô".contains(c));
    let tail = &stem[vowels.len()..];
    let long = vowels.ends_with(['á', 'í', 'ó', 'ú', 'ý', 'ĺ', 'ŕ', 'ô'])
        || ["ia", "ie", "iu"].iter().any(|d| vowels.ends_with(d));
    if !long || tail.is_empty() {
        return false;
    }
    let high = vowels.ends_with(['í', 'ú', 'ý']);
    (tail.ends_with('n') && tail.chars().count() > 1)
        || tail.ends_with("sk")
        || tail.ends_with("ck")
        || ["tk", "dk", "zk"].contains(&tail)
        || (tail.ends_with('l') && (high || (tail == "l" && vowels.ends_with("ie"))))
        || (high && ["r", "dr", "tr", "t"].contains(&tail))
}

#[cfg(test)]
mod tests {
    use super::{female_surname, same_surname};

    #[test]
    fn female_forms() {
        for (man, woman) in [
            ("Novák", "Nováková"),
            ("Novotný", "Novotná"),
            ("Krejčí", "Krejčí"),
            ("Kurek", "Kurková"),
            ("Bek", "Beková"),
            ("Svoboda", "Svobodová"),
            ("NOVÁK", "NOVÁKOVÁ"),
            ("Čierny", "Čierna"),
            ("Biely", "Biela"),
            ("Krásny", "Krásna"),
            ("Slánsky", "Slánska"),
            ("Múdry", "Múdra"),
            ("Krátky", "Krátka"),
            ("Nagy", "Nagyová"),
            ("Király", "Királyová"),
            ("Csáky", "Csákyová"),
            ("Pálffy", "Pálffyová"),
            ("Kéry", "Kéryová"),
            ("Vrabec", "Vrabcová"),
            ("Němec", "Němcová"),
            ("Kadlec", "Kadlecová"),
            ("Švec", "Švecová"),
            ("Havel", "Havlová"),
            ("Kysel", "Kyselová"),
            ("Krajčo", "Krajčová"),
            ("Kowalski", "Kowalska"),
            ("WIŚNIEWSKI", "WIŚNIEWSKA"),
            ("Zawadzki", "Zawadzka"),
            ("Zięba", "Zięba"),
            ("", ""),
        ] {
            assert_eq!(female_surname(man), woman);
        }
    }

    #[test]
    fn husbands_surname_is_recognized() {
        for (wife, husband) in [
            ("Nováková", "Novák"),
            ("NOVÁKOVÁ", "Novák"),
            ("Havlová", "Havel"),
            ("Smith", "Smith"),
            ("Kowalska", "Kowalski"),
            ("Ivanova", "Ivanov"),
        ] {
            assert!(same_surname(wife, husband), "{wife} / {husband}");
        }
        assert!(!same_surname("Dvořáková", "Novák"));
        assert!(!same_surname("Jones", "Smith"));
    }
}
