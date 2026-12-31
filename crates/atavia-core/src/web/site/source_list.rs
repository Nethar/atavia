//! Seznam pramenů na konci stránky osoby nebo svazku, i těch bez snímku: popis pramene se stranou
//! a odkazem jako v životopisu a k tomu údaje, které dokládá. Bere jen citace, které na kartě
//! nechalo soukromí (`scans::Blocked`).

use std::collections::{BTreeMap, HashMap};

use crate::biography::scans::cited;
use crate::card::{CardEvent, PersonRef};
use crate::model::{FamilyId, PersonId};
use crate::sources::Citation;
use crate::store::{Store, StoreError};

use super::model::{Family, Person};

pub(crate) struct ListedSource {
    pub text: String,
    pub url: String,
    /// Doložené údaje („Narození 3.3.1885“).
    pub labels: Vec<String>,
}

#[derive(Default)]
pub(crate) struct SourceLists {
    pub people: HashMap<PersonId, Vec<ListedSource>>,
    pub families: HashMap<FamilyId, Vec<ListedSource>>,
}

impl SourceLists {
    pub fn collect(
        store: &Store,
        people: &[Person],
        families: &BTreeMap<FamilyId, Family>,
    ) -> Result<Self, StoreError> {
        let mut out = Self::default();
        for p in people {
            let mut events: Vec<_> = p.card.events.iter().map(|e| (e, None)).collect();
            for u in &p.card.unions {
                events.extend(u.events.iter().map(|e| (e, u.partner.as_ref())));
            }
            let list = sources(store, events, &p.card.citations)?;
            if !list.is_empty() {
                out.people.insert(p.id(), list);
            }
        }
        for f in families.values() {
            let list = sources(store, f.events.iter().map(|e| (e, None)).collect(), &[])?;
            if !list.is_empty() {
                out.families.insert(f.id, list);
            }
        }
        Ok(out)
    }
}

fn sources<'a>(
    store: &Store,
    events: Vec<(&'a CardEvent, Option<&'a PersonRef>)>,
    general: &'a [Citation],
) -> Result<Vec<ListedSource>, StoreError> {
    let mut out: Vec<ListedSource> = Vec::new();
    for (label, c) in cited(events, general) {
        let (text, url) = store.cited_source(c)?;
        if text.is_empty() && url.is_empty() {
            continue;
        }
        match out.iter_mut().find(|s| s.text == text && s.url == url) {
            Some(s) => {
                if !s.labels.contains(&label) {
                    s.labels.push(label);
                }
            }
            None => out.push(ListedSource {
                text,
                url,
                labels: vec![label],
            }),
        }
    }
    Ok(out)
}
