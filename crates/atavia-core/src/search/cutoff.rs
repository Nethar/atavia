//! Co se výběrem osob ztratí, než se z něj udělá nový rodokmen (`Store::extract`):
//! kdo přijde o rodiče, partnera nebo dítě, na kolik nepropojených částí se výběr
//! rozpadne a kdo by je propojil. Jen čte, počítá se znovu po každé změně výběru.

use std::collections::{HashMap, VecDeque};

use serde::Serialize;

use crate::model::PersonId;
use crate::store::{Store, StoreError};

/// Kolik částí výběru se vypisuje jednotlivě.
const LISTED_PARTS: usize = 4;

/// Příbuzný vybraných osob, který sám vybraný není.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MissingPerson {
    pub id: PersonId,
    /// Vybrané osoby, které přijdou o rodiče.
    pub parent_of: Vec<PersonId>,
    /// Vybrané osoby, které přijdou o partnera.
    pub partner_of: Vec<PersonId>,
    /// Vybrané osoby, které přijdou o dítě.
    pub child_of: Vec<PersonId>,
}

/// Část výběru, která s ostatními nesouvisí.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SelectionPart {
    /// Osoba s nejnižším číslem, podle ní se část pozná.
    pub person: PersonId,
    pub people: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Cutoff {
    /// Nejdřív chybějící rodiče, pak partneři a děti.
    pub missing: Vec<MissingPerson>,
    /// Největší části výběru (nejvýš `LISTED_PARTS`).
    pub parts: Vec<SelectionPart>,
    pub part_count: usize,
    /// Na kolik částí by se výběr rozpadl, i kdyby byl vybraný celý rodokmen.
    /// Je-li jich víc než jedna, úplně propojit nejdou.
    pub parts_in_tree: usize,
    /// Koho přidat, aby se části propojily (co nejméně osob).
    pub join: Vec<PersonId>,
}

/// Sjednocování množin (union-find).
struct Sets(Vec<usize>);

impl Sets {
    fn new(n: usize) -> Self {
        Sets((0..n).collect())
    }

    fn find(&mut self, mut a: usize) -> usize {
        while self.0[a] != a {
            self.0[a] = self.0[self.0[a]];
            a = self.0[a];
        }
        a
    }

    /// Spojí dvě množiny; `false`, když už spojené byly.
    fn join(&mut self, a: usize, b: usize) -> bool {
        let (a, b) = (self.find(a), self.find(b));
        // kořenem je nižší číslo, tedy osoba s nejnižším ID
        self.0[a.max(b)] = a.min(b);
        a != b
    }
}

/// Přidá hodnotu, která v seznamu ještě není (dvojice může mít víc svazků).
fn add(list: &mut Vec<PersonId>, id: PersonId) {
    if !list.contains(&id) {
        list.push(id);
    }
}

