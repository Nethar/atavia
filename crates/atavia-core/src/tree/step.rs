//! Skok o generaci dolů ve stromu předků: na které dítě výchozí osoby má strom přejít.
//!
//! Nabízejí se jen děti, nad kterými strom předků výchozí osobu opravdu ukáže: vlastní
//! (adoptivní a svěřené dítě má předky po vlastních rodičích) a v linii po meči nebo po
//! přeslici jen děti rodiče, kterým linie pokračuje.

use std::collections::{HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use super::{Builder, TreeLine, TreeOptions};
use crate::card::PersonRef;
use crate::model::PersonId;
use crate::relation::own_link;
use crate::store::{Store, StoreError};

/// Děti výchozí osoby pro skok dolů a to, které se nabídne rovnou.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StepDown {
    pub children: Vec<PersonRef>,
    /// Dítě, které se nabídne jménem; `None`, když má uživatel vybrat sám.
    pub pick: Option<PersonId>,
    /// Osoba z `trail`, která je potomkem výchozí osoby (odkud uživatel nahoru přišel).
    pub from: Option<PersonId>,
}

impl Store {
    /// Kam ve stromu předků osoby `root` o generaci dolů. Jediné dítě se nabídne vždy.
    /// Z více dětí to, které vede k první osobě z `trail` (odkud uživatel přišel), jinak
    /// k domovské osobě, jinak k jejímu partnerovi.
    pub fn tree_step_down(
        &self,
        root: PersonId,
        trail: &[PersonId],
        line: TreeLine,
    ) -> Result<StepDown, StoreError> {
        let mut b = Builder::new(
            self,
            &TreeOptions {
                line,
                ..Default::default()
            },
        );
        // všechny vlastní děti (podle nich se pozná, odkud uživatel přišel) a z nich ty v linii
        let mut own = Vec::new();
        let mut children = Vec::new();
        for family in b.unions(root)? {
            for child in b.children(family)? {
                let Some(link) = b.own_family(child)?.filter(|l| l.family == family) else {
                    continue;
                };
                if !link.is_own(root) || own.contains(&child) {
                    continue;
                }
                own.push(child);
                for p in link.partners() {
                    b.person(p)?;
                }
                if b.line_parents(&link).contains(&root) {
                    children.push(child);
                }
            }
        }

        let mut from = None;
        let mut pick = None;
        for &target in trail {
            if let Some(child) = self.child_towards(&own, target)? {
                from = Some(target);
                pick = Some(child);
                break;
            }
        }
        if let [only] = children[..] {
            pick = Some(only);
        } else if pick.is_none() && !children.is_empty() {
            for target in self.home_and_partners(&b)? {
                pick = self.child_towards(&own, target)?;
                if pick.is_some() {
                    break;
                }
            }
        }
        Ok(StepDown {
            pick: pick.filter(|p| children.contains(p)),
            children: children
                .into_iter()
                .filter_map(|c| self.person_ref(c).transpose())
                .collect::<Result<_, _>>()?,
            from,
        })
    }

    /// Dítě z `children`, od kterého vede nejkratší cesta dolů k osobě (nebo je to ona sama).
    fn child_towards(
        &self,
        children: &[PersonId],
        target: PersonId,
    ) -> Result<Option<PersonId>, StoreError> {
        if children.is_empty() {
            return Ok(None);
        }
        let mut seen = HashSet::from([target]);
        let mut queue = VecDeque::from([target]);
        while let Some(p) = queue.pop_front() {
            if children.contains(&p) {
                return Ok(Some(p));
            }
            if let Some(link) = own_link(&self.conn, p)? {
                let (p1, p2) = link.own_parents();
                queue.extend(p1.into_iter().chain(p2).filter(|&p| seen.insert(p)));
            }
        }
        Ok(None)
    }

    /// Domovská osoba a po ní její partneři.
    fn home_and_partners(&self, b: &Builder) -> Result<Vec<PersonId>, StoreError> {
        let Some(home) = self
            .meta("home_person")?
            .and_then(|v| v.parse::<PersonId>().ok())
        else {
            return Ok(Vec::new());
        };
        let mut out = vec![home];
        for family in b.unions(home)? {
            let (p1, p2): (Option<PersonId>, Option<PersonId>) = self.conn.query_row(
                "SELECT partner1, partner2 FROM family WHERE id = ?1",
                [family],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            out.extend([p1, p2].into_iter().flatten().filter(|&p| p != home));
        }
        Ok(out)
    }
}
