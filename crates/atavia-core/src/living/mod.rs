//! Předvyplnění „žijící“ u nově přidávaného příbuzného.
//!
//! Z dat příbuzných se odhadne nejpozdější rok, kdy se nová osoba mohla narodit (rodič
//! dítěte z roku 1899 nejpozději 1887). Bylo-li by jí dnes víc let, než od kolika je
//! „žijící“ osoba podezřelá (viz [`living_limit`]), nabídne se jako nežijící. Bez použitelných
//! dat zůstane žijící: na příznaku závisí ochrana soukromí na webu a v exportech.
//!
//! Stejný odhad hledá i osoby, které už v rodokmenu jsou a „žijící“ mají omylem
//! (viz [`suspect`]).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::Hash;
use std::rc::Rc;

use rusqlite::params;

use crate::check::{CheckLimits, check_limits, living_limit};
use crate::date::{DateQualifier, GenDate};
use crate::edit::Relative;
use crate::model::{FamilyId, PersonId, Sex};
use crate::relation;
use crate::store::{Store, StoreError};

pub mod suspect;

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

/// Datovaná událost, podle které se odhaduje.
#[derive(Debug, Clone, PartialEq)]
struct Dated {
    year: i64,
    kind: String,
    date: String,
}

impl Dated {
    /// Nejstarší z událostí (`druh`, `datum`).
    fn earliest(events: impl IntoIterator<Item = (String, String)>) -> Option<Rc<Dated>> {
        events
            .into_iter()
            .filter_map(|(kind, date)| {
                let year = latest_year(&date)?;
                Some(Dated { year, kind, date })
            })
            .min_by_key(|d| d.year)
            .map(Rc::new)
    }
}

/// Nejpozdější možný rok narození a údaj, ze kterého plyne.
#[derive(Debug, Clone, PartialEq)]
struct Bound {
    year: i64,
    /// Čí je to událost (u svazku jeden z partnerů).
    person: PersonId,
    /// O kolik generací je `person` pod osobou, u které odhad začal.
    down: u32,
    event: Rc<Dated>,
}

impl Bound {
    fn shift(self, years: i64) -> Self {
        Bound {
            year: self.year + years,
            ..self
        }
    }
}

/// Přísnější z obou odhadů, při shodě první.
fn min(a: Option<Bound>, b: Option<Bound>) -> Option<Bound> {
    a.into_iter().chain(b).min_by_key(|b| b.year)
}

type Cache<K, V> = RefCell<HashMap<K, V>>;

fn cached<K: Hash + Eq + Copy, V: Clone>(
    cache: &Cache<K, V>,
    key: K,
    load: impl FnOnce() -> Result<V, StoreError>,
) -> Result<V, StoreError> {
    if let Some(v) = cache.borrow().get(&key) {
        return Ok(v.clone());
    }
    let v = load()?;
    cache.borrow_mut().insert(key, v.clone());
    Ok(v)
}

/// Odhady nad jedním stavem rodokmenu. Načtená data si pamatuje, takže se při kontrole
/// celého rodokmenu nečtou u každé osoby znovu.
pub(crate) struct Estimate<'a> {
    store: &'a Store,
    limits: CheckLimits,
    this_year: i64,
    births: Cache<PersonId, Option<Rc<Dated>>>,
    events: Cache<PersonId, Option<Rc<Dated>>>,
    unions: Cache<PersonId, Rc<Vec<FamilyId>>>,
    union_events: Cache<FamilyId, Option<Rc<Dated>>>,
    children: Cache<FamilyId, Rc<Vec<(PersonId, relation::ChildLink)>>>,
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
        let est = Estimate::new(self, check_limits());
        let born = est.relative_born_by(anchor, relative, family)?;
        let parent = matches!(
            relative,
            Relative::Parent | Relative::ParentIn { .. } | Relative::OtherParents
        );
        let dead_child = parent && !est.is_living(anchor)?;
        Ok(born.is_some_and(|b| est.is_long_ago(b.year, dead_child)))
    }
}

impl<'a> Estimate<'a> {
    pub(crate) fn new(store: &'a Store, limits: CheckLimits) -> Self {
        Estimate {
            store,
            limits,
            this_year: crate::edit::now_iso()[..4].parse().unwrap_or(0),
            births: Cache::default(),
            events: Cache::default(),
            unions: Cache::default(),
            union_events: Cache::default(),
            children: Cache::default(),
        }
    }

