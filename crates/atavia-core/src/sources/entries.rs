//! Zápisy, které už v rodokmenu jsou: citace s pramenem, stranou, výřezy a přepisem.
//! Okno „Použít zápis, který už máte“ z nich vybírá, aby se tentýž zápis z matriky
//! (třeba narození vnuka, kde je i bydliště a zaměstnání otce a děda) nemusel vkládat znovu.
//! Nahoře jsou zápisy u blízkých příbuzných dané osoby, pak naposledy použité.

use std::collections::{HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use super::{SourceId, event_people};
use crate::card::PersonRef;
use crate::model::PersonId;
use crate::store::{Store, StoreError};

/// Jak daleko se hledají příbuzní (rodič, prarodič, praprarodič, partner …).
const MAX_DISTANCE: usize = 3;
/// Nejvíc zápisů v nabídce.
const LIMIT: usize = 400;

/// Jeden zápis (citace) k převzetí.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CitationEntry {
    /// Citace, ke které se nový údaj připojí jako ke sdílenému zápisu.
    pub citation: i64,
    pub source: SourceId,
    pub page: String,
    pub url: String,
    /// Přepis zápisu nebo poznámka.
    pub note: String,
    pub images: Vec<i64>,
    /// Osoby, u kterých zápis je (u svazku oba partneři).
    pub people: Vec<PersonRef>,
    /// Druh události; `None` = citace u osoby obecně.
    pub event_kind: Option<String>,
    pub date: String,
    /// Vzdálenost nejbližší osoby zápisu od zadané osoby (0 = ona sama, 1 = rodič, dítě,
    /// partner …); `None` = není blízký příbuzný.
    pub distance: Option<u32>,
}

impl Store {
    /// Zápisy k převzetí: nejdřív u blízkých příbuzných osoby `person`, pak naposledy použité.
    /// Stejný zápis použitý u víc událostí (pramen, strana, odkaz, výřezy, přepis) je jednou.
    pub fn citation_entries(
        &self,
        person: Option<PersonId>,
    ) -> Result<Vec<CitationEntry>, StoreError> {
        let distances = match person {
            Some(p) => self.kin_distances(p)?,
            None => HashMap::new(),
        };
        type Row = (
            i64,
            Option<i64>,
            Option<PersonId>,
            SourceId,
            String,
            String,
            String,
            Option<i64>,
            Option<String>,
            String,
        );
        let rows: Vec<Row> = {
            let mut stmt = self.conn.prepare(
                "SELECT c.id, c.event_id, c.person_id, c.source_id, c.page, c.url, c.note, c.media_id,
                        e.kind, coalesce(e.date_text, '')
                 FROM citation c LEFT JOIN event e ON e.id = c.event_id
                 ORDER BY c.id DESC",
            )?;
            stmt.query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                ))
            })?
            .collect::<Result<_, _>>()?
        };
        let mut images_of = self.conn.prepare_cached(
            "SELECT media_id FROM citation_image WHERE citation_id = ?1 ORDER BY position, id",
        )?;
        let mut seen: HashMap<(SourceId, String, String, String, Vec<i64>), usize> = HashMap::new();
        let mut out: Vec<(CitationEntry, usize)> = Vec::new();
        for (order, (cid, event, owner, source, page, url, note, first, kind, date)) in
            rows.into_iter().enumerate()
        {
            let mut images: Vec<i64> = images_of
                .query_map([cid], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            if images.is_empty() {
                images.extend(first);
            }
            let people = match (event, owner) {
                (Some(e), _) => event_people(self, e)?,
                (None, Some(p)) => self.person_ref(p)?.into_iter().collect(),
                (None, None) => Vec::new(),
            };
            let distance = people
                .iter()
                .filter_map(|p| distances.get(&p.id).copied())
                .min();
            let key = (
                source,
                page.clone(),
                url.clone(),
                note.clone(),
                images.clone(),
            );
            if let Some(&i) = seen.get(&key) {
                // stejný zápis u další události: platí bližší příbuzný
                let entry = &mut out[i].0;
                entry.distance = match (entry.distance, distance) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
                continue;
            }
            seen.insert(key, out.len());
            out.push((
                CitationEntry {
                    citation: cid,
                    source,
                    page,
                    url,
                    note,
                    images,
                    people,
                    event_kind: kind,
                    date,
                    distance,
                },
                order,
            ));
        }
        // příbuzní podle vzdálenosti, ostatní od naposledy přidaných
        out.sort_by_key(|(e, order)| (e.distance.unwrap_or(u32::MAX), *order));
        Ok(out.into_iter().take(LIMIT).map(|(e, _)| e).collect())
    }

    /// Vzdálenost příbuzných od osoby po vazbách rodič–dítě a partner–partner.
    fn kin_distances(&self, person: PersonId) -> Result<HashMap<PersonId, u32>, StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT f.partner1 FROM family f JOIN family_child fc ON fc.family_id = f.id
               WHERE fc.person_id = ?1 AND f.partner1 IS NOT NULL
             UNION SELECT f.partner2 FROM family f JOIN family_child fc ON fc.family_id = f.id
               WHERE fc.person_id = ?1 AND f.partner2 IS NOT NULL
             UNION SELECT fc.person_id FROM family f JOIN family_child fc ON fc.family_id = f.id
               WHERE f.partner1 = ?1 OR f.partner2 = ?1
             UNION SELECT CASE WHEN f.partner1 = ?1 THEN f.partner2 ELSE f.partner1 END
               FROM family f WHERE (f.partner1 = ?1 AND f.partner2 IS NOT NULL)
                 OR (f.partner2 = ?1 AND f.partner1 IS NOT NULL)",
        )?;
        let mut dist = HashMap::from([(person, 0u32)]);
        let mut queue = VecDeque::from([person]);
        let mut done = HashSet::new();
        while let Some(p) = queue.pop_front() {
            let d = dist[&p];
            if d as usize >= MAX_DISTANCE || !done.insert(p) {
                continue;
            }
            let next: Vec<PersonId> = stmt
                .query_map([p], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            for n in next {
                if let std::collections::hash_map::Entry::Vacant(v) = dist.entry(n) {
                    v.insert(d + 1);
                    queue.push_back(n);
                }
            }
        }
        Ok(dist)
    }
}
