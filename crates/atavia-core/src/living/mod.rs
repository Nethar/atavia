//! Předvyplnění „žijící“ u nově přidávaného příbuzného.
//!
//! Z dat příbuzných se odhadne nejpozdější rok, kdy se nová osoba mohla narodit (rodič
//! dítěte z roku 1899 nejpozději 1887). Bylo-li by jí dnes víc let, než od kolika je
//! „žijící“ osoba podezřelá (viz [`living_limit`]), nabídne se jako nežijící. Bez použitelných
//! dat zůstane žijící: na příznaku závisí ochrana soukromí na webu a v exportech.

use std::collections::{HashSet, VecDeque};

use rusqlite::params;

use crate::check::{CheckLimits, check_limits, living_limit};
use crate::date::{DateQualifier, GenDate};
use crate::edit::Relative;
use crate::model::{FamilyId, PersonId, Sex};
use crate::relation;
use crate::store::{Store, StoreError};

/// O kolik let bývá partner nebo sourozenec nejvýš mladší.
const PEER_GAP: i64 = 25;
/// O kolik let nižší věk stačí u rodiče někoho, kdo už nežije.
const DEAD_CHILD: i64 = 10;
/// Kolik potomků se nejvýš projde (u dávných předků jich mohou být tisíce).
const MAX_VISITED: usize = 500;

/// Rok, do kterého událost s tímto datem určitě nastala (u období její začátek).
fn latest_year(text: &str) -> Option<i64> {
    let year = match GenDate::parse_legacy(text)? {
        GenDate::Single { date, qualifier } => match qualifier {
            DateQualifier::After => return None,
            DateQualifier::About | DateQualifier::Estimated => date.year + 10,
            _ => date.year,
        },
        GenDate::Between { to, .. } => to.year,
        GenDate::Period { from, to } => from.or(to)?.year,
        GenDate::Text(_) => return None,
    };
    Some(i64::from(year))
}

fn min(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    a.into_iter().chain(b).min()
}

impl Store {
    /// Je nová osoba připojená jako `relative` k osobě `anchor` podle dat příbuzných tak
    /// stará, že už nežije? `family` je svazek, do kterého se doplňuje partner.
    pub fn relative_lived_long_ago(
        &self,
        anchor: PersonId,
        relative: Relative,
        family: Option<FamilyId>,
    ) -> Result<bool, StoreError> {
        let limits = check_limits();
        let this_year: i64 = crate::edit::now_iso()[..4].parse().unwrap_or(0);
        let born = self.relative_born_by(anchor, relative, family, &limits)?;
        // rodič zemřelého: odhad narození je o hodně opatrnější než skutečnost (rodič ve 12
        // letech), proto stačí nižší věk
        let parent = matches!(
            relative,
            Relative::Parent | Relative::ParentIn { .. } | Relative::OtherParents
        );
        let limit = if parent && !self.is_living(anchor)? {
            living_limit(&limits) - DEAD_CHILD
        } else {
            living_limit(&limits)
        };
        Ok(born.is_some_and(|y| this_year - y > limit))
    }

