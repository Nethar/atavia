//! Údaje celého rodokmenu potřebné pro výročí, statistiku a výpisy, načtené
//! najednou několika dotazy (rychlé i pro desetitisíce osob).

use std::collections::{HashMap, HashSet};

use crate::date::{DateQualifier, GenDate, PartialDate};
use crate::model::{FamilyId, PersonId, Sex, UnionKind};
use crate::store::{Store, StoreError};

use super::age::Moment;
use super::gregorian::Ymd;

/// Datum události s původním zápisem.
#[derive(Debug, Clone, Default)]
pub(crate) struct Fact {
    pub text: String,
    pub date: Option<GenDate>,
    pub place: String,
}

impl Fact {
    /// Bod v čase (i přibližný); rozmezí, „před“ a „po“ se nepočítají.
    pub fn point(&self) -> Option<PartialDate> {
        Some(self.moment()?.date)
    }

    /// Totéž i s tím, jestli je datum jen přibližné.
    pub fn moment(&self) -> Option<Moment> {
        Moment::of(self.date.as_ref()?)
    }

    /// Úplné datum (den, měsíc, rok), u něhož lze slavit výročí.
    pub fn full(&self) -> Option<(Ymd, bool)> {
        match self.date.as_ref()? {
            GenDate::Single {
                date:
                    PartialDate {
                        year,
                        month: Some(m),
                        day: Some(d),
                    },
                qualifier,
            } if !matches!(qualifier, DateQualifier::Before | DateQualifier::After) => {
                // 29. 2. v nepřestupném roce by bylo neplatné; ponecháme den, jak je zapsaný
                let ymd = Ymd::new(*year, *m, *d).or_else(|| {
                    (*m == 2 && *d == 29).then_some(Ymd {
                        year: *year,
                        month: 2,
                        day: 29,
                    })
                })?;
                Some((ymd, *qualifier != DateQualifier::Exact))
            }
            _ => None,
        }
    }

    pub fn is_present(&self) -> bool {
        !self.text.trim().is_empty() || self.date.is_some()
    }
}

#[derive(Debug, Clone)]
pub(crate) struct PersonInfo {
    pub id: PersonId,
    pub sex: Sex,
    pub living: bool,
    pub given: String,
    pub surname: String,
    pub birth_surname: String,
    /// Má aspoň jedno manželství.
    pub wedded: bool,
    pub prefix_title: String,
    pub suffix_title: String,
    pub ident: String,
    pub birth: Fact,
    pub death: Fact,
    /// Pohřeb (pro zjištění, zda osoba nežije, i bez data úmrtí).
    pub buried: bool,
    pub residence: String,
    pub education: String,
    pub occupation: String,
}

impl PersonInfo {
    /// „Marie Nováková (roz. Dvořáková)“, při rodných příjmeních
    /// „Marie Dvořáková (provd. Nováková)“.
    pub fn name(&self) -> String {
        let mut s = crate::names::full_name(&self.given, &self.surname, &self.birth_surname);
        if s.is_empty() {
            s = tr!("common.no_name");
        }
        s.push_str(&crate::names::other_surname(
            &self.surname,
            &self.birth_surname,
            self.sex,
            self.wedded,
        ));
        s
    }

    /// Jméno s tituly („MUDr. Jan Novák, CSc.“).
    pub fn name_with_titles(&self) -> String {
        let mut s = self.name();
        if !self.prefix_title.trim().is_empty() {
            s = format!("{} {s}", self.prefix_title.trim());
        }
        if !self.suffix_title.trim().is_empty() {
            s = format!("{s}, {}", self.suffix_title.trim());
        }
        s
    }

    /// Osoba už nežije (má údaj o úmrtí či pohřbu, nebo není označena jako žijící).
    pub fn deceased(&self) -> bool {
        !self.living || self.death.is_present() || self.buried
    }

    /// Klíč pro abecední řazení (příjmení, jméno) bez ohledu na diakritiku a velikost písmen.
    pub fn sort_name(&self) -> String {
        let surname = crate::names::shown_surname(&self.surname, &self.birth_surname);
        collate_key(&format!("{surname} {}", self.given))
    }
}

/// Klíč pro řazení podle české abecedy (zjednodušeně: ch za h, háčky za základním písmenem).
pub(crate) fn collate_key(s: &str) -> String {
    let lower = s.to_lowercase().replace("ch", "h\u{7f}");
    lower
        .chars()
        .flat_map(|c| {
            let (base, extra) = match c {
                'á' | 'ä' => ('a', None),
                'č' => ('c', Some('\u{7f}')),
                'ď' => ('d', None),
                'é' | 'ě' | 'ë' => ('e', None),
                'í' => ('i', None),
                'ľ' | 'ĺ' => ('l', None),
                'ň' => ('n', None),
                'ó' | 'ô' | 'ö' => ('o', None),
                'ř' => ('r', Some('\u{7f}')),
                'ŕ' => ('r', None),
                'š' => ('s', Some('\u{7f}')),
                'ť' => ('t', None),
                'ú' | 'ů' | 'ü' => ('u', None),
                'ý' => ('y', None),
                'ž' => ('z', Some('\u{7f}')),
                c => (c, None),
            };
            std::iter::once(base).chain(extra)
        })
        .collect()
}

