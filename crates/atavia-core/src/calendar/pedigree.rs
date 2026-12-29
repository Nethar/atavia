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
    /// První generace, ve které už nikdo není: kolik rodičů chybí nejstarším předkům.
    #[serde(skip)]
    pub next: Option<GenerationStat>,
}

/// Rodiče osoby pro výpočet zaplněnosti.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Parents {
    pub known: [Option<PersonId>; 2],
    /// Zapsáno „otec neznámý“: jeho místo ani místa nad ním nejde obsadit.
    pub father_unknown: bool,
}

impl Parents {
    /// Kolik míst rodičů je prázdných a z nich kolik jich nejde obsadit.
    fn empty(&self) -> (u64, u64) {
        let empty = self.known.iter().filter(|p| p.is_none()).count() as u64;
        (empty, u64::from(self.father_unknown).min(empty))
    }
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

/// `parents` vrátí vlastní rodiče osoby. Místa nad otcem zapsaným jako neznámý se mezi možná
/// nepočítají, jinak by se s ním na 100 % nikdy nedalo dojít. U každého předka se drží počet míst, která
/// v generaci zabírá, takže ani opakovaní předci výpočet nezdrží.
pub(crate) fn compute<E>(
    root: PersonId,
    mut parents: impl FnMut(PersonId) -> Result<Parents, E>,
) -> Result<PedigreeFill, E> {
    let mut fill = PedigreeFill::default();
    let mut cache: HashMap<PersonId, Parents> = HashMap::new();
    let mut seen: HashSet<PersonId> = HashSet::new();
    let mut level = BTreeMap::from([(root, 1u64)]);
    let mut closed = 0u64;
    for generation in 1..=MAX_GENERATIONS {
        let mut next: BTreeMap<PersonId, u64> = BTreeMap::new();
        closed *= 2;
        let mut remaining = 0u64;
        for (id, slots) in &level {
            let pair = match cache.get(id) {
                Some(p) => *p,
                None => *cache.entry(*id).or_insert(parents(*id)?),
            };
            for p in pair.known.into_iter().flatten() {
                *next.entry(p).or_default() += slots;
            }
            let (empty, never) = pair.empty();
            closed += never * slots;
            remaining += (empty - never) * slots;
        }
        let known: u64 = next.values().sum();
        let new = next.keys().filter(|p| seen.insert(**p)).count() as u64;
        let stat = GenerationStat {
            generation,
            expected: (1u64 << generation) - closed,
            known,
            repeated: known - new,
            closed,
            remaining,
        };
        if known == 0 {
            fill.next = Some(stat);
            break;
        }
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
            let (a, b) = relation::own_parents(&self.conn, id)?;
            Ok(Parents {
                known: [a, b],
                father_unknown: relation::father_unknown(&self.conn, id)?,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(known: [Option<PersonId>; 2]) -> Parents {
        Parents {
            known,
            father_unknown: false,
        }
    }

    #[test]
    fn unknown_father_closes_the_branch() {
        // osoba 1: rodiče 2 a 3; 2 má oba (4, 5), 3 je nemanželská s matkou 6; dál nikdo
        let f = compute(1, |id| {
            Ok::<_, ()>(Parents {
                known: match id {
                    1 => [Some(2), Some(3)],
                    2 => [Some(4), Some(5)],
                    3 => [None, Some(6)],
                    4 => [Some(7), None],
                    _ => [None, None],
                },
                father_unknown: id == 3 || id == 5,
            })
        })
        .unwrap();
        let row = |g: &GenerationStat| (g.expected, g.known, g.closed, g.remaining);
        assert_eq!(
            f.generations.iter().map(row).collect::<Vec<_>>(),
            // 3. generace: 2 místa nad otcem osoby 3 a otec osoby 5
            [(2, 2, 0, 0), (3, 3, 1, 0), (5, 1, 3, 4)]
        );
        assert_eq!(f.next.as_ref().map(row), Some((10, 0, 6, 2)));
        assert_eq!((f.known, f.expected), (6, 10));
    }

    #[test]
    fn repeated_and_looped_ancestors() {
        // rodiče 2 a 3 jsou sourozenci, jejich rodiče 4 a 5
        let tree = |id| {
            Ok::<_, ()>(pair(match id {
                1 => [Some(2), Some(3)],
                2 | 3 => [Some(4), Some(5)],
                4 => [Some(6), None],
                _ => [None, None],
            }))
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
        let alone = compute(9, tree).unwrap();
        assert!(alone.generations.is_empty() && alone.expected == 0);
        assert_eq!(alone.next.unwrap().remaining, 2);

        // osoba, která je omylem vlastním předkem, výpočet nezacyklí
        let looped = compute(1, |_| Ok::<_, ()>(pair([Some(1), Some(1)]))).unwrap();
        assert_eq!(looped.generations.len(), MAX_GENERATIONS as usize);
        assert!((looped.percent() - 100.0).abs() < 1e-9);
    }
}
