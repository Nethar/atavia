//! Odhad pohlaví nové osoby podle křestního jména: jaké pohlaví mají v rodokmenu osoby
//! se stejným (prvním) křestním jménem. Vestavěný seznam jmen a pravidla podle příjmení
//! má rozhraní (`features/sex-guess`), které odhad spojí a použije při psaní jména.

use std::collections::{BTreeMap, HashMap};

use crate::model::Sex;
use crate::store::{Store, StoreError};

/// Kolikrát víc nositelů musí mít jedno pohlaví, aby jméno platilo za jeho
/// (jedna chybně zadaná Marie mezi muži odhad nezmění).
const MAJORITY: usize = 4;

/// Klíč jména pro porovnání: první slovo křestního jména malými písmeny
/// („Jan Nepomuk“ → „jan“).
pub fn name_key(given: &str) -> Option<String> {
    given
        .split_whitespace()
        .next()
        .map(|w| w.trim_matches(|c: char| !c.is_alphabetic()).to_lowercase())
        .filter(|w| !w.is_empty())
}

/// Pohlaví podle počtu mužů a žen se jménem; `None`, když převaha není jasná.
pub fn by_counts(men: usize, women: usize) -> Option<Sex> {
    if men > 0 && women * MAJORITY <= men {
        Some(Sex::Male)
    } else if women > 0 && men * MAJORITY <= women {
        Some(Sex::Female)
    } else {
        None
    }
}

impl Store {
    /// Křestní jména z rodokmenu (klíč podle [`name_key`]) s pohlavím jejich nositelů.
    /// Jména nositelů obou pohlaví bez jasné převahy chybí.
    pub fn given_name_sexes(&self) -> Result<BTreeMap<String, Sex>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT n.given, p.sex, count(DISTINCT p.id) FROM person_name n
             JOIN person p ON p.id = n.person_id
             WHERE trim(n.given) <> '' AND p.sex IN ('M', 'F')
             GROUP BY n.given, p.sex",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut counts: HashMap<String, (usize, usize)> = HashMap::new();
        for (given, sex, n) in rows {
            let Some(key) = name_key(&given) else {
                continue;
            };
            let entry = counts.entry(key).or_default();
            let n = usize::try_from(n).unwrap_or(0);
            if sex == "M" {
                entry.0 += n;
            } else {
                entry.1 += n;
            }
        }
        Ok(counts
            .into_iter()
            .filter_map(|(k, (m, f))| by_counts(m, f).map(|s| (k, s)))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        assert_eq!(name_key("Jan Nepomuk").as_deref(), Some("jan"));
        assert_eq!(name_key("  Vojtěch").as_deref(), Some("vojtěch"));
        assert_eq!(name_key("„Pepa“").as_deref(), Some("pepa"));
        assert_eq!(name_key("  "), None);
    }

    #[test]
    fn majority() {
        assert_eq!(by_counts(1, 0), Some(Sex::Male));
        assert_eq!(by_counts(4, 1), Some(Sex::Male));
        assert_eq!(by_counts(3, 1), None);
        assert_eq!(by_counts(0, 2), Some(Sex::Female));
        assert_eq!(by_counts(2, 2), None);
        assert_eq!(by_counts(0, 0), None);
    }
}
