//! Zaplněnost vývodu: kolik míst předků je v každé generaci obsazeno (program i web).

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;

use crate::model::PersonId;
use crate::relation;
use crate::research::GenerationStat;
use crate::store::{Store, StoreError};

/// Nejvíc generací, které se počítají (počet míst se v každé zdvojnásobí).
const MAX_GENERATIONS: u32 = 40;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PedigreeFill {
    /// Od rodičů po poslední generaci, ve které je aspoň jeden předek.
    pub generations: Vec<GenerationStat>,
    pub known: u64,
    pub expected: u64,
    /// Kolik míst obsadil předek, který už ve vývodu je.
    pub repeated: u64,
}

impl PedigreeFill {
    pub fn percent(&self) -> f64 {
        percent(self.known, self.expected)
    }
}

pub(crate) fn percent(known: u64, expected: u64) -> f64 {
    if expected == 0 {
        0.0
    } else {
        known as f64 * 100.0 / expected as f64
    }
}

/// `parents` vrátí vlastní rodiče osoby. U každého předka se drží počet míst, která
/// v generaci zabírá, takže ani opakovaní předci výpočet nezdrží.
pub(crate) fn compute<E>(
    root: PersonId,
    mut parents: impl FnMut(PersonId) -> Result<[Option<PersonId>; 2], E>,
) -> Result<PedigreeFill, E> {
    let mut fill = PedigreeFill::default();
    let mut cache: HashMap<PersonId, [Option<PersonId>; 2]> = HashMap::new();
    let mut seen: HashSet<PersonId> = HashSet::new();
    let mut level = BTreeMap::from([(root, 1u64)]);
    for generation in 1..=MAX_GENERATIONS {
        let mut next: BTreeMap<PersonId, u64> = BTreeMap::new();
        for (id, slots) in &level {
            let pair = match cache.get(id) {
                Some(p) => *p,
                None => *cache.entry(*id).or_insert(parents(*id)?),
            };
            for p in pair.into_iter().flatten() {
                *next.entry(p).or_default() += slots;
            }
        }
        let known: u64 = next.values().sum();
        if known == 0 {
            break;
        }
        let new = next.keys().filter(|p| seen.insert(**p)).count() as u64;
        let stat = GenerationStat {
            generation,
            expected: 1u64 << generation,
            known,
            repeated: known - new,
        };
        fill.known += stat.known;
        fill.expected += stat.expected;
        fill.repeated += stat.repeated;
        fill.generations.push(stat);
        level = next;
    }
    Ok(fill)
}

impl Store {
    /// Zaplněnost vývodu osoby (jen vlastní rodiče).
    pub fn pedigree_fill(&self, root: PersonId) -> Result<PedigreeFill, StoreError> {
        compute(root, |id| {
            relation::own_parents(&self.conn, id).map(|(a, b)| [a, b])
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_and_looped_ancestors() {
        // rodiče 2 a 3 jsou sourozenci, jejich rodiče 4 a 5
        let tree = |id| {
            Ok::<_, ()>(match id {
                1 => [Some(2), Some(3)],
                2 | 3 => [Some(4), Some(5)],
                4 => [Some(6), None],
                _ => [None, None],
            })
        };
        let f = compute(1, tree).unwrap();
        let rows: Vec<_> = f
            .generations
            .iter()
            .map(|g| (g.expected, g.known, g.repeated))
            .collect();
        assert_eq!(rows, [(2, 2, 0), (4, 4, 2), (8, 2, 1)]);
        assert_eq!((f.known, f.expected, f.repeated), (8, 14, 3));

        // osoba bez rodičů
        assert_eq!(compute(9, tree).unwrap(), PedigreeFill::default());

        // osoba, která je omylem vlastním předkem, výpočet nezacyklí
        let looped = compute(1, |_| Ok::<_, ()>([Some(1), Some(1)])).unwrap();
        assert_eq!(looped.generations.len(), MAX_GENERATIONS as usize);
        assert!((looped.percent() - 100.0).abs() < 1e-9);
    }
}