impl Store {
    /// Co by se ztratilo v novém rodokmenu z vybraných osob.
    pub fn selection_cutoff(&self, selected: &[PersonId]) -> Result<Cutoff, StoreError> {
        // uzly: nejdřív osoby podle ID, za nimi rodiny
        let people: Vec<PersonId> = self
            .conn
            .prepare("SELECT id FROM person ORDER BY id")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let index: HashMap<PersonId, usize> =
            people.iter().enumerate().map(|(i, &id)| (id, i)).collect();
        let mut chosen = vec![false; people.len()];
        for id in selected {
            if let Some(&i) = index.get(id) {
                chosen[i] = true;
            }
        }

        let mut families: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
        let mut family_index: HashMap<i64, usize> = HashMap::new();
        let mut stmt = self
            .conn
            .prepare("SELECT id, partner1, partner2 FROM family ORDER BY id")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let partners = [r.get::<_, Option<PersonId>>(1)?, r.get(2)?];
            family_index.insert(r.get(0)?, families.len());
            let partners = partners.iter().flatten().filter_map(|p| index.get(p));
            families.push((partners.copied().collect(), Vec::new()));
        }
        let mut stmt = self
            .conn
            .prepare("SELECT family_id, person_id FROM family_child ORDER BY person_id")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            if let (Some(&f), Some(&p)) = (
                family_index.get(&r.get::<_, i64>(0)?),
                index.get(&r.get::<_, PersonId>(1)?),
            ) {
                families[f].1.push(p);
            }
        }

        let missing = missing(&people, &chosen, &families);
        let n = people.len();
        // části výběru: osoby téže rodiny drží pohromadě i bez rodičů (sourozenci),
        // stejně jako v novém rodokmenu
        let mut sets = Sets::new(n);
        let mut tree = Sets::new(n);
        for (partners, children) in &families {
            let (mut first, mut first_chosen) = (None, None);
            for &p in partners.iter().chain(children) {
                tree.join(*first.get_or_insert(p), p);
                if chosen[p] {
                    sets.join(*first_chosen.get_or_insert(p), p);
                }
            }
        }
        let mut sizes: HashMap<usize, usize> = HashMap::new();
        let mut in_tree: Vec<usize> = Vec::new();
        for p in (0..n).filter(|&p| chosen[p]) {
            *sizes.entry(sets.find(p)).or_default() += 1;
            in_tree.push(tree.find(p));
        }
        in_tree.sort_unstable();
        in_tree.dedup();
        let part_count = sizes.len();
        let mut parts: Vec<SelectionPart> = sizes
            .into_iter()
            .map(|(p, people_in)| SelectionPart {
                person: people[p],
                people: people_in,
            })
            .collect();
        parts.sort_by_key(|p| (std::cmp::Reverse(p.people), p.person));
        parts.truncate(LISTED_PARTS);
        let join = if part_count > in_tree.len() {
            connect(&chosen, &families, &mut sets)
                .into_iter()
                .map(|p| people[p])
                .collect()
        } else {
            Vec::new()
        };
        Ok(Cutoff {
            missing,
            parts,
            part_count,
            parts_in_tree: in_tree.len(),
            join,
        })
    }
}

fn missing(
    people: &[PersonId],
    chosen: &[bool],
    families: &[(Vec<usize>, Vec<usize>)],
) -> Vec<MissingPerson> {
    let mut found: HashMap<usize, MissingPerson> = HashMap::new();
    let mut lost = |who: usize, list: fn(&mut MissingPerson) -> &mut Vec<PersonId>, by: usize| {
        let m = found.entry(who).or_insert_with(|| MissingPerson {
            id: people[who],
            parent_of: Vec::new(),
            partner_of: Vec::new(),
            child_of: Vec::new(),
        });
        add(list(m), people[by]);
    };
    for (partners, children) in families {
        for &p in partners {
            for &q in partners.iter().filter(|&&q| q != p) {
                if !chosen[p] && chosen[q] {
                    lost(p, |m| &mut m.partner_of, q);
                }
            }
            for &c in children {
                match (chosen[p], chosen[c]) {
                    (false, true) => lost(p, |m| &mut m.parent_of, c),
                    (true, false) => lost(c, |m| &mut m.child_of, p),
                    _ => {}
                }
            }
        }
    }
    let mut list: Vec<MissingPerson> = found.into_values().collect();
    list.sort_by_key(|m| {
        let all = m.parent_of.len() + m.partner_of.len() + m.child_of.len();
        (
            m.parent_of.is_empty(),
            m.partner_of.is_empty(),
            std::cmp::Reverse(all),
            m.id,
        )
    });
    list
}