#[derive(Debug, Clone)]
pub(crate) struct FamilyInfo {
    pub id: FamilyId,
    pub kind: UnionKind,
    pub partner1: Option<PersonId>,
    pub partner2: Option<PersonId>,
    pub marriage: Fact,
    pub divorced: bool,
    /// Děti a zda jde o vlastní dítě (ne adoptované, nevlastní …).
    pub children: Vec<(PersonId, bool)>,
    /// Dvojice (dítě, rodič), kde rodič není vlastní.
    pub not_own: HashSet<(PersonId, PersonId)>,
}

impl FamilyInfo {
    pub fn partners(&self) -> impl Iterator<Item = PersonId> + '_ {
        self.partner1.into_iter().chain(self.partner2)
    }

    /// Svazek byl sňatkem (ne jen partnerstvím).
    pub fn is_marriage(&self) -> bool {
        self.kind != UnionKind::Partners || self.marriage.is_present()
    }
}

pub(crate) struct TreeData {
    pub persons: Vec<PersonInfo>,
    pub families: Vec<FamilyInfo>,
    index: HashMap<PersonId, usize>,
}

impl TreeData {
    pub fn person(&self, id: PersonId) -> Option<&PersonInfo> {
        self.index.get(&id).map(|&i| &self.persons[i])
    }

    /// Svazky, ve kterých je osoba partnerem.
    pub fn unions_of(&self) -> HashMap<PersonId, Vec<usize>> {
        let mut map: HashMap<PersonId, Vec<usize>> = HashMap::new();
        for (i, f) in self.families.iter().enumerate() {
            for p in f.partners() {
                map.entry(p).or_default().push(i);
            }
        }
        map
    }

    /// Rodiny, ve kterých je osoba dítětem.
    pub fn parent_families(&self) -> HashMap<PersonId, Vec<usize>> {
        let mut map: HashMap<PersonId, Vec<usize>> = HashMap::new();
        for (i, f) in self.families.iter().enumerate() {
            for (c, _) in &f.children {
                map.entry(*c).or_default().push(i);
            }
        }
        map
    }
}

pub(crate) fn parse_date(json: Option<String>, text: &str) -> Option<GenDate> {
    json.and_then(|j| serde_json::from_str(&j).ok())
        .or_else(|| GenDate::parse_legacy(text))
}

