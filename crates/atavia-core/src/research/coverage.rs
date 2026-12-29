//! Pokrytí předků: kolik míst ve vývodu je obsazených, kolik se dá ještě hledat a kolik
//! předků je doložených pramenem. Ukazuje ho vějíř s volbou Pokrytí.

use std::collections::HashSet;

use serde::Serialize;

use super::GenerationStat;
use crate::model::PersonId;
use crate::store::{Store, StoreError};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Coverage {
    /// Od rodičů po nejstarší známou generaci a jedna prázdná za ní.
    pub generations: Vec<GenerationStat>,
    /// Kolik různých předků známe (opakovaný předek jednou).
    pub people: u64,
    /// Kolik z nich dokládá pramen: vlastní zápis, nebo zápis o narození či křtu potomka.
    pub documented: u64,
}

impl Store {
    pub fn ancestor_coverage(&self, root: PersonId) -> Result<Coverage, StoreError> {
        let fill = self.pedigree_fill(root)?;
        let ids = |sql: &str| -> Result<HashSet<PersonId>, StoreError> {
            let mut stmt = self.conn.prepare(sql)?;
            Ok(stmt
                .query_map([], |r| r.get(0))?
                .collect::<Result<_, _>>()?)
        };
        // zápis u osoby, u některé její události nebo u události svazku
        let own = ids("SELECT person_id FROM citation WHERE person_id IS NOT NULL
             UNION SELECT e.person_id FROM citation c JOIN event e ON e.id = c.event_id
                 WHERE e.person_id IS NOT NULL AND e.unverified = 0
             UNION SELECT f.partner1 FROM citation c JOIN event e ON e.id = c.event_id
                 JOIN family f ON f.id = e.family_id
                 WHERE f.partner1 IS NOT NULL AND e.unverified = 0
             UNION SELECT f.partner2 FROM citation c JOIN event e ON e.id = c.event_id
                 JOIN family f ON f.id = e.family_id
                 WHERE f.partner2 IS NOT NULL AND e.unverified = 0")?;
        // zápis o narození nebo křtu jmenuje rodiče
        let born = ids(
            "SELECT e.person_id FROM citation c JOIN event e ON e.id = c.event_id
             WHERE e.person_id IS NOT NULL AND e.unverified = 0
                 AND e.kind IN ('birth', 'baptism')",
        )?;
        let doubtful = crate::relation::unverified::all(&self.conn)?;
        let mut people: HashSet<PersonId> = HashSet::new();
        let mut documented: HashSet<PersonId> = HashSet::new();
        let mut queue = vec![root];
        let mut seen = HashSet::from([root]);
        while let Some(child) = queue.pop() {
            let (a, b) = crate::relation::own_parents(&self.conn, child)?;
            for p in a.into_iter().chain(b) {
                people.insert(p);
                let named = born.contains(&child) && !doubtful.contains(&(child, p));
                if named || own.contains(&p) {
                    documented.insert(p);
                }
                if seen.insert(p) {
                    queue.push(p);
                }
            }
        }
        let mut generations = fill.generations;
        generations.extend(fill.next);
        Ok(Coverage {
            generations,
            people: people.len() as u64,
            documented: documented.len() as u64,
        })
    }
}
