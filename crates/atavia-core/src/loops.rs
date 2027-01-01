//! Smyčky v rodokmenu: osoba, která by byla sama sobě předkem. Úprava, která by novou smyčku
//! vytvořila, se odmítne; smyčka, která už v rodokmenu je (třeba z importu), jiným úpravám
//! nebrání a najde ji kontrola rodokmenu.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use rusqlite::Connection;

use crate::edit::is_ancestor;
use crate::kin::Relationship;
use crate::model::PersonId;
use crate::store::{Store, StoreError};

/// Vazba dítě – rodič.
pub(crate) type ParentLink = (PersonId, PersonId);

/// Nejvíc jmen ve výpisu smyčky, aby hláška zůstala krátká i u dlouhé.
const SHOWN: usize = 4;

/// Nejvíc generací, u kterých se předek pojmenuje („děd“); dál stačí „předek“.
const NAMED_GENERATIONS: usize = 4;

/// Vazby dítě – rodič, ve kterých je některá z osob `ids`.
pub(crate) fn links_of(
    conn: &Connection,
    ids: &[PersonId],
) -> Result<HashSet<ParentLink>, StoreError> {
    let mut out = HashSet::new();
    let mut as_child = conn.prepare_cached(
        "SELECT fc.person_id, f.partner1, f.partner2
         FROM family_child fc JOIN family f ON f.id = fc.family_id WHERE fc.person_id = ?1",
    )?;
    let mut as_parent = conn.prepare_cached(
        "SELECT fc.person_id, f.partner1, f.partner2
         FROM family f JOIN family_child fc ON f.id = fc.family_id
         WHERE f.partner1 = ?1 OR f.partner2 = ?1",
    )?;
    for id in ids {
        for stmt in [&mut as_child, &mut as_parent] {
            let rows = stmt.query_map([id], |r| {
                Ok((
                    r.get::<_, PersonId>(0)?,
                    [r.get::<_, Option<i64>>(1)?, r.get::<_, Option<i64>>(2)?],
                ))
            })?;
            for row in rows {
                let (child, parents) = row?;
                out.extend(parents.into_iter().flatten().map(|p| (child, p)));
            }
        }
    }
    Ok(out)
}

/// Odmítne úpravu, která přidala vazbu uzavírající smyčku. `before` jsou vazby osob `ids`
/// před úpravou; nalezená vazba se uloží do `found`, aby ji šlo po vrácení úpravy popsat.
pub(crate) fn refuse_new(
    conn: &Connection,
    ids: &[PersonId],
    before: &HashSet<ParentLink>,
    found: &mut Option<ParentLink>,
) -> Result<(), StoreError> {
    let mut added: Vec<ParentLink> = links_of(conn, ids)?.difference(before).copied().collect();
    added.sort_unstable();
    for (child, parent) in added {
        if child == parent || is_ancestor(conn, child, parent)? {
            *found = Some((child, parent));
            return Err(StoreError::Invalid(tr!("edit.cycle")));
        }
    }
    Ok(())
}

impl Store {
    /// Proč `parent` nemůže být rodičem osoby `child`, která je jeho předkem.
    pub(crate) fn loop_message(&self, (child, parent): ParentLink) -> Result<String, StoreError> {
        if child == parent {
            return Ok(tr!("edit.own_parent"));
        }
        let (Some(c), Some(p)) = (self.person_ref(child)?, self.person_ref(parent)?) else {
            return Ok(tr!("edit.cycle"));
        };
        let kin = self
            .relationship(parent, child)?
            .filter(is_near_ancestor)
            .map(|r| format!(" ({})", r.name))
            .unwrap_or_default();
        Ok(trs!(
            "edit.cycle_parent",
            Some(p.sex),
            parent = crate::check::name(&p),
            child = crate::check::name(&c),
            kin = kin
        ))
    }

    /// Chyba úpravy; u nové smyčky s popisem, kde by vznikla.
    pub(crate) fn explain_loop(&self, error: StoreError, found: Option<ParentLink>) -> StoreError {
        match found.map(|link| self.loop_message(link)) {
            Some(Ok(message)) => StoreError::Invalid(message),
            _ => error,
        }
    }

