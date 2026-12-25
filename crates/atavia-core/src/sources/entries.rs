//! Zápisy, které už v rodokmenu jsou: citace s pramenem, stranou, výřezy a přepisem.
//! Okno „Použít zápis, který už máte“ z nich vybírá, aby se tentýž zápis z matriky
//! (třeba narození vnuka, kde je i bydliště a povolání otce a děda) nemusel vkládat znovu.
//! Nahoře jsou zápisy u blízkých příbuzných dané osoby, pak naposledy použité.

use std::collections::HashMap;

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use super::main_images::is_strip;
use super::{ImageFrame, RecordContent, SourceId, event_people, frame::image_size, read_images};
use crate::card::PersonRef;
use crate::model::{FamilyId, PersonId};
use crate::store::{Store, StoreError};

/// Jak daleko se hledají příbuzní (rodič, prarodič, praprarodič, partner …).
const MAX_DISTANCE: u32 = 3;

/// Údaj, u kterého zápis je.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntryUse {
    pub people: Vec<PersonId>,
    /// Druh události; `None` = citace u osoby obecně.
    pub event_kind: Option<String>,
    pub date: String,
}

/// Blízký příbuzný osob, u kterých zápis vzniká.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PickKin {
    pub id: PersonId,
    pub distance: u32,
    /// Čím je („otec“); prázdné, když pro to jazyk nemá krátké jméno.
    pub name: String,
    /// Čí příbuzný to je, když je osob víc; `None` = všech stejně (společné dítě u svatby).
    pub of: Option<PersonId>,
}

/// Podle čeho se výběr z rodokmenu řadí a skupinuje po lidech.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PickContext {
    /// Osoby, u kterých zápis vzniká (u svazku oba partneři).
    pub current: Vec<PersonId>,
    /// Jejich blízcí příbuzní od nejbližších.
    pub near: Vec<PickKin>,
    /// Fotky přiřazené přímo osobám nebo sloužící jako portrét: (fotka, osoba).
    pub owners: Vec<(i64, PersonId)>,
}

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
    pub frames: Vec<ImageFrame>,
    /// Všechny osoby, u kterých zápis je (u svazku oba partneři).
    pub people: Vec<PersonRef>,
    /// Údaje, u kterých zápis je, od naposledy přidaného.
    pub uses: Vec<EntryUse>,
    /// Druh události prvního údaje; `None` = citace u osoby obecně.
    pub event_kind: Option<String>,
    pub date: String,
    /// Vzdálenost nejbližší osoby zápisu od zadané osoby (0 = ona sama, 1 = rodič, dítě,
    /// partner …); `None` = není blízký příbuzný.
    pub distance: Option<u32>,
}

impl Store {
    /// Zápisy k převzetí: nejdřív u blízkých příbuzných osoby `person`, pak naposledy použité.
    /// Stejný zápis použitý u víc událostí (pramen, strana, odkaz, výřezy, přepis) je jednou.
    /// Vrací všechny zápisy, aby v nich šlo hledat; kolik se jich vykreslí, řídí rozhraní.
    pub fn citation_entries(
        &self,
        person: Option<PersonId>,
    ) -> Result<Vec<CitationEntry>, StoreError> {
        let distances = match person {
            Some(p) => self
                .nearest_kin(p, MAX_DISTANCE)?
                .into_iter()
                .map(|k| (k.id, k.distance))
                .chain([(p, 0)])
                .collect(),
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
        let mut seen: HashMap<RecordContent, usize> = HashMap::new();
        let mut out: Vec<(CitationEntry, usize)> = Vec::new();
        for (order, (cid, event, owner, source, page, url, note, first, kind, date)) in
            rows.into_iter().enumerate()
        {
            let (images, frames) = read_images(&self.conn, cid, first)?;
            let people = match (event, owner) {
                (Some(e), _) => event_people(self, e)?,
                (None, Some(p)) => self.person_ref(p)?.into_iter().collect(),
                (None, None) => Vec::new(),
            };
            let distance = people
                .iter()
                .filter_map(|p| distances.get(&p.id).copied())
                .min();
            let used = EntryUse {
                people: people.iter().map(|p| p.id).collect(),
                event_kind: kind.clone(),
                date: date.clone(),
            };
            let key = RecordContent {
                source,
                page: page.clone(),
                url: url.clone(),
                note: note.clone(),
                images: images.clone(),
                frames: frames.clone(),
            };
            if let Some(&i) = seen.get(&key) {
                // stejný zápis u další události: platí bližší příbuzný
                let entry = &mut out[i].0;
                entry.distance = match (entry.distance, distance) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
                entry.uses.push(used);
                for p in people {
                    if !entry.people.iter().any(|x| x.id == p.id) {
                        entry.people.push(p);
                    }
                }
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
                    frames,
                    people,
                    uses: vec![used],
                    event_kind: kind,
                    date,
                    distance,
                },
                order,
            ));
        }
        // příbuzní podle vzdálenosti, ostatní od naposledy přidaných
        out.sort_by_key(|(e, order)| (e.distance.unwrap_or(u32::MAX), *order));
        Ok(out.into_iter().map(|(e, _)| e).collect())
    }

    /// Osoby zápisu, jejich příbuzní a fotky přiřazené lidem, aby šel výběr z rodokmenu
    /// seřadit po lidech. U události svazku se osoby poznají z rodiny `family`.
    pub fn pick_context(
        &self,
        people: &[PersonId],
        family: Option<FamilyId>,
    ) -> Result<PickContext, StoreError> {
        let mut current = people.to_vec();
        if let Some(f) = family {
            let partners: Option<(Option<PersonId>, Option<PersonId>)> = self
                .conn
                .query_row(
                    "SELECT partner1, partner2 FROM family WHERE id = ?1",
                    [f],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let (a, b) = partners.unwrap_or_default();
            for p in [a, b].into_iter().flatten() {
                if !current.contains(&p) {
                    current.push(p);
                }
            }
        }
        let mut near: Vec<PickKin> = Vec::new();
        for &p in &current {
            for k in self.nearest_kin(p, MAX_DISTANCE)? {
                if current.contains(&k.id) {
                    continue;
                }
                let kin = PickKin {
                    id: k.id,
                    distance: k.distance,
                    name: k.name,
                    of: (current.len() > 1).then_some(p),
                };
                match near.iter_mut().find(|x| x.id == kin.id) {
                    None => near.push(kin),
                    Some(x) if kin.distance < x.distance => *x = kin,
                    Some(x) if kin.distance == x.distance && kin.name == x.name => x.of = None,
                    Some(_) => {}
                }
            }
        }
        near.sort_by_key(|k| k.distance);
        let mut stmt = self.conn.prepare(
            "SELECT media_id, person_id FROM media_link
             UNION SELECT portrait_media_id, id FROM person WHERE portrait_media_id IS NOT NULL",
        )?;
        let owners = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(PickContext {
            current,
            near,
            owners,
        })
    }

    /// Které z fotek jsou jen výřez zápisu (nízký a dlouhý), ne celá stránka.
    pub fn clipping_images(&self, media: &[i64]) -> Result<Vec<i64>, StoreError> {
        let mut out = Vec::new();
        for &id in media {
            if image_size(&self.conn, id)?.is_some_and(is_strip) {
                out.push(id);
            }
        }
        Ok(out)
    }
}
