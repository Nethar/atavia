//! Doplňkové údaje pro seznam osob vlevo: místo narození (hledání „dvořák telč“)
//! a křestní jméno otce (rozlišení stejnojmenných osob). Okno si je načte zvlášť,
//! jen když je potřebuje, takže se nepřenášejí s každou úpravou.

use serde::Serialize;

use crate::model::PersonId;
use crate::store::{Store, StoreError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListExtra {
    pub id: PersonId,
    /// Místo prvního narození.
    pub birth_place: Option<String>,
    /// Křestní jméno otce.
    pub father: Option<String>,
}

impl Store {
    /// Místo narození a jméno otce u všech osob, které nějaký z těch údajů mají.
    pub fn list_extras(&self) -> Result<Vec<ListExtra>, StoreError> {
        let mut stmt = self.conn.prepare_cached(
            "WITH birth AS (
                 SELECT person_id, place_id,
                        row_number() OVER (PARTITION BY person_id ORDER BY is_primary DESC, id) AS rn
                 FROM event WHERE kind = 'birth' AND person_id IS NOT NULL
             ), father AS (
                 SELECT fc.person_id,
                        CASE WHEN m1.sex = 'M' THEN f.partner1 ELSE f.partner2 END AS id,
                        row_number() OVER (PARTITION BY fc.person_id
                                           ORDER BY CASE WHEN fc.other_parent = CASE WHEN m1.sex = 'M' THEN f.partner1 ELSE f.partner2 END
                                                         THEN fc.other_relation ELSE fc.relation END <> 'birth', f.id) AS rn
                 FROM family_child fc JOIN family f ON f.id = fc.family_id
                 LEFT JOIN person m1 ON m1.id = f.partner1
                 LEFT JOIN person m2 ON m2.id = f.partner2
                 WHERE m1.sex = 'M' OR m2.sex = 'M'
             )
             SELECT p.id, pl.name, nullif(n.given, '')
             FROM person p
             LEFT JOIN birth b ON b.person_id = p.id AND b.rn = 1
             LEFT JOIN place pl ON pl.id = b.place_id
             LEFT JOIN father fa ON fa.person_id = p.id AND fa.rn = 1
             LEFT JOIN person_name n ON n.person_id = fa.id AND n.kind = 'primary'
             WHERE pl.name IS NOT NULL OR fa.id IS NOT NULL
             GROUP BY p.id",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ListExtra {
                    id: r.get(0)?,
                    birth_place: r.get::<_, Option<String>>(1)?.filter(|s| !s.is_empty()),
                    father: r.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use crate::edit::{EventData, PersonData, Relative, RelativeSource};
    use crate::model::{Name, NameKind, Sex};
    use crate::store::Store;

    fn person(given: &str, sex: Sex, place: &str) -> PersonData {
        PersonData {
            sex: Some(sex),
            names: vec![Name {
                given: given.into(),
                surname: "Dvořák".into(),
                kind: NameKind::Primary,
                ..Default::default()
            }],
            events: vec![EventData {
                kind: "birth".into(),
                date: "1872".into(),
                place: place.into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn father_and_birth_place() {
        let mut s = Store::in_memory().unwrap();
        let child = s.create_person(&person("Petr", Sex::Male, "Telč")).unwrap();
        s.add_relative(
            child,
            Relative::Parent,
            &RelativeSource::New(person("Jaroslav", Sex::Male, "")),
        )
        .unwrap();
        let extras = s.list_extras().unwrap();
        let mine = extras.iter().find(|e| e.id == child).unwrap();
        assert_eq!(mine.father.as_deref(), Some("Jaroslav"));
        assert_eq!(mine.birth_place.as_deref(), Some("Telč"));
        let dad = extras.iter().find(|e| e.id != child);
        assert!(dad.is_none_or(|d| d.father.is_none() && d.birth_place.is_none()));
    }
}