/// Osoby, které propojí části výběru. Od všech vybraných se najednou hledá do šířky (cena je
/// počet nevybraných osob po cestě) a části se spojují od nejkratší cesty. U dvou částí je
/// osob vždy nejméně možných, u víc částí se nejmenšímu počtu blíží.
fn connect(chosen: &[bool], families: &[(Vec<usize>, Vec<usize>)], sets: &mut Sets) -> Vec<usize> {
    let n = chosen.len();
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); n + families.len()];
    for (f, (partners, children)) in families.iter().enumerate() {
        for &p in partners.iter().chain(children) {
            next[p].push(n + f);
            next[n + f].push(p);
        }
    }
    const FAR: usize = usize::MAX;
    let mut dist = vec![FAR; next.len()];
    let mut from = vec![FAR; next.len()];
    let mut origin = vec![FAR; next.len()];
    let mut done = vec![false; next.len()];
    let mut queue = VecDeque::new();
    for p in (0..n).filter(|&p| chosen[p]) {
        dist[p] = 0;
        origin[p] = sets.find(p);
        queue.push_back(p);
    }
    while let Some(a) = queue.pop_front() {
        if std::mem::replace(&mut done[a], true) {
            continue;
        }
        for &b in &next[a] {
            let step = usize::from(b < n && !chosen[b]);
            if dist[a] + step < dist[b] {
                dist[b] = dist[a] + step;
                from[b] = a;
                origin[b] = origin[a];
                if step == 0 {
                    queue.push_front(b);
                } else {
                    queue.push_back(b);
                }
            }
        }
    }
    // hrany, na kterých se potkala hledání z různých částí
    let mut bridges: Vec<(usize, usize, usize)> = Vec::new();
    for f in n..next.len() {
        for &p in &next[f] {
            if dist[f] != FAR && dist[p] != FAR && origin[f] != origin[p] {
                bridges.push((dist[f] + dist[p], f, p));
            }
        }
    }
    bridges.sort_unstable();
    let mut added = vec![false; n];
    for (_, f, p) in bridges {
        if !sets.join(origin[f], origin[p]) {
            continue;
        }
        for mut node in [f, p] {
            while node != FAR {
                if node < n && !chosen[node] {
                    added[node] = true;
                }
                node = from[node];
            }
        }
    }
    (0..n).filter(|&p| added[p]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PersonData;

    fn store(people: usize, families: &[(&[i64], &[i64])]) -> Store {
        let s = Store::in_memory().unwrap();
        s.conn.execute_batch("BEGIN").unwrap();
        for _ in 0..people {
            s.conn
                .execute("INSERT INTO person DEFAULT VALUES", [])
                .unwrap();
        }
        for (i, (partners, children)) in families.iter().enumerate() {
            s.conn
                .execute(
                    "INSERT INTO family (id, partner1, partner2) VALUES (?1, ?2, ?3)",
                    (i as i64 + 1, partners.first(), partners.get(1)),
                )
                .unwrap();
            for c in *children {
                s.conn
                    .execute(
                        "INSERT INTO family_child (family_id, person_id) VALUES (?1, ?2)",
                        (i as i64 + 1, c),
                    )
                    .unwrap();
            }
        }
        s.conn.execute_batch("COMMIT").unwrap();
        s
    }

    /// 1+2 → 3, 4; 5+6 → 7; 3+7 → 8, 9; 10 samostatně.
    fn sample() -> Store {
        store(
            10,
            &[(&[1, 2], &[3, 4]), (&[5, 6], &[7]), (&[3, 7], &[8, 9])],
        )
    }

    #[test]
    fn missing_relatives_and_joining_person() {
        let s = sample();
        let c = s.selection_cutoff(&[1, 2, 3, 5, 6, 8]).unwrap();
        assert_eq!(c.part_count, 2);
        assert_eq!(c.parts_in_tree, 1);
        assert_eq!((c.parts[0].person, c.parts[0].people), (1, 4));
        assert_eq!((c.parts[1].person, c.parts[1].people), (5, 2));
        assert_eq!(c.join, [7]);
        let seven = &c.missing[0];
        assert_eq!(seven.id, 7);
        assert_eq!(seven.parent_of, [8]);
        assert_eq!(seven.partner_of, [3]);
        assert_eq!(seven.child_of, [5, 6]);
        assert_eq!(
            c.missing.iter().map(|m| m.id).collect::<Vec<_>>(),
            [7, 4, 9]
        );

        let c = s.selection_cutoff(&[1, 2, 3, 5, 6, 7, 8]).unwrap();
        assert_eq!((c.part_count, c.join.len()), (1, 0));
    }

    /// Sourozenci drží pohromadě i bez rodičů, prarodič s vnukem ne.
    /// Počet částí odpovídá rodokmenu, který opravdu vznikne.
    #[test]
    fn parts_match_the_extracted_tree() {
        let s = sample();
        for (ids, parts, join) in [
            (vec![8, 9], 1, vec![]),
            (vec![1, 8], 2, vec![3]),
            (vec![4, 5], 2, vec![3, 7]),
            (vec![1, 2, 5, 6, 9], 3, vec![3, 7]),
        ] {
            let c = s.selection_cutoff(&ids).unwrap();
            assert_eq!(c.part_count, parts, "{ids:?}");
            assert_eq!(c.join, join, "{ids:?}");
            let new = s.extract(&ids).unwrap();
            let all = new.person_ids().unwrap();
            assert_eq!(new.selection_cutoff(&all).unwrap().part_count, parts);
            // po přidání navržených osob je výběr vcelku
            let joined: Vec<_> = ids.iter().chain(&c.join).copied().collect();
            assert_eq!(s.selection_cutoff(&joined).unwrap().part_count, 1);
        }
    }

    /// Co nesouvisí ani v celém rodokmenu, propojit nejde.
    #[test]
    fn separate_in_the_whole_tree() {
        let s = sample();
        let c = s.selection_cutoff(&[3, 10]).unwrap();
        assert_eq!((c.part_count, c.parts_in_tree, c.join.len()), (2, 2, 0));
        let c = s.selection_cutoff(&[1, 8, 10]).unwrap();
        assert_eq!((c.part_count, c.parts_in_tree), (3, 2));
        assert_eq!(c.join, [3]);
        let all: Vec<i64> = (1..=10).collect();
        let c = s.selection_cutoff(&all).unwrap();
        assert_eq!((c.part_count, c.missing.len()), (2, 0));
        assert_eq!(s.selection_cutoff(&[]).unwrap(), Cutoff::default());
    }

    /// Dvojice se dvěma svazky se hlásí jednou.
    #[test]
    fn couple_with_two_unions_once() {
        let mut s = store(3, &[(&[1, 2], &[]), (&[1, 2], &[3])]);
        let c = s.selection_cutoff(&[1, 3]).unwrap();
        assert_eq!(c.missing.len(), 1);
        assert_eq!(c.missing[0].partner_of, [1]);
        // osoba bez příbuzných nic nemění
        s.create_person(&PersonData::default()).unwrap();
        assert_eq!(s.selection_cutoff(&[1, 3]).unwrap(), c);
    }

    /// Rychlost u 50 000 osob: `cargo test -p atavia-core cutoff -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn speed_50_000() {
        // každá dvojice (i, i+1) má děti 2i+1 až 2i+4, takže vznikne jeden velký strom
        let n = 50_000i64;
        let couples: Vec<([i64; 2], Vec<i64>)> = (1..n / 2)
            .step_by(2)
            .map(|i| {
                (
                    [i, i + 1],
                    (2 * i + 1..=2 * i + 4).filter(|&c| c <= n).collect(),
                )
            })
            .collect();
        let families: Vec<(&[i64], &[i64])> =
            couples.iter().map(|(p, c)| (&p[..], &c[..])).collect();
        let s = store(n as usize, &families);
        for (name, ids) in [
            ("jedna", vec![n]),
            ("každá druhá", (1..=n).step_by(2).collect()),
            ("každá sedmá", (1..=n).step_by(7).collect()),
            ("všechny", (1..=n).collect::<Vec<_>>()),
        ] {
            let t = std::time::Instant::now();
            let c = s.selection_cutoff(&ids).unwrap();
            println!(
                "{name}: {:?}, částí {}, chybí {}, propojí {}, {} kB",
                t.elapsed(),
                c.part_count,
                c.missing.len(),
                c.join.len(),
                serde_json::to_string(&c).unwrap().len() / 1000
            );
        }
    }
}
