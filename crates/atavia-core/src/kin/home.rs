//! Vztahy všech osob k jedné hlavní osobě (webové stránky).
//!
//! Počítá se jen z předaných osob a rodin, ne z celého rodokmenu: kdo na web nepatří,
//! nemůže být na cestě ani ovlivnit název vztahu.

use std::collections::HashMap;

use super::{
    BloodRel, Edge, Graph, Origin, Paths, RelName, Route, affinal, blood_from, link_label, link_of,
    owned_label, relationship_name,
};
use crate::model::{PersonId, Sex};

/// Krok na cestě od hlavní osoby.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HomeStep {
    pub person: PersonId,
    /// Čím je osoba té předchozí („jeho matka“); u hlavní osoby prázdné.
    pub link: String,
}

pub(crate) struct HomeRelations {
    graph: Graph,
    origin: Origin,
    blood: Paths,
    any: Paths,
}

impl HomeRelations {
    /// `families`: druh svazku, partneři a děti.
    pub fn new<'a>(
        home: PersonId,
        sex: HashMap<PersonId, Sex>,
        families: impl Iterator<Item = (&'a str, &'a [PersonId], &'a [PersonId])>,
    ) -> Self {
        let mut graph = Graph {
            sex,
            parents: HashMap::new(),
            children: HashMap::new(),
            partners: HashMap::new(),
        };
        for (kind, partners, children) in families {
            if let [a, b] = *partners {
                graph.add_partners(a, b, kind);
            }
            for &p in partners {
                for &c in children {
                    graph.add_child(p, c);
                }
            }
        }
        HomeRelations {
            origin: Origin::new(&graph, home),
            blood: graph.paths(home, Route::Blood, None),
            any: graph.paths(home, Route::Any, None),
            graph,
        }
    }

    /// Název vztahu osoby `to` k hlavní osobě a cesta od hlavní osoby k ní; `None`, když
    /// spojené nejsou nebo jde o hlavní osobu samu.
    ///
    /// `parent_label(dítě, rodič)` pojmenuje rodiče, který není vlastní („adoptivní otec“);
    /// přes takového rodiče se vztah nejmenuje, protože nejde o pokrevní příbuzenství.
    /// `full_siblings(a, b)` řekne, že jde o vlastní sourozence, i když druhý rodič chybí.
    pub fn to(
        &self,
        to: PersonId,
        parent_label: impl Fn(PersonId, PersonId) -> Option<String>,
        full_siblings: impl Fn(PersonId, PersonId) -> bool,
    ) -> Option<(Option<String>, Vec<HomeStep>)> {
        let (g, home) = (&self.graph, self.origin.id);
        if to == home {
            return None;
        }
        let blood = blood_from(g, home, &self.origin.ancestors, to);
        let paths = if blood.is_some() {
            &self.blood
        } else {
            &self.any
        };
        let path = paths.to(to)?;
        let mut own = true;
        let mut steps = vec![HomeStep {
            person: home,
            link: String::new(),
        }];
        let mut prev = home;
        for (person, edge) in path {
            let label = match edge {
                Edge::Parent => parent_label(prev, person),
                _ => None,
            };
            own &=
                label.is_none() && !(edge == Edge::Child && parent_label(person, prev).is_some());
            let label = label.unwrap_or_else(|| link_label(link_of(g, prev, person, edge)));
            steps.push(HomeStep {
                person,
                link: owned_label(&label, g.sex(prev), g.sex(person)),
            });
            prev = person;
        }
        let name = own.then(|| {
            relationship_name(&match blood {
                Some(b) => RelName::Blood(BloodRel {
                    half: b.rel.half && !full_siblings(home, to),
                    ..b.rel
                }),
                None => affinal(g, &self.origin, to).unwrap_or(RelName::Distant),
            })
        });
        Some((name, steps))
    }
}