    fn is_living(&self, id: PersonId) -> Result<bool, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT living FROM person WHERE id = ?1", [id], |r| {
                r.get(0)
            })?)
    }

    /// Nejpozdější rok narození nové osoby; `None` = z dat příbuzných nejde určit.
    fn relative_born_by(
        &self,
        anchor: PersonId,
        relative: Relative,
        family: Option<FamilyId>,
        limits: &CheckLimits,
    ) -> Result<Option<i64>, StoreError> {
        let peer = |y: Option<i64>| y.map(|y| y + PEER_GAP);
        match relative {
            Relative::Parent | Relative::ParentIn { .. } | Relative::OtherParents => {
                let link = match relative {
                    Relative::ParentIn { family } => relation::link_in(&self.conn, family, anchor)?,
                    Relative::Parent => relation::own_link(&self.conn, anchor)?,
                    _ => None,
                };
                let own = match relative {
                    Relative::ParentIn { .. } => link.as_ref().is_some_and(|l| l.is_primary()),
                    Relative::OtherParents => relation::others_are_own(&self.conn, anchor)?,
                    _ => true,
                };
                let child = self.person_born_by(anchor, limits)?;
                // adoptivní nebo nevlastní rodič může být i o málo mladší než dítě
                let mut born = if own {
                    child.map(|y| y - limits.min_parent_age)
                } else {
                    peer(child)
                };
                if let Some(l) = link {
                    born = min(born, self.partner_born_by(l.family, limits)?);
                }
                Ok(born)
            }
            Relative::Partner => {
                let born = peer(self.person_born_by(anchor, limits)?);
                Ok(match family {
                    Some(f) => min(born, self.partner_born_by(f, limits)?),
                    None => born,
                })
            }
            Relative::Child { family } => {
                let born = self.child_of_born_by(anchor, limits)?;
                Ok(match family {
                    Some(f) => min(born, self.child_in_born_by(f, limits)?),
                    None => born,
                })
            }
            Relative::Sibling => {
                let mut born = peer(self.person_born_by(anchor, limits)?);
                if let Some(l) = relation::own_link(&self.conn, anchor)? {
                    born = min(born, self.child_in_born_by(l.family, limits)?);
                }
                Ok(born)
            }
            Relative::HalfSibling { parent } => self.child_of_born_by(parent, limits),
        }
    }

    /// Osoba, která už v rodokmenu je: podle sebe a potomků, jinak podle rodičů a sourozenců.
    fn person_born_by(
        &self,
        id: PersonId,
        limits: &CheckLimits,
    ) -> Result<Option<i64>, StoreError> {
        let born = self.born_by(id, limits)?;
        if self.birth_year(id)?.is_some() {
            return Ok(born);
        }
        Ok(match relation::own_link(&self.conn, id)? {
            Some(l) => min(born, self.child_in_born_by(l.family, limits)?),
            None => born,
        })
    }

    /// Dítě tohoto rodiče: nejpozději v jeho nejvyšším věku pro rodičovství.
    fn child_of_born_by(
        &self,
        parent: PersonId,
        limits: &CheckLimits,
    ) -> Result<Option<i64>, StoreError> {
        let sex: String =
            self.conn
                .query_row("SELECT sex FROM person WHERE id = ?1", [parent], |r| {
                    r.get(0)
                })?;
        let max_age = match Sex::from_code(&sex) {
            Sex::Female => limits.max_mother_age,
            _ => limits.max_father_age,
        };
        Ok(self.born_by(parent, limits)?.map(|y| y + max_age))
    }

    /// Další dítě v rodině: podle obou rodičů a dětí, které v ní už jsou.
    fn child_in_born_by(
        &self,
        family: FamilyId,
        limits: &CheckLimits,
    ) -> Result<Option<i64>, StoreError> {
        let mut born = None;
        for p in self.family_partner_ids(family)? {
            born = min(born, self.child_of_born_by(p, limits)?);
        }
        for c in self.family_child_ids(family)? {
            born = min(born, self.born_by(c, limits)?.map(|y| y + PEER_GAP));
        }
        Ok(born)
    }

    /// Partner doplňovaný do rodiny: podle druhého partnera, svatby a společných dětí.
    fn partner_born_by(
        &self,
        family: FamilyId,
        limits: &CheckLimits,
    ) -> Result<Option<i64>, StoreError> {
        let mut born = self
            .event_year("family_id", family)?
            .map(|y| y - limits.min_parent_age);
        for p in self.family_partner_ids(family)? {
            born = min(born, self.born_by(p, limits)?.map(|y| y + PEER_GAP));
        }
        for c in self.family_child_ids(family)? {
            if relation::link_in(&self.conn, family, c)?.is_some_and(|l| l.is_primary()) {
                let child = self.born_by(c, limits)?;
                born = min(born, child.map(|y| y - limits.min_parent_age));
            }
        }
        Ok(born)
    }

    /// Nejpozdější rok narození podle vlastních událostí, svateb a potomků.
    fn born_by(&self, id: PersonId, limits: &CheckLimits) -> Result<Option<i64>, StoreError> {
        let mut born = None;
        let mut seen = HashSet::from([id]);
        // potomek a kolik let před ním se `id` nejpozději narodila
        let mut queue = VecDeque::from([(id, 0)]);
        while let Some((person, gap)) = queue.pop_front() {
            if let Some(y) = self.birth_year(person)? {
                // osoba s datem narození: její potomci už odhad nezpřesní
                born = min(born, Some(y - gap));
                continue;
            }
            // zapsaná událost (úmrtí, bydliště …): tehdy už osoba žila
            born = min(born, self.event_year("person_id", person)?.map(|y| y - gap));
            let gap = gap + limits.min_parent_age;
            let mut stmt = self
                .conn
                .prepare_cached("SELECT id FROM family WHERE partner1 = ?1 OR partner2 = ?1")?;
            let families = stmt
                .query_map([person], |r| r.get(0))?
                .collect::<Result<Vec<FamilyId>, _>>()?;
            for f in families {
                born = min(born, self.event_year("family_id", f)?.map(|y| y - gap));
                for c in self.family_child_ids(f)? {
                    if seen.len() < MAX_VISITED
                        && relation::link_in(&self.conn, f, c)?.is_some_and(|l| l.is_own(person))
                        && seen.insert(c)
                    {
                        queue.push_back((c, gap));
                    }
                }
            }
        }
        Ok(born)
    }

    /// Nejpozdější rok narození podle data narození nebo křtu.
    fn birth_year(&self, id: PersonId) -> Result<Option<i64>, StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT date_text FROM event WHERE person_id = ?1 AND kind IN ('birth', 'baptism')",
        )?;
        let dates = stmt
            .query_map([id], |r| r.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
        Ok(dates.iter().filter_map(|d| latest_year(d)).min())
    }

    /// Nejstarší z událostí osoby (`person_id`) nebo svazku (`family_id`).
    fn event_year(&self, column: &str, id: i64) -> Result<Option<i64>, StoreError> {
        let mut stmt = self.conn.prepare_cached(&format!(
            "SELECT date_text FROM event WHERE {column} = ?1 AND date_text <> ''"
        ))?;
        let dates = stmt
            .query_map([id], |r| r.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
        Ok(dates.iter().filter_map(|d| latest_year(d)).min())
    }

    fn family_partner_ids(&self, family: FamilyId) -> Result<Vec<PersonId>, StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT p.id FROM person p JOIN family f ON p.id IN (f.partner1, f.partner2) WHERE f.id = ?1",
        )?;
        Ok(stmt
            .query_map(params![family], |r| r.get(0))?
            .collect::<Result<_, _>>()?)
    }

    fn family_child_ids(&self, family: FamilyId) -> Result<Vec<PersonId>, StoreError> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT person_id FROM family_child WHERE family_id = ?1")?;
        Ok(stmt
            .query_map([family], |r| r.get(0))?
            .collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests;
