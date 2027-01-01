//! Výběr osob pro hromadné operace: rozšíření výběru o předky, potomky,
//! partnery a sourozence, nepřipojené osoby, hromadné mazání a nový rodokmen
//! z vybraných osob (oddělení rodokmenu).

use std::collections::{BTreeSet, HashMap};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::model::PersonId;
use crate::store::{Store, StoreError};

/// O koho rozšířit výběr.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Expand {
    /// Rodiče, prarodiče a další předci.
    Ancestors,
    /// Děti, vnoučata a další potomci.
    Descendants,
    Partners,
    Siblings,
}

impl Expand {
    pub(crate) fn label(self) -> String {
        match self {
            Expand::Ancestors => tr!("groups.fill_ancestors"),
            Expand::Descendants => tr!("groups.fill_descendants"),
            Expand::Partners => tr!("groups.fill_partners"),
            Expand::Siblings => tr!("groups.fill_siblings"),
        }
    }
}

/// Vazby mezi osobami pro rozšiřování výběru.
#[derive(Default)]
struct Links {
    parents: HashMap<PersonId, Vec<PersonId>>,
    children: HashMap<PersonId, Vec<PersonId>>,
    partners: HashMap<PersonId, Vec<PersonId>>,
    siblings: HashMap<PersonId, Vec<PersonId>>,
}

impl Links {
    fn load(conn: &Connection) -> Result<Self, StoreError> {
        let mut links = Links::default();
        let mut stmt = conn.prepare("SELECT id, partner1, partner2 FROM family")?;
        let families: HashMap<i64, Vec<PersonId>> = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    [r.get::<_, Option<PersonId>>(1)?, r.get(2)?],
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .map(|(id, ps)| (id, ps.into_iter().flatten().collect()))
            .collect();
        for ps in families.values() {
            if let [a, b] = ps[..] {
                links.partners.entry(a).or_default().push(b);
                links.partners.entry(b).or_default().push(a);
            }
        }
        let mut stmt = conn.prepare("SELECT family_id, person_id FROM family_child")?;
        // sourozenci jsou děti téže dvojice, i když se vzala víckrát; jinak děti téže rodiny
        let couple = |family: i64| match families.get(&family).map(Vec::as_slice) {
            Some(&[a, b]) => (a.min(b), Some(a.max(b))),
            _ => (family, None),
        };
        let mut kids: HashMap<(i64, Option<i64>), Vec<PersonId>> = HashMap::new();
        for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, PersonId>(1)?)))? {
            let (family, child) = row?;
            kids.entry(couple(family)).or_default().push(child);
            for &p in families.get(&family).into_iter().flatten() {
                links.parents.entry(child).or_default().push(p);
                links.children.entry(p).or_default().push(child);
            }
        }
        for children in kids.values() {
            for &a in children {
                for &b in children.iter().filter(|&&b| b != a) {
                    links.siblings.entry(a).or_default().push(b);
                }
            }
        }
        Ok(links)
    }
}

/// Rozšíří množinu osob o jejich příbuzné daného druhu.
pub(crate) fn expand(
    conn: &Connection,
    set: &mut BTreeSet<PersonId>,
    how: Expand,
) -> Result<(), StoreError> {
    let links = Links::load(conn)?;
    let start: Vec<PersonId> = set.iter().copied().collect();
    let step = |map: &HashMap<PersonId, Vec<PersonId>>, set: &mut BTreeSet<PersonId>, all: bool| {
        let mut queue = start.clone();
        let mut seen: BTreeSet<PersonId> = start.iter().copied().collect();
        while let Some(p) = queue.pop() {
            for &q in map.get(&p).into_iter().flatten() {
                set.insert(q);
                if all && seen.insert(q) {
                    queue.push(q);
                }
            }
        }
    };
    match how {
        Expand::Ancestors => step(&links.parents, set, true),
        Expand::Descendants => step(&links.children, set, true),
        Expand::Partners => step(&links.partners, set, false),
        Expand::Siblings => step(&links.siblings, set, false),
    }
    Ok(())
}

/// Po smazání osob odstraní rodiny, které už nic nespojují: kromě běžného
/// úklidu i rodiny bez rodičů s jediným dítětem.
fn prune(conn: &Connection) -> Result<(), StoreError> {
    crate::edit::prune_families(conn)?;
    conn.execute(
        "DELETE FROM family WHERE partner1 IS NULL AND partner2 IS NULL
           AND (SELECT count(*) FROM family_child WHERE family_id = family.id) <= 1",
        [],
    )?;
    Ok(())
}