impl Store {
    pub(crate) fn calendar_data(&self) -> Result<TreeData, StoreError> {
        let mut persons = Vec::new();
        let mut index = HashMap::new();
        {
            let mut stmt = self.conn.prepare(&format!(
                "SELECT p.id, p.sex, p.living,
                        coalesce(n.given, ''), coalesce(n.surname, ''), coalesce(b.surname, ''),
                        coalesce(n.prefix_title, ''), coalesce(n.suffix_title, ''),
                        coalesce(nullif(trim(p.legacy_id), ''), CAST(p.id AS TEXT)),
                        {}
                 FROM person p
                 LEFT JOIN person_name n ON n.id = (SELECT id FROM person_name WHERE person_id = p.id ORDER BY kind <> 'primary', position LIMIT 1)
                 LEFT JOIN person_name b ON b.id = (SELECT id FROM person_name WHERE person_id = p.id AND kind = 'birth' LIMIT 1)
                 ORDER BY p.id",
                crate::names::wedded_sql()
            ))?;
            let rows = stmt.query_map([], |r| {
                Ok(PersonInfo {
                    id: r.get(0)?,
                    sex: Sex::from_code(&r.get::<_, String>(1)?),
                    living: r.get(2)?,
                    given: r.get::<_, String>(3)?.trim().to_string(),
                    surname: r.get::<_, String>(4)?.trim().to_string(),
                    birth_surname: r.get::<_, String>(5)?.trim().to_string(),
                    wedded: r.get(9)?,
                    prefix_title: r.get(6)?,
                    suffix_title: r.get(7)?,
                    ident: r.get(8)?,
                    birth: Fact::default(),
                    death: Fact::default(),
                    buried: false,
                    residence: String::new(),
                    education: String::new(),
                    occupation: String::new(),
                })
            })?;
            for p in rows {
                let p = p?;
                index.insert(p.id, persons.len());
                persons.push(p);
            }
        }

        // Události osob: první (hlavní) narození, úmrtí, bydliště …
        {
            let mut stmt = self.conn.prepare(
                "SELECT e.person_id, e.kind, e.date_text, e.date_json, coalesce(pl.name, ''), e.description
                 FROM event e LEFT JOIN place pl ON pl.id = e.place_id
                 WHERE e.person_id IS NOT NULL
                   AND e.kind IN ('birth', 'baptism', 'death', 'burial', 'residence', 'education', 'occupation')
                 ORDER BY e.is_primary DESC, e.sort_key IS NULL, e.sort_key, e.id",
            )?;
            let mut rows = stmt.query([])?;
            while let Some(r) = rows.next()? {
                let Some(&i) = index.get(&r.get::<_, i64>(0)?) else {
                    continue;
                };
                let p = &mut persons[i];
                let kind: String = r.get(1)?;
                let text: String = r.get(2)?;
                let place: String = r.get(4)?;
                let description: String = r.get(5)?;
                let fact = || -> rusqlite::Result<Fact> {
                    Ok(Fact {
                        date: parse_date(r.get(3)?, &text),
                        text: text.trim().to_string(),
                        place: place.clone(),
                    })
                };
                let first_line = crate::event_note::first_line;
                match kind.as_str() {
                    "birth" if !p.birth.is_present() => p.birth = fact()?,
                    // křest jen místo chybějícího narození (jen pro místo, datum ne)
                    "baptism" if !p.birth.is_present() && p.birth.place.is_empty() => {
                        p.birth.place = place.clone()
                    }
                    "death" if !p.death.is_present() => p.death = fact()?,
                    "burial" => p.buried = true,
                    "residence" if p.residence.is_empty() => {
                        p.residence = first_non_empty(first_line(&description), &place)
                    }
                    "education" if p.education.is_empty() => {
                        p.education = first_non_empty(first_line(&description), &place)
                    }
                    "occupation" if p.occupation.is_empty() => {
                        p.occupation = first_non_empty(first_line(&description), &place)
                    }
                    _ => {}
                }
            }
        }

        let mut families = Vec::new();
        let mut findex = HashMap::new();
        {
            let mut stmt = self
                .conn
                .prepare("SELECT id, kind, partner1, partner2 FROM family ORDER BY id")?;
            let rows = stmt.query_map([], |r| {
                Ok(FamilyInfo {
                    id: r.get(0)?,
                    kind: UnionKind::from_code(&r.get::<_, String>(1)?),
                    partner1: r.get(2)?,
                    partner2: r.get(3)?,
                    marriage: Fact::default(),
                    divorced: false,
                    children: Vec::new(),
                    not_own: HashSet::new(),
                })
            })?;
            for f in rows {
                let f = f?;
                findex.insert(f.id, families.len());
                families.push(f);
            }
        }
        {
            let mut stmt = self.conn.prepare(
                "SELECT e.family_id, e.kind, e.date_text, e.date_json, coalesce(pl.name, '')
                 FROM event e LEFT JOIN place pl ON pl.id = e.place_id
                 WHERE e.family_id IS NOT NULL AND e.kind IN ('marriage', 'divorce')
                 ORDER BY e.is_primary DESC, e.id",
            )?;
            let mut rows = stmt.query([])?;
            while let Some(r) = rows.next()? {
                let Some(&i) = findex.get(&r.get::<_, i64>(0)?) else {
                    continue;
                };
                let f = &mut families[i];
                let kind: String = r.get(1)?;
                let text: String = r.get(2)?;
                if kind == "divorce" {
                    f.divorced = true;
                } else if !f.marriage.is_present() {
                    f.marriage = Fact {
                        date: parse_date(r.get(3)?, &text),
                        text: text.trim().to_string(),
                        place: r.get(4)?,
                    };
                }
            }
        }
        for f in &mut families {
            if f.kind == UnionKind::Divorced {
                f.divorced = true;
            }
        }
        {
            let mut stmt = self
                .conn
                .prepare("SELECT family_id, person_id, relation, other_parent, coalesce(other_relation, '') FROM family_child ORDER BY family_id, position")?;
            let mut rows = stmt.query([])?;
            while let Some(r) = rows.next()? {
                if let Some(&i) = findex.get(&r.get::<_, i64>(0)?) {
                    let relation: String = r.get(2)?;
                    let child: PersonId = r.get(1)?;
                    let other: Option<PersonId> = r.get(3)?;
                    let other_relation: String = r.get(4)?;
                    let parents: Vec<PersonId> = families[i].partners().collect();
                    for p in parents {
                        let to_parent = if other == Some(p) {
                            &other_relation
                        } else {
                            &relation
                        };
                        if to_parent != "birth" {
                            families[i].not_own.insert((child, p));
                        }
                    }
                    let own = relation == "birth" || (other.is_some() && other_relation == "birth");
                    families[i].children.push((child, own));
                }
            }
        }
        Ok(TreeData {
            persons,
            families,
            index,
        })
    }
}

fn first_non_empty(a: &str, b: &str) -> String {
    if a.trim().is_empty() {
        b.trim().to_string()
    } else {
        a.trim().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::collate_key;

    #[test]
    fn czech_ordering() {
        let mut names = vec![
            "Čech", "Chalupa", "Cibulka", "Hora", "Řezník", "Rada", "Íris",
        ];
        names.sort_by_key(|n| collate_key(n));
        assert_eq!(
            names,
            [
                "Cibulka", "Čech", "Hora", "Chalupa", "Íris", "Rada", "Řezník"
            ]
        );
    }
}