    /// Odmítne sloučení osob, z nichž jedna je předkem druhé: vznikla by smyčka.
    /// Jsou-li ve smyčce už teď, sloučit jdou.
    pub(crate) fn ensure_mergeable(&self, a: PersonId, b: PersonId) -> Result<(), StoreError> {
        let (older, younger) = match (
            is_ancestor(&self.conn, a, b)?,
            is_ancestor(&self.conn, b, a)?,
        ) {
            (true, false) => (a, b),
            (false, true) => (b, a),
            _ => return Ok(()),
        };
        let name = |id| -> Result<String, StoreError> {
            Ok(self
                .person_ref(id)?
                .map(|r| crate::check::name(&r))
                .unwrap_or_default())
        };
        Err(StoreError::Invalid(tr!(
            "merge.ancestor",
            ancestor = name(older)?,
            descendant = name(younger)?
        )))
    }
}

/// Vede cesta jen přes rodiče a je předek tak blízko, že má krátké jméno?
fn is_near_ancestor(r: &Relationship) -> bool {
    let steps = r.path.len().saturating_sub(1);
    (1..=NAMED_GENERATIONS).contains(&steps)
        && r.path.iter().skip(1).all(|s| s.edge == "parent")
        && !r.name.contains('(')
}

/// Smyčka v rodokmenu, jak ji popíše kontrola.
#[derive(Debug, PartialEq)]
pub(crate) enum Loop {
    /// Nejpodezřelejší vazba: rodič se narodil po dítěti.
    Link { child: PersonId, parent: PersonId },
    /// Data nic neprozradí: osoby nejkratší smyčky po sobě (každá další je rodič předchozí).
    People(Vec<PersonId>),
}

/// Smyčky v rodokmenu, každá jednou; propletené smyčky se hlásí jako jedna.
/// `gap` řekne, o kolik je rodič mladší než dítě (`None`, když to není jisté).
pub(crate) fn find_loops(
    parents_of: &HashMap<PersonId, Vec<PersonId>>,
    gap: impl Fn(PersonId, PersonId) -> Option<i64>,
) -> Vec<Loop> {
    // Nejdřív odpadnou osoby, které ve smyčce být nemohou: bez rodičů, pak bez dětí.
    let mut parents: BTreeMap<PersonId, BTreeSet<PersonId>> = BTreeMap::new();
    for (&c, ps) in parents_of {
        parents.entry(c).or_default().extend(ps);
    }
    for _ in 0..2 {
        parents = reversed(&without_leaves(parents));
    }

    let mut out = Vec::new();
    let mut done: HashSet<PersonId> = HashSet::new();
    let children = reversed(&parents);
    for &start in parents.keys() {
        if done.contains(&start) {
            continue;
        }
        let up = reach(&parents, start);
        if !up.contains(&start) {
            continue;
        }
        let down = reach(&children, start);
        let members: BTreeSet<PersonId> = up.intersection(&down).copied().collect();
        done.extend(&members);
        let suspect = members
            .iter()
            .flat_map(|&c| parents[&c].iter().map(move |&p| (c, p)))
            .filter(|(_, p)| members.contains(p))
            .filter_map(|(c, p)| gap(c, p).map(|g| (g, c, p)))
            .max_by_key(|&(g, c, p)| (g, std::cmp::Reverse((c, p))));
        out.push(match suspect {
            Some((_, child, parent)) => Loop::Link { child, parent },
            None => Loop::People(shortest(&parents, start)),
        });
    }
    out
}

type Edges = BTreeMap<PersonId, BTreeSet<PersonId>>;

fn reversed(edges: &Edges) -> Edges {
    let mut out = Edges::new();
    for (&from, tos) in edges {
        for &to in tos {
            out.entry(to).or_default().insert(from);
        }
    }
    out
}

/// Postupně odebere osoby, ze kterých žádná vazba nevede.
fn without_leaves(mut edges: Edges) -> Edges {
    let back = reversed(&edges);
    let mut queue: Vec<PersonId> = back
        .keys()
        .filter(|id| !edges.contains_key(id))
        .copied()
        .collect();
    while let Some(leaf) = queue.pop() {
        for from in back.get(&leaf).into_iter().flatten() {
            if let Some(tos) = edges.get_mut(from) {
                tos.remove(&leaf);
                if tos.is_empty() {
                    edges.remove(from);
                    queue.push(*from);
                }
            }
        }
    }
    edges
}

