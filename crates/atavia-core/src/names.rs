//! Které příjmení se ukazuje u jména osoby (volba Nastavení › Jména a příjmení › Jména žen):
//! rodné (výchozí v programu), nebo příjmení po sňatku. Volbu nastavuje rozhraní příkazem
//! `set_birth_surnames` při spuštění a po každé změně, stejně jako jazyk; dokud ji
//! nenastaví, skládá jádro jména s příjmením po sňatku.
//!
//! Každé zobrazované jméno, které jádro skládá, má vzniknout tady ([`full_name`],
//! [`shown_surname`]); stejná pravidla má v rozhraní `nameDisplay.svelte.ts`.
//! Uložená data, GEDCOM a záloha do složky na volbě nezávisí.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::model::Sex;

static BIRTH: AtomicBool = AtomicBool::new(false);

/// Ukazovat rodná příjmení (`true`), nebo příjmení po sňatku.
pub fn set_birth_surnames(on: bool) {
    BIRTH.store(on, Ordering::Relaxed);
}

/// Ukazují se rodná příjmení?
pub fn birth_surnames() -> bool {
    BIRTH.load(Ordering::Relaxed)
}

/// Příjmení podle volby; osoba s jediným příjmením ho má vždy, ať je to které chce.
pub fn shown_surname<'a>(surname: &'a str, birth_surname: &'a str) -> &'a str {
    pick(birth_surnames(), surname.trim(), birth_surname.trim())
}

/// Jméno a příjmení podle volby.
pub fn full_name(given: &str, surname: &str, birth_surname: &str) -> String {
    format!("{} {}", given.trim(), shown_surname(surname, birth_surname))
        .trim()
        .to_string()
}

/// Druhé příjmení v závorce za jméno (s mezerou na začátku): „ (roz. Dvořáková)“, při
/// rodných příjmeních „ (provd. Nováková)“, u muže a u ženy bez manželství „ (pozd. Dvořák)“.
/// Prázdné, když osoba druhé příjmení nemá. `wedded` = osoba má aspoň jedno manželství
/// ([`wedded_sql`]).
pub fn other_surname(surname: &str, birth_surname: &str, sex: Sex, wedded: bool) -> String {
    let (surname, birth) = (surname.trim(), birth_surname.trim());
    if surname.is_empty() || birth.is_empty() || surname == birth {
        String::new()
    } else if !birth_surnames() {
        tr!("common.born_surname", surname = birth)
    } else if sex == Sex::Male || !wedded {
        tr!("common.later_surname", surname = surname)
    } else {
        tr!("common.married_surname", surname = surname)
    }
}

/// SQL podmínka, že osoba `p` má aspoň jeden svazek Manželství (i rozvedené); svazek Partneři
/// se zapsaným sňatkem je manželství stejně jako ve stromu.
pub(crate) fn wedded_sql() -> String {
    format!(
        "EXISTS (SELECT 1 FROM family f WHERE (f.partner1 = p.id OR f.partner2 = p.id)
            AND ({}) <> 'partners')",
        crate::tree::UNION_KIND_SQL
    )
}

pub(crate) fn pick<'a>(birth_mode: bool, surname: &'a str, birth: &'a str) -> &'a str {
    match (birth_mode, surname.is_empty(), birth.is_empty()) {
        (true, _, false) | (false, true, _) => birth,
        _ => surname,
    }
}

#[cfg(test)]
mod tests {
    use super::pick;

    #[test]
    fn single_surname_is_always_shown() {
        for mode in [false, true] {
            assert_eq!(pick(mode, "Nováková", ""), "Nováková");
            assert_eq!(pick(mode, "", "Dvořáková"), "Dvořáková");
            assert_eq!(pick(mode, "", ""), "");
        }
        assert_eq!(pick(false, "Nováková", "Dvořáková"), "Nováková");
        assert_eq!(pick(true, "Nováková", "Dvořáková"), "Dvořáková");
    }
}