    /// Je osoba narozená nejpozději v roce `born` tak stará, že už nežije?
    fn is_long_ago(&self, born: i64, dead_child: bool) -> bool {
        // rodič zemřelého: odhad narození je o hodně opatrnější než skutečnost (rodič ve 12
        // letech), proto stačí nižší věk
        let less = if dead_child { DEAD_CHILD } else { 0 };
        self.this_year - born > living_limit(&self.limits) - less
    }

    fn is_living(&self, id: PersonId) -> Result<bool, StoreError> {
        Ok(self
            .store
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
    ) -> Result<Option<Bound>, StoreError> {
        let peer = |b: Option<Bound>| b.map(|b| b.shift(PEER_GAP));
        match relative {
            Relative::Parent | Relative::ParentIn { .. } | Relative::OtherParents => {
                let link = match relative {
                    Relative::ParentIn { family } => {
                        relation::link_in(&self.store.conn, family, anchor)?
                    }
                    Relative::Parent => relation::own_link(&self.store.conn, anchor)?,
                    _ => None,
                };
                let own = match relative {
                    Relative::ParentIn { .. } => link.as_ref().is_some_and(|l| l.is_primary()),
                    Relative::OtherParents => relation::others_are_own(&self.store.conn, anchor)?,
                    _ => true,
                };
                let child = self.person_born_by(anchor)?;
                // adoptivní nebo nevlastní rodič může být i o málo mladší než dítě
                let mut born = if own {
                    child.map(|b| b.shift(-self.limits.min_parent_age))
                } else {
                    peer(child)
                };
                if let Some(l) = link {
                    born = min(born, self.partner_born_by(l.family)?);
                }
                Ok(born)
            }
            Relative::Partner => {
                let born = peer(self.person_born_by(anchor)?);
                Ok(match family {
                    Some(f) => min(born, self.partner_born_by(f)?),
                    None => born,
                })
            }
            Relative::Child { family } => {
                let born = self.child_of_born_by(anchor)?;
                Ok(match family {
                    Some(f) => min(born, self.child_in_born_by(f)?),
                    None => born,
                })
            }
            Relative::Sibling => {
                let mut born = peer(self.person_born_by(anchor)?);
                if let Some(l) = relation::own_link(&self.store.conn, anchor)? {
                    born = min(born, self.child_in_born_by(l.family)?);
                }
                Ok(born)
            }
            Relative::HalfSibling { parent } => self.child_of_born_by(parent),
        }
    }

    /// Osoba, která už v rodokmenu je: podle sebe a potomků, jinak podle rodičů a sourozenců.
    fn person_born_by(&self, id: PersonId) -> Result<Option<Bound>, StoreError> {
        let born = self.born_by(id)?;
        if self.birth(id)?.is_some() {
            return Ok(born);
        }
        Ok(match relation::own_link(&self.store.conn, id)? {
            Some(l) => min(born, self.child_in_born_by(l.family)?),
            None => born,
        })
    }

    /// Dítě tohoto rodiče: nejpozději v jeho nejvyšším věku pro rodičovství.
    fn child_of_born_by(&self, parent: PersonId) -> Result<Option<Bound>, StoreError> {
        let sex: String =
            self.store
                .conn
                .query_row("SELECT sex FROM person WHERE id = ?1", [parent], |r| {
                    r.get(0)
                })?;
        let max_age = match Sex::from_code(&sex) {
            Sex::Female => self.limits.max_mother_age,
            _ => self.limits.max_father_age,
        };
        Ok(self.born_by(parent)?.map(|b| b.shift(max_age)))
    }

    /// Další dítě v rodině: podle obou rodičů a dětí, které v ní už jsou.
    fn child_in_born_by(&self, family: FamilyId) -> Result<Option<Bound>, StoreError> {
        let mut born = None;
        for p in self.family_partner_ids(family)? {
            born = min(born, self.child_of_born_by(p)?);
        }
        for (c, _) in self.family_children(family)?.iter() {
            born = min(born, self.born_by(*c)?.map(|b| b.shift(PEER_GAP)));
        }
        Ok(born)
    }

    /// Partner doplňovaný do rodiny: podle druhého partnera, svatby a společných dětí.
    fn partner_born_by(&self, family: FamilyId) -> Result<Option<Bound>, StoreError> {
        let partners = self.family_partner_ids(family)?;
        let mut born = self.union_event(family)?.map(|event| Bound {
            year: event.year - self.limits.min_parent_age,
            person: partners.first().copied().unwrap_or_default(),
            down: 0,
            event,
        });
        for p in partners {
            born = min(born, self.born_by(p)?.map(|b| b.shift(PEER_GAP)));
        }
        for (c, link) in self.family_children(family)?.iter() {
            if link.is_primary() {
                let child = self.born_by(*c)?;
                born = min(born, child.map(|b| b.shift(-self.limits.min_parent_age)));
            }
        }
        Ok(born)
    }

    /// Nejpozdější rok narození podle vlastních událostí, svateb a potomků.
    fn born_by(&self, id: PersonId) -> Result<Option<Bound>, StoreError> {
        let mut born = None;
        let mut seen = HashSet::from([id]);
        // potomek, o kolik je generací níž a kolik let před ním se `id` nejpozději narodila
        let mut queue = VecDeque::from([(id, 0, 0)]);
        while let Some((person, down, gap)) = queue.pop_front() {
            let bound = |event: Rc<Dated>, gap: i64| Bound {
                year: event.year - gap,
                person,
                down,
                event,
            };
            if let Some(e) = self.birth(person)? {
                // osoba s datem narození: její potomci už odhad nezpřesní
                born = min(born, Some(bound(e, gap)));
                continue;
            }
            // zapsaná událost (úmrtí, bydliště …): tehdy už osoba žila
            born = min(born, self.event(person)?.map(|e| bound(e, gap)));
            let gap = gap + self.limits.min_parent_age;
            for &f in self.unions(person)?.iter() {
                born = min(born, self.union_event(f)?.map(|e| bound(e, gap)));
                for (c, link) in self.family_children(f)?.iter() {
                    if seen.len() < MAX_VISITED && link.is_own(person) && seen.insert(*c) {
                        queue.push_back((*c, down + 1, gap));
                    }
                }
            }
        }
        Ok(born)
    }

    /// Nejstarší narození nebo křest.
    fn birth(&self, id: PersonId) -> Result<Option<Rc<Dated>>, StoreError> {
        cached(&self.births, id, || {
            self.earliest_event(
                "SELECT kind, date_text FROM event
                 WHERE person_id = ?1 AND kind IN ('birth', 'baptism') ORDER BY kind DESC",
                id,
            )
        })
    }

    /// Nejstarší z událostí osoby.
    fn event(&self, id: PersonId) -> Result<Option<Rc<Dated>>, StoreError> {
        cached(&self.events, id, || {
            self.earliest_event(
                "SELECT kind, date_text FROM event WHERE person_id = ?1 AND date_text <> ''",
                id,
            )
        })
    }

    /// Nejstarší z událostí svazku.
    fn union_event(&self, family: FamilyId) -> Result<Option<Rc<Dated>>, StoreError> {
        cached(&self.union_events, family, || {
            self.earliest_event(
                "SELECT kind, date_text FROM event WHERE family_id = ?1 AND date_text <> ''",
                family,
            )
        })
    }

    fn earliest_event(&self, sql: &str, id: i64) -> Result<Option<Rc<Dated>>, StoreError> {
        let mut stmt = self.store.conn.prepare_cached(sql)?;
        let events = stmt
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<(String, String)>, _>>()?;
        Ok(Dated::earliest(events))
    }

    /// Svazky osoby.
    fn unions(&self, id: PersonId) -> Result<Rc<Vec<FamilyId>>, StoreError> {
        cached(&self.unions, id, || {
            let mut stmt = self
                .store
                .conn
                .prepare_cached("SELECT id FROM family WHERE partner1 = ?1 OR partner2 = ?1")?;
            let ids = stmt.query_map([id], |r| r.get(0))?;
            Ok(Rc::new(ids.collect::<Result<_, _>>()?))
        })
    }

    fn family_partner_ids(&self, family: FamilyId) -> Result<Vec<PersonId>, StoreError> {
        let mut stmt = self.store.conn.prepare_cached(
            "SELECT p.id FROM person p JOIN family f ON p.id IN (f.partner1, f.partner2) WHERE f.id = ?1",
        )?;
        Ok(stmt
            .query_map(params![family], |r| r.get(0))?
            .collect::<Result<_, _>>()?)
    }

    /// Děti rodiny a jejich vztah k rodičům.
    fn family_children(
        &self,
        family: FamilyId,
    ) -> Result<Rc<Vec<(PersonId, relation::ChildLink)>>, StoreError> {
        cached(&self.children, family, || {
            let conn = &self.store.conn;
            let mut stmt =
                conn.prepare_cached("SELECT person_id FROM family_child WHERE family_id = ?1")?;
            let ids = stmt
                .query_map([family], |r| r.get(0))?
                .collect::<Result<Vec<PersonId>, _>>()?;
            let mut out = Vec::new();
            for c in ids {
                if let Some(link) = relation::link_in(conn, family, c)? {
                    out.push((c, link));
                }
            }
            Ok(Rc::new(out))
        })
    }
}

#[cfg(test)]
mod tests;