/// Osoby, ke kterým se z `start` dá po vazbách dojít (on sám, jen je-li ve smyčce).
fn reach(edges: &Edges, start: PersonId) -> BTreeSet<PersonId> {
    let mut seen = BTreeSet::new();
    let mut queue = vec![start];
    while let Some(id) = queue.pop() {
        for &to in edges.get(&id).into_iter().flatten() {
            if seen.insert(to) {
                queue.push(to);
            }
        }
    }
    seen
}

/// Nejkratší smyčka přes osobu `start`, od ní po rodičích.
fn shortest(parents: &Edges, start: PersonId) -> Vec<PersonId> {
    let mut from: HashMap<PersonId, PersonId> = HashMap::new();
    let mut queue = VecDeque::from([start]);
    while let Some(id) = queue.pop_front() {
        for &p in parents.get(&id).into_iter().flatten() {
            if p == start {
                let mut path = vec![id];
                while let Some(&prev) = path
                    .last()
                    .filter(|&&l| l != start)
                    .and_then(|l| from.get(l))
                {
                    path.push(prev);
                }
                path.reverse();
                return path;
            }
            if let std::collections::hash_map::Entry::Vacant(e) = from.entry(p) {
                e.insert(id);
                queue.push_back(p);
            }
        }
    }
    vec![start]
}

/// Popis smyčky bez podezřelé vazby: pár jmen, u dlouhé smyčky s celkovým počtem.
pub(crate) fn people_message(ids: &[PersonId], name: impl Fn(PersonId) -> String) -> String {
    let names = |n: usize| {
        ids.iter()
            .take(n)
            .map(|&id| name(id))
            .collect::<Vec<_>>()
            .join(", ")
    };
    match ids.len() {
        1 => tr!("edit.own_parent"),
        n if n <= SHOWN => tr!("check.cycle", names = names(n)),
        n => tr!("check.cycle_long", names = names(SHOWN - 1), n = n),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(links: &[ParentLink]) -> HashMap<PersonId, Vec<PersonId>> {
        let mut m: HashMap<PersonId, Vec<PersonId>> = HashMap::new();
        for &(c, p) in links {
            m.entry(c).or_default().push(p);
        }
        m
    }

    #[test]
    fn marriage_of_relatives_is_not_a_loop() {
        // 5 má za rodiče 3 a 4, děti sourozenců 2 a 6 se společným otcem 1
        let t = tree(&[(5, 3), (5, 4), (3, 2), (4, 6), (2, 1), (6, 1)]);
        assert!(find_loops(&t, |_, _| None).is_empty());
    }

    #[test]
    fn undated_loop_is_listed_once_in_order() {
        // smyčka 1 → 2 → 3 → 1, k ní předek 9 a potomek 8
        let t = tree(&[(1, 2), (2, 3), (3, 1), (3, 9), (8, 1)]);
        assert_eq!(
            find_loops(&t, |_, _| None),
            vec![Loop::People(vec![1, 2, 3])]
        );
    }

    #[test]
    fn tangled_loops_give_one_most_suspicious_link() {
        let t = tree(&[(1, 2), (2, 3), (3, 1), (2, 4), (4, 1), (7, 7)]);
        let gap = |c, p| match (c, p) {
            (3, 1) => Some(10),
            (4, 1) => Some(60),
            _ => None,
        };
        assert_eq!(
            find_loops(&t, gap),
            vec![
                Loop::Link {
                    child: 4,
                    parent: 1
                },
                Loop::People(vec![7])
            ]
        );
    }

    #[test]
    fn long_loop_has_a_short_message() {
        let ids: Vec<PersonId> = (1..=50).collect();
        let m = people_message(&ids, |id| format!("Osoba{id}"));
        assert!(m.contains("Osoba3") && !m.contains("Osoba4"), "{m}");
        assert!(m.contains("50"), "{m}");
    }
}
