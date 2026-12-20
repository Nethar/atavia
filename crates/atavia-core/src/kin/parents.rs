//! Příbuzní rodiče: mají-li otec a matka osoby společného předka, čím jsou si
//! navzájem a kdo je jejich nejbližší společný předek.

use std::collections::HashSet;

use serde::Serialize;

use super::{BloodRel, Graph, RelName, blood, relationship_name};
use crate::card::PersonRef;
use crate::model::PersonId;
use crate::store::{Store, StoreError};

/// Pokrevní příbuzenství dvou rodičů.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ParentsKinship {
    /// Čím je otec matce („bratranec“, „strýc“).
    pub father_is: String,
    /// Čím je matka otci („sestřenice“, „neteř“).
    pub mother_is: String,
    /// Nejbližší společní předci (obvykle manželský pár).
    pub common_ancestors: Vec<PersonRef>,
    /// Rodiče mají i další společné předky z jiných linií.
    pub more: bool,
}

/// Název vztahu bez strany (z otcovy / matčiny strany by tu mátlo).
fn plain(rel: BloodRel) -> String {
    relationship_name(&RelName::Blood(BloodRel { side: None, ..rel }))
}

impl Store {
    /// Jsou-li si `father` a `mother` pokrevně příbuzní, čím a přes koho.
    /// `None`, když společného předka nemají (nebo jde o tutéž osobu).
    pub fn parents_kinship(
        &self,
        father: PersonId,
        mother: PersonId,
    ) -> Result<Option<ParentsKinship>, StoreError> {
        if father == mother {
            return Ok(None);
        }
        let g = Graph::load(self)?;
        let (Some(to_father), Some(to_mother)) =
            (blood(&g, mother, father), blood(&g, father, mother))
        else {
            return Ok(None);
        };
        // další společní předci: ti, kdo nejsou nejbližšími ani jejich předky
        let a = g.ancestors(father);
        let b = g.ancestors(mother);
        let mut covered: HashSet<PersonId> = HashSet::new();
        for &c in &to_mother.common {
            covered.extend(g.ancestors(c).into_keys());
        }
        let more = a.keys().any(|p| b.contains_key(p) && !covered.contains(p));
        Ok(Some(ParentsKinship {
            father_is: plain(to_father.rel),
            mother_is: plain(to_mother.rel),
            common_ancestors: self.refs(to_mother.common)?,
            more,
        }))
    }
}
