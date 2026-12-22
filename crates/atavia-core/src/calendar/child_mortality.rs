//! Dětská úmrtnost: kdo zemřel před prvními a před desátými narozeninami
//! (společné pro program i web).

use serde::{Deserialize, Serialize};

use super::gregorian::{Ymd, difference};
use super::stats::StatPerson;

/// Zemřelé dítě.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChildDeath {
    pub person: StatPerson,
    /// Rok narození a úmrtí.
    pub born: i32,
    pub died: i32,
    /// Věk slovy („3 měsíce a 5 dní“).
    pub age: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ChildMortality {
    /// Základ pro procenta: osoby s přesným datem narození i úmrtí.
    pub total: usize,
    /// Zemřelí do 1 roku, od nejdříve narozených.
    pub infants: Vec<ChildDeath>,
    /// Zemřelí od 1 roku do 10 let (před desátými narozeninami).
    pub children: Vec<ChildDeath>,
}

/// Spočítá úmrtnost z dvojic přesných dat narození a úmrtí; úmrtí před narozením
/// je chyba v datech a nepočítá se.
pub(crate) fn compute(lives: impl Iterator<Item = (StatPerson, Ymd, Ymd)>) -> ChildMortality {
    let mut lives: Vec<_> = lives.filter(|(_, born, died)| born <= died).collect();
    lives.sort_by_key(|(p, born, _)| (*born, p.id));
    let mut out = ChildMortality {
        total: lives.len(),
        ..Default::default()
    };
    for (person, born, died) in lives {
        let age = difference(born, died);
        let group = match age.years {
            0 => &mut out.infants,
            1..10 => &mut out.children,
            _ => continue,
        };
        group.push(ChildDeath {
            person,
            born: born.year,
            died: died.year,
            age: age.text,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_by_birthday() {
        let day = |y, m, d| Ymd::new(y, m, d).unwrap();
        let born = day(1850, 3, 10);
        let deaths = [
            born,
            day(1851, 3, 9),
            day(1851, 3, 10),
            day(1860, 3, 9),
            day(1860, 3, 10),
            // úmrtí před narozením
            day(1849, 1, 1),
        ];
        let m = compute(deaths.into_iter().enumerate().map(|(i, died)| {
            let person = StatPerson {
                id: i as i64,
                name: String::new(),
            };
            (person, born, died)
        }));
        let ids = |v: &[ChildDeath]| v.iter().map(|c| c.person.id).collect::<Vec<_>>();
        assert_eq!(m.total, 5);
        assert_eq!(ids(&m.infants), [0, 1]);
        assert_eq!(ids(&m.children), [2, 3]);
        assert_eq!(m.infants[0].age, "0 dní");
        assert_eq!(m.children[0].age, "1 rok");
    }
}
