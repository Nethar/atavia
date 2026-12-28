//! Vějířový graf předků: předkové vybrané osoby očíslovaní podle Kekuleho
//! (osoba 1, otec 2, matka 3, otcův otec 4 …), jak je vějíř rozkládá do
//! mezikruží. Geometrii a kreslení dělá uživatelské rozhraní.

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use crate::card::PersonRef;
use crate::model::{PersonId, Sex};
use crate::store::{Store, StoreError};

/// Nejvíc generací předků, které vějíř ukáže.
pub const MAX_GENERATIONS: u32 = 15;

/// Jedna výseč vějíře.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FanSlot {
    /// Kekuleho číslo: osoba 1, rodiče osoby `n` jsou `2n` (otec) a `2n + 1` (matka).
    pub number: u32,
    pub person: PersonRef,
    pub given: String,
    pub surname: String,
    /// Země narození (nadřazené místo druhu „země“, jinak poslední část názvu místa).
    pub country: Option<String>,
    /// Osoba má zapsané rodiče (u poslední generace: vějíř by šel rozšířit).
    pub has_parents: bool,
    /// Osoba má zapsáno „otec neznámý“ (výseč otce to napíše).
    pub father_unknown: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FanChart {
    pub root: PersonId,
    /// Počet generací předků (bez osoby samotné).
    pub generations: u32,
    /// Kolik generací předků je zapsaných (nejvýš `MAX_GENERATIONS`).
    pub total: u32,
    /// Obsazené výseče podle Kekuleho čísla vzestupně.
    pub slots: Vec<FanSlot>,
}

impl Store {
    /// Předkové osoby do `generations` generací (1 = rodiče) pro vějířový graf.
    /// Vrací `None`, když osoba neexistuje.
    pub fn fan_chart(
        &self,
        root: PersonId,
        generations: u32,
    ) -> Result<Option<FanChart>, StoreError> {
        let generations = generations.clamp(1, MAX_GENERATIONS);
        let Some(person) = self.person_ref(root)? else {
            return Ok(None);
        };
        let mut slots = Vec::new();
        // (číslo, osoba, generace)
        let mut queue = std::collections::VecDeque::from([(1u32, person, 0u32)]);
        while let Some((number, person, gen_)) = queue.pop_front() {
            let (father, mother) = self.fan_parents(person.id)?;
            let has_parents = father.is_some() || mother.is_some();
            let (given, surname) = self.fan_name(person.id)?;
            let country = self.birth_country(person.id)?;
            if gen_ < generations {
                for (k, p) in [(0, father), (1, mother)] {
                    if let Some(p) = p
                        && let Some(r) = self.person_ref(p)?
                    {
                        queue.push_back((number * 2 + k, r, gen_ + 1));
                    }
                }
            }
            let father_unknown = crate::relation::father_unknown(&self.conn, person.id)?;
            slots.push(FanSlot {
                number,
                person,
                given,
                surname,
                country,
                has_parents,
                father_unknown,
            });
        }
        slots.sort_by_key(|s| s.number);
        Ok(Some(FanChart {
            root,
            generations,
            total: self.fan_depth(root)?,
            slots,
        }))
    }

    /// Kolik generací předků má osoba. Vějíř ukazuje i opakované předky na všech jejich
    /// místech, rozhoduje proto nejdelší cesta. Každá osoba je v generaci jen jednou,
    /// takže ani velká ztráta předků průchod nezdrží.
    fn fan_depth(&self, root: PersonId) -> Result<u32, StoreError> {
        let mut generation = std::collections::BTreeSet::from([root]);
        for depth in 0..MAX_GENERATIONS {
            let mut next = std::collections::BTreeSet::new();
            let mut unknown = false;
            for &person in &generation {
                let (p1, p2) = crate::relation::own_parents(&self.conn, person)?;
                next.extend(p1.into_iter().chain(p2));
                unknown |= crate::relation::father_unknown(&self.conn, person)?;
            }
            if next.is_empty() {
                // i výseč „otec neznámý“ zabere generaci
                return Ok(depth + u32::from(unknown));
            }
            generation = next;
        }
        Ok(MAX_GENERATIONS)
    }

    /// Otec a matka z rodiny vlastních rodičů (adoptivní nejsou předci). Pohlaví rozhoduje; když chybí,
    /// otec bývá partner1 a matka partner2.
    pub(crate) fn fan_parents(
        &self,
        child: PersonId,
    ) -> Result<(Option<PersonId>, Option<PersonId>), StoreError> {
        let (p1, p2) = crate::relation::own_parents(&self.conn, child)?;
        let sex = |p: Option<PersonId>| -> Result<Option<Sex>, StoreError> {
            Ok(match p {
                Some(p) => self.person_ref(p)?.map(|r| r.sex),
                None => None,
            })
        };
        let (s1, s2) = (sex(p1)?, sex(p2)?);
        if s1 == Some(Sex::Female) || s2 == Some(Sex::Male) {
            Ok((p2, p1))
        } else {
            Ok((p1, p2))
        }
    }

    /// Jméno a příjmení podle volby Jména žen (bez příjmení první jiné, které osoba má).
    fn fan_name(&self, id: PersonId) -> Result<(String, String), StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT given, surname, kind FROM person_name WHERE person_id = ?1
             ORDER BY kind <> 'primary', position",
        )?;
        let rows = stmt
            .query_map([id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let given = rows
            .iter()
            .map(|r| r.0.trim())
            .find(|g| !g.is_empty())
            .unwrap_or_default();
        let surname = rows
            .iter()
            .map(|r| r.1.trim())
            .find(|s| !s.is_empty())
            .unwrap_or_default();
        let birth = rows
            .iter()
            .find(|r| r.2 == "birth")
            .map_or("", |r| r.1.trim());
        let surname = crate::names::shown_surname(surname, birth);
        Ok((given.to_owned(), surname.to_owned()))
    }

    /// Země narození (případně křtu, když narození nemá místo).
    fn birth_country(&self, id: PersonId) -> Result<Option<String>, StoreError> {
        let place: Option<i64> = self
            .conn
            .prepare_cached(
                "SELECT place_id FROM event WHERE person_id = ?1 AND kind IN ('birth', 'baptism')
                 AND place_id IS NOT NULL ORDER BY kind <> 'birth', is_primary DESC, sort_key, id LIMIT 1",
            )?
            .query_row([id], |r| r.get(0))
            .optional()?;
        let Some(mut place) = place else {
            return Ok(None);
        };
        let mut stmt = self
            .conn
            .prepare_cached("SELECT name, coalesce(kind, ''), parent FROM place WHERE id = ?1")?;
        let mut first: Option<String> = None;
        // cesta nadřazených míst (pojistka proti zacyklení)
        for _ in 0..32 {
            let Some((name, kind, parent)) = stmt
                .query_row([place], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<i64>>(2)?,
                    ))
                })
                .optional()?
            else {
                break;
            };
            if kind == "country" {
                return Ok(Some(name.trim().to_owned()));
            }
            first.get_or_insert(name);
            match parent {
                Some(p) => place = p,
                None => break,
            }
        }
        // „Brno, Morava, Rakousko-Uhersko“: země bývá poslední částí názvu
        Ok(first.and_then(|n| {
            let parts: Vec<&str> = n
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            (parts.len() > 1).then(|| parts[parts.len() - 1].to_owned())
        }))
    }
}
