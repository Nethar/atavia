//! Zvýraznění osob v kartě a ve stromech (volby v Nastavení, výchozí vypnuté):
//! přímí předci domovské osoby (🏠) a děti zemřelé v útlém věku (jako v Ancestry 1
//! menší a šedé boxy dětí, které nedožily dospělosti).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::calendar::age::{Years, single, years_of};
use crate::date::{GenDate, PartialDate};
use crate::model::PersonId;
use crate::store::{Store, StoreError};

/// Osoba zemřelá mladší než zadaný věk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YoungDeath {
    pub id: PersonId,
    /// Celé roky věku při úmrtí.
    pub years: i64,
    /// Věk krátce slovy: „3 roky“, „1 měsíc“, „5 dní“.
    pub age: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Marks {
    /// Domovská osoba, ke které se počítají předci.
    pub home: Option<PersonId>,
    /// Přímí předci domovské osoby (rodiče, prarodiče …), bez ní samé.
    pub ancestors: Vec<PersonId>,
    /// Osoby zemřelé mladší než `young_age` let.
    pub died_young: Vec<YoungDeath>,
}

fn days_in_month(year: i32, month: u8) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        _ => 28,
    }
}

/// Věk při úmrtí: celé roky a krátký popis (největší jednotka, u kojenců měsíce či dny).
pub fn short_age(birth: PartialDate, death: PartialDate) -> Option<(i64, String)> {
    if death.sort_key() < birth.sort_key() {
        return None;
    }
    let mut years = (death.year - birth.year) as i64;
    let (Some(m1), Some(m2)) = (birth.month, death.month) else {
        // bez měsíců jen přibližně
        return Some(if years == 0 {
            (0, tr!("marks.under_year"))
        } else {
            (years, tr!("time.about", time = trn!("time.years", years)))
        });
    };
    let mut months = m2 as i64 - m1 as i64;
    let days = match (birth.day, death.day) {
        (Some(d1), Some(d2)) => {
            let mut days = d2 as i64 - d1 as i64;
            if days < 0 {
                months -= 1;
                let (py, pm) = if m2 == 1 {
                    (death.year - 1, 12)
                } else {
                    (death.year, m2 - 1)
                };
                days += days_in_month(py, pm);
            }
            Some(days)
        }
        _ => None,
    };
    if months < 0 {
        years -= 1;
        months += 12;
    }
    let text = if years > 0 {
        trn!("time.years", years)
    } else if months > 0 {
        trn!("time.months", months)
    } else {
        match days {
            Some(d) => trn!("time.days", d),
            None => tr!("marks.under_month"),
        }
    };
    Some((years, text))
}

/// Totéž, když je některé datum rozmezí: nejvyšší možný věk a „0–5 let“. U „po 1908“ nejvyšší
/// věk znám není, osoba se tedy za zemřelou v mládí nepočítá.
fn age_at_death(birth: &GenDate, death: &GenDate) -> Option<(i64, String)> {
    if !birth.one_sided()
        && !death.one_sided()
        && let (Some(b), Some(d)) = (single(birth.ends()?), single(death.ends()?))
    {
        return short_age(b, d);
    }
    let years = years_of(birth, death, |a, b| short_age(a, b).map(|x| x.0))?;
    Some((years.max()?, Years::text(years)))
}

impl Store {
    /// Přímí předci domovské osoby a osoby zemřelé mladší než `young_age` let
    /// (`None` = nezjišťovat). Domovskou osobu bere z rodokmenu (meta `home_person`).
    pub fn marks(&self, ancestors: bool, young_age: Option<u32>) -> Result<Marks, StoreError> {
        let home = self
            .meta("home_person")?
            .and_then(|v| v.trim().parse::<PersonId>().ok())
            .filter(|id| {
                self.conn
                    .query_row("SELECT 1 FROM person WHERE id = ?1", [id], |_| Ok(()))
                    .is_ok()
            });
        let mut out = Marks {
            home,
            ..Marks::default()
        };
        if let (true, Some(home)) = (ancestors, home) {
            let mut seen = HashSet::new();
            // jen pokrevní rodiče (osvojení, nevlastní a pěstounské vztahy se nepočítají)
            let parents_of = |id: PersonId| -> Result<Vec<PersonId>, StoreError> {
                let (a, b) = crate::relation::own_parents(&self.conn, id)?;
                Ok(a.into_iter().chain(b).collect())
            };
            let mut queue = parents_of(home)?;
            while let Some(p) = queue.pop() {
                if p != home && seen.insert(p) {
                    out.ancestors.push(p);
                    queue.extend(parents_of(p)?);
                }
            }
            out.ancestors.sort_unstable();
        }
        if let Some(limit) = young_age {
            let mut stmt = self.conn.prepare(
                "SELECT p.id,
                   (SELECT date_text FROM event WHERE person_id = p.id AND kind = 'birth' ORDER BY is_primary DESC, id LIMIT 1),
                   (SELECT date_text FROM event WHERE person_id = p.id AND kind = 'death' ORDER BY is_primary DESC, id LIMIT 1)
                 FROM person p",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, PersonId>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            })?;
            for row in rows {
                let (id, birth, death) = row?;
                let (Some(b), Some(d)) = (
                    birth.as_deref().and_then(GenDate::parse_legacy),
                    death.as_deref().and_then(GenDate::parse_legacy),
                ) else {
                    continue;
                };
                if let Some((years, age)) = age_at_death(&b, &d)
                    && years < limit as i64
                {
                    out.died_young.push(YoungDeath { id, years, age });
                }
            }
        }
        Ok(out)
    }
}