impl Store {
    /// Výběr rozšířený o příbuzné vybraných osob.
    pub fn expand_selection(
        &self,
        selected: &[PersonId],
        how: Expand,
    ) -> Result<Vec<PersonId>, StoreError> {
        let mut set: BTreeSet<PersonId> = selected.iter().copied().collect();
        expand(&self.conn, &mut set, how)?;
        Ok(set.into_iter().collect())
    }

    /// Osoby bez jakékoli vazby na ostatní (bez rodičů, partnerů i dětí).
    pub fn unconnected_persons(&self) -> Result<Vec<PersonId>, StoreError> {
        let mut stmt = self.conn.prepare(
            // Množina připojených osob se sestaví jednou (dítě v rodině, partner v rodině
            // s druhým partnerem nebo s dětmi); dřívější dotaz s OR v poddotazu procházel
            // pro každou osobu všechny rodiny a u 50 000 osob trval sekundy.
            "WITH with_children AS (SELECT DISTINCT family_id AS id FROM family_child),
                  linked AS (
                      SELECT person_id AS id FROM family_child
                      UNION SELECT f.partner1 FROM family f
                        WHERE f.partner1 IS NOT NULL
                          AND (f.partner2 IS NOT NULL OR f.id IN with_children)
                      UNION SELECT f.partner2 FROM family f
                        WHERE f.partner2 IS NOT NULL
                          AND (f.partner1 IS NOT NULL OR f.id IN with_children))
             SELECT p.id FROM person p
             WHERE p.id NOT IN linked
             ORDER BY p.id",
        )?;
        let ids = stmt
            .query_map([], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ids)
    }

    /// Popis skupiny osob pro historii: „3 osob (Jan Novák, Marie Nováková, …)“.
    fn people_label(&self, ids: &[PersonId]) -> Result<String, StoreError> {
        let mut names = Vec::new();
        for &id in ids.iter().take(3) {
            if let Some(p) = self.person(id)? {
                let n = p.display_name();
                names.push(if n.is_empty() {
                    tr!("common.no_name")
                } else {
                    n
                });
            }
        }
        if ids.len() > 3 {
            names.push("…".into());
        }
        Ok(trn!("history.people", ids.len(), names = names.join(", ")))
    }

    /// Smaže vybrané osoby jedním krokem (jde vrátit tlačítkem Zpět).
    /// Rodiny, které tím ztratí smysl, zaniknou. Vrací počet smazaných osob.
    pub fn delete_persons(&mut self, ids: &[PersonId]) -> Result<usize, StoreError> {
        let ids: Vec<PersonId> = ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if ids.is_empty() {
            return Ok(0);
        }
        let label = tr!("history.bulk_delete", people = self.people_label(&ids)?);
        self.edit(&label, |c| {
            let mut stmt = c.prepare("DELETE FROM person WHERE id = ?1")?;
            let mut n = 0;
            for id in &ids {
                // bezdětné svazky mazané osoby zaniknou i se sňatkem (jako u jedné osoby)
                crate::edit::drop_childless_unions(c, *id, None)?;
                n += stmt.execute([id])?;
                crate::views::forget_person(c, *id)?;
            }
            prune(c)?;
            Ok(n)
        })
    }

