//! Kdo z rodokmenu na web patří podle příbuzenství s hlavní osobou.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::model::PersonId;
use crate::relation;
use crate::search::selection::{Expand, expand};
use crate::store::{Store, StoreError};

/// Okruh osob na webu. Počítá se při každém vytvoření webu znovu; bez hlavní osoby platí všichni.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    #[default]
    Everyone,
    /// Hlavní osoba a její předci.
    Ancestors,
    /// Předci hlavní osoby, všichni jejich potomci a ke všem partneři (bez předků partnerů).
    Family,
}

impl Scope {
    /// Osoby v okruhu, `None` = všichni.
    pub(super) fn people(
        self,
        store: &Store,
        main: Option<PersonId>,
    ) -> Result<Option<BTreeSet<PersonId>>, StoreError> {
        let Some(main) = main.filter(|_| self != Scope::Everyone) else {
            return Ok(None);
        };
        // hlavní osoba mohla být mezitím smazaná
        if store.person(main)?.is_none() {
            return Ok(None);
        }
        let mut people = BTreeSet::from([main]);
        let mut queue = vec![main];
        while let Some(id) = queue.pop() {
            // předci vedou jen přes vlastní rodiče, stejně jako ve stromech
            let (a, b) = relation::own_parents(&store.conn, id)?;
            queue.extend(a.into_iter().chain(b).filter(|&p| people.insert(p)));
        }
        if self == Scope::Family {
            expand(&store.conn, &mut people, Expand::Descendants)?;
            expand(&store.conn, &mut people, Expand::Partners)?;
        }
        Ok(Some(people))
    }
}
