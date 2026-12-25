//! Vztah dítěte k rodičům: vlastní, adoptivní, nevlastní nebo pěstounský.
//!
//! Vztah platí pro celou rodinu (`family_child.relation`); má-li k jednomu z rodičů dítě
//! jiný (vlastní matka a otec, který dítě adoptoval), je ten rodič v `other_parent` a jeho
//! vztah v `other_relation`. Rodina, ve které je aspoň jeden vlastní rodič a ze které se
//! kreslí předci, má `relation = 'birth'`.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::model::{FamilyId, PersonId};
use crate::store::StoreError;

pub(crate) mod unverified;

pub(crate) const BIRTH: &str = "birth";

/// Dítě v rodině a jeho vztah k oběma rodičům.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ChildLink {
    pub family: FamilyId,
    pub partner1: Option<PersonId>,
    pub partner2: Option<PersonId>,
    relation: String,
    other: Option<(PersonId, String)>,
}

const LINK: &str =
    "SELECT f.id, f.partner1, f.partner2, fc.relation, fc.other_parent, fc.other_relation
     FROM family_child fc JOIN family f ON f.id = fc.family_id WHERE fc.person_id = ?1";

fn read(r: &Row) -> rusqlite::Result<ChildLink> {
    let other: Option<PersonId> = r.get(4)?;
    let other_relation: Option<String> = r.get(5)?;
    Ok(ChildLink {
        family: r.get(0)?,
        partner1: r.get(1)?,
        partner2: r.get(2)?,
        relation: r.get(3)?,
        other: other.zip(other_relation),
    })
}

impl ChildLink {
    /// Vztah dítěte k tomuto rodiči.
    pub fn of(&self, parent: PersonId) -> &str {
        match &self.other {
            Some((p, relation)) if *p == parent => relation,
            _ => &self.relation,
        }
    }

    pub fn relation(&self) -> &str {
        &self.relation
    }

    pub fn is_own(&self, parent: PersonId) -> bool {
        self.of(parent) == BIRTH
    }

    pub fn partners(&self) -> impl Iterator<Item = PersonId> + use<> {
        self.partner1.into_iter().chain(self.partner2)
    }

    /// Partneři rodiny, ale jen ti, kteří jsou vlastními rodiči.
    pub fn own_parents(&self) -> (Option<PersonId>, Option<PersonId>) {
        let own = |p: Option<PersonId>| p.filter(|&p| self.is_own(p));
        (own(self.partner1), own(self.partner2))
    }

    /// Je to rodina, ze které se kreslí předci?
    pub fn is_primary(&self) -> bool {
        self.relation == BIRTH
    }

    pub fn own_count(&self) -> usize {
        self.partners().filter(|&p| self.is_own(p)).count()
    }

    /// Má dítě v rodině vlastního i jiného než vlastního rodiče?
    pub fn is_mixed(&self) -> bool {
        self.partner1.is_some() && self.partner2.is_some() && self.own_count() == 1
    }

    pub fn set(&mut self, parent: PersonId, relation: &str) {
        let mate = self.partners().find(|&p| p != parent);
        self.other = mate.map(|m| (m, self.of(m).to_owned()));
        self.relation = relation.to_owned();
    }

    /// Zapíše vztahy. `own`: je-li některý rodič vlastní, je to rodina, ze které se
    /// kreslí předci; jinak má přednost vztah toho druhého.
    pub fn save(&self, conn: &Connection, child: PersonId, own: bool) -> Result<(), StoreError> {
        let known: Vec<PersonId> = self.partners().collect();
        let main = known
            .iter()
            .find(|&&p| self.is_own(p) == own)
            .or(known.first())
            .map_or(self.relation.as_str(), |&p| self.of(p));
        let other = known.iter().find(|&&p| self.of(p) != main);
        conn.execute(
            "UPDATE family_child SET relation = ?3, other_parent = ?4, other_relation = ?5
             WHERE family_id = ?1 AND person_id = ?2",
            params![self.family, child, main, other, other.map(|&p| self.of(p))],
        )?;
        Ok(())
    }
}

/// Všechny rodiny, ve kterých je osoba dítětem; rodina vlastních rodičů je první.
pub(crate) fn links(conn: &Connection, child: PersonId) -> Result<Vec<ChildLink>, StoreError> {
    let mut stmt = conn.prepare_cached(&format!("{LINK} ORDER BY fc.relation <> 'birth', f.id"))?;
    let rows = stmt.query_map([child], read)?.collect::<Result<_, _>>()?;
    Ok(rows)
}

/// Rodina vlastních rodičů (stačí jeden vlastní).
pub(crate) fn own_link(
    conn: &Connection,
    child: PersonId,
) -> Result<Option<ChildLink>, StoreError> {
    let mut stmt = conn.prepare_cached(&format!(
        "{LINK} AND fc.relation = 'birth' ORDER BY f.id LIMIT 1"
    ))?;
    Ok(stmt.query_row([child], read).optional()?)
}

pub(crate) fn link_in(
    conn: &Connection,
    family: FamilyId,
    child: PersonId,
) -> Result<Option<ChildLink>, StoreError> {
    let mut stmt = conn.prepare_cached(&format!("{LINK} AND f.id = ?2"))?;
    Ok(stmt.query_row([child, family], read).optional()?)
}

/// Vlastní rodiče osoby (partner1, partner2 rodiny); předci se kreslí jen přes ně.
pub(crate) fn own_parents(
    conn: &Connection,
    child: PersonId,
) -> Result<(Option<PersonId>, Option<PersonId>), StoreError> {
    Ok(own_link(conn, child)?.map_or((None, None), |l| l.own_parents()))
}

/// Budou „další rodiče“ osoby vlastní? Ano, když vlastní rodiče nemá, nebo má jen jednoho
/// a druhý je třeba adoptivní.
pub(crate) fn others_are_own(conn: &Connection, child: PersonId) -> Result<bool, StoreError> {
    Ok(own_link(conn, child)?.is_none_or(|l| l.is_mixed()))
}

/// Je u osoby zapsáno, že její (vlastní) otec je neznámý?
pub(crate) fn father_unknown(conn: &Connection, person: PersonId) -> Result<bool, StoreError> {
    let mut stmt = conn.prepare_cached("SELECT father_unknown FROM person WHERE id = ?1")?;
    Ok(stmt
        .query_row([person], |r| r.get(0))
        .optional()?
        .unwrap_or(false))
}