    /// Nový rodokmen jen z vybraných osob (oddělení rodokmenu). Původní rodokmen
    /// se nemění. Vazby na nevybrané osoby, zobrazení s nimi, fotky, dokumenty a prameny,
    /// které se vybraných osob netýkají, a deník změn se do nového rodokmenu nepřenesou.
    /// Čísla osob, událostí a pramenů zůstávají (podle nich se pozná GEDCOM při spojení).
    pub fn extract(&self, keep: &[PersonId]) -> Result<Store, StoreError> {
        let keep: BTreeSet<PersonId> = keep.iter().copied().collect();
        if keep.is_empty() {
            return Err(StoreError::Invalid(tr!("search.none_selected")));
        }
        let mut conn = self.copy_to_memory()?;
        #[cfg(debug_assertions)]
        let broken_before = crate::links::broken(&conn)?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let tx = conn.transaction()?;
        tx.execute_batch("CREATE TEMP TABLE keep (id INTEGER PRIMARY KEY)")?;
        {
            let mut stmt = tx.prepare("INSERT INTO temp.keep (id) VALUES (?1)")?;
            for id in &keep {
                stmt.execute([id])?;
            }
        }
        tx.execute_batch(
            "DELETE FROM family WHERE (partner1 NOT IN (SELECT id FROM temp.keep)
                                        OR partner2 NOT IN (SELECT id FROM temp.keep))
                 AND NOT EXISTS (SELECT 1 FROM family_child WHERE family_id = family.id);
             DELETE FROM person WHERE id NOT IN (SELECT id FROM temp.keep);",
        )?;
        prune(&tx)?;
        tx.execute_batch(
            // knihy a soubory, které se k žádné vybrané osobě nevztahují, a deník změn, protože
            // v popisech kroků jsou jména ostatních
            "DELETE FROM source WHERE id NOT IN (SELECT source_id FROM citation)
                 AND id NOT IN (SELECT source_id FROM source_search);
             DELETE FROM media WHERE id NOT IN (SELECT media_id FROM media_link)
                 AND id NOT IN (SELECT portrait_media_id FROM person WHERE portrait_media_id IS NOT NULL)
                 AND id NOT IN (SELECT media_id FROM citation_image)
                 AND id NOT IN (SELECT media_id FROM citation WHERE media_id IS NOT NULL);
             DELETE FROM change_log;",
        )?;
        // zobrazení s osobami, které v novém rodokmenu nejsou
        let views: Vec<(i64, String)> = {
            let mut stmt = tx.prepare("SELECT id, data FROM tree_view")?;
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?
        };
        for (id, data) in views {
            let people = serde_json::from_str(&data)
                .map(|d| crate::views::people_in(&d))
                .unwrap_or_default();
            if people.iter().any(|p| !keep.contains(p)) {
                tx.execute("DELETE FROM tree_view WHERE id = ?1", [id])?;
            }
        }
        // zámek chrání původní rodokmen, nový začíná odemčený
        tx.execute("DELETE FROM meta WHERE key = ?1", [crate::lock::META_KEY])?;
        // zápisy jiných programů se týkaly původního souboru
        tx.execute(
            "DELETE FROM meta WHERE key IN (?1, ?2)",
            [crate::outside::STAMP_KEY, crate::outside::FOUND_KEY],
        )?;
        tx.execute_batch("DROP TABLE temp.keep;")?;
        tx.commit()?;
        #[cfg(debug_assertions)]
        crate::links::assert_kept(&conn, &broken_before, "rodokmen z výběru")?;
        Ok(Store {
            conn,
            history: Default::default(),
            // oddělená část rodokmenu chráněného heslem zůstane chráněná stejným heslem
            password: self.password.clone(),
            tracking: None,
            change_count: 0,
            read_only: false,
            locked: false,
            watch: Default::default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{PersonData, Store};

    /// Nepřipojené osoby: rodina s jediným partnerem bez dětí osobu nepřipojí,
    /// s dítětem nebo s druhým partnerem ano; dítě je připojené vždy.
    #[test]
    fn unconnected_edge_cases() {
        let mut s = Store::in_memory().unwrap();
        let ids: Vec<i64> = (0..7)
            .map(|_| s.create_person(&PersonData::default()).unwrap())
            .collect();
        let [alone, single, couple_a, couple_b, parent, child, nobody] = ids[..] else {
            unreachable!()
        };
        let c = &s.conn;
        c.execute("INSERT INTO family (id, partner1) VALUES (1, ?1)", [single])
            .unwrap();
        c.execute(
            "INSERT INTO family (id, partner1, partner2) VALUES (2, ?1, ?2)",
            [couple_a, couple_b],
        )
        .unwrap();
        c.execute("INSERT INTO family (id, partner2) VALUES (3, ?1)", [parent])
            .unwrap();
        c.execute(
            "INSERT INTO family_child (family_id, person_id) VALUES (3, ?1)",
            [child],
        )
        .unwrap();
        // rodina bez partnerů (zůstala po smazání) nesmí výsledek pokazit hodnotou NULL
        c.execute("INSERT INTO family (id) VALUES (4)", []).unwrap();
        assert_eq!(s.unconnected_persons().unwrap(), [alone, single, nobody]);
    }
}
