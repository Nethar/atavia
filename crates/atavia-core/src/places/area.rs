//! Poloha místa podle názvu a jeho zařazení (obec, okres, kraj), pro krajní místa ve statistice.

use std::collections::HashMap;

use super::gazetteer::{distance, lookup, split_house_number};
use super::town::{ABOVE_TOWN, town_of};
use crate::store::{Store, StoreError};

/// Obec ze seznamu obcí musí ležet nejvýš tak daleko (km) od souřadnic místa,
/// jinak jde o jinou obec téhož jména.
const SAME_TOWN_KM: f64 = 10.0;

struct Node {
    name: String,
    kind: String,
    coords: Option<(f64, f64)>,
    parent: Option<i64>,
}

/// Místo se souřadnicemi: samo, nebo nejbližší nadřazené místo, které je má.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Spot {
    pub id: i64,
    pub lat: f64,
    pub lon: f64,
}

/// Všechna místa rodokmenu pro hledání podle názvu.
pub(crate) struct PlaceIndex {
    nodes: HashMap<i64, Node>,
    by_name: HashMap<String, i64>,
}

impl PlaceIndex {
    pub fn name(&self, id: i64) -> &str {
        self.nodes.get(&id).map_or("", |n| n.name.as_str())
    }

    /// Místo a jeho nadřazená místa od nejbližšího (bez zacyklení).
    fn chain(&self, id: i64) -> impl Iterator<Item = (i64, &Node)> {
        std::iter::successors(self.nodes.get_key_value(&id), |(_, n)| {
            self.nodes.get_key_value(&n.parent?)
        })
        .take(30)
        .map(|(id, n)| (*id, n))
    }

    /// Kde místo leží. Země, kraje a okresy se nepočítají (jejich souřadnice jsou
    /// jen střed území), ani když by z nich místo souřadnice zdědilo.
    pub fn spot(&self, name: &str) -> Option<Spot> {
        self.chain(*self.by_name.get(name)?)
            .take_while(|(_, n)| !ABOVE_TOWN.contains(&n.kind.as_str()))
            .find_map(|(id, n)| n.coords.map(|(lat, lon)| Spot { id, lat, lon }))
    }

    /// Zařazení místa od nejbližšího: obec, okres, kraj (jen co je známo). Přednost mají
    /// nadřazená místa z rodokmenu, chybějící okres a kraj doplní seznam obcí.
    pub fn area(&self, id: i64) -> Vec<String> {
        let mut towns = Vec::new();
        let (mut district, mut region) = (None, None);
        for (_, n) in self.chain(id).skip(1) {
            match n.kind.as_str() {
                "district" => district = district.or(Some(n.name.clone())),
                "region" => region = region.or(Some(n.name.clone())),
                "country" => {}
                _ => towns.push(n.name.clone()),
            }
        }
        if (district.is_none() || region.is_none())
            && let Some(at) = self.nodes.get(&id).and_then(|n| n.coords)
        {
            let hit = std::iter::once(self.name(id))
                .chain(towns.iter().map(String::as_str))
                .flat_map(|name| {
                    let base = split_house_number(name).map(|(b, _)| b);
                    [Some(name.to_owned()), base, town_of(name)]
                })
                .flatten()
                .find_map(|name| {
                    lookup(&name, usize::MAX)
                        .into_iter()
                        .map(|h| (distance(at, (h.lat, h.lon)), h))
                        .filter(|(km, _)| *km <= SAME_TOWN_KM)
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .map(|(_, h)| h)
                });
            if let Some(h) = hit {
                district = district.or(Some(h.district));
                region = region.or(Some(h.region));
            }
        }
        towns
            .into_iter()
            .chain(district)
            .chain(region)
            .filter(|s| !s.trim().is_empty())
            .collect()
    }
}

impl Store {
    pub(crate) fn place_index(&self) -> Result<PlaceIndex, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, coalesce(kind, ''), lat, lon, parent FROM place")?;
        let nodes: HashMap<i64, Node> = stmt
            .query_map([], |r| {
                let lat: Option<f64> = r.get(3)?;
                let lon: Option<f64> = r.get(4)?;
                Ok((
                    r.get(0)?,
                    Node {
                        name: r.get(1)?,
                        kind: r.get(2)?,
                        coords: lat.zip(lon),
                        parent: r.get(5)?,
                    },
                ))
            })?
            .collect::<Result<_, _>>()?;
        let by_name = nodes.iter().map(|(id, n)| (n.name.clone(), *id)).collect();
        Ok(PlaceIndex { nodes, by_name })
    }
}
