//! Tabulky četností křestních jmen a příjmení.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::model::Sex;
use crate::store::{Store, StoreError};

use super::data::collate_key;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NameField {
    /// Křestní jméno.
    Given,
    /// Příjmení (současné).
    Surname,
    /// Rodné příjmení (u osob bez něj současné).
    BirthSurname,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SexFilter {
    All,
    Male,
    Female,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FrequencyOptions {
    pub field: NameField,
    pub sex: SexFilter,
    /// Více křestních jmen („Jan Nepomuk“) počítat zvlášť.
    pub split_given: bool,
    /// Ženské tvary příjmení („Nováková“) počítat k mužským („Novák“).
    pub merge_female_forms: bool,
}

impl Default for FrequencyOptions {
    fn default() -> Self {
        Self {
            field: NameField::Given,
            sex: SexFilter::All,
            split_given: false,
            merge_female_forms: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NameCount {
    pub name: String,
    pub count: usize,
    pub men: usize,
    pub women: usize,
    /// Podíl ze všech započtených osob v procentech.
    pub percent: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NameFrequencies {
    pub rows: Vec<NameCount>,
    /// Počet osob se jménem (základ pro procenta).
    pub total: usize,
    /// Počet různých jmen.
    pub distinct: usize,
}

/// Možné mužské tvary k ženskému příjmení („Nováková“ → „Novák“, „Černá“ → „Černý“).
pub(crate) fn male_forms(female: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(base) = female.strip_suffix("ová") {
        out.push(base.to_string());
        // Svobodová → Svoboda, Kočí → (beze změny)
        out.push(format!("{base}a"));
        // Marešová → Mareš, Havlová → Havel
        if let Some(stem) = base.strip_suffix('l') {
            out.push(format!("{stem}el"));
        }
        if let Some(stem) = base.strip_suffix('k') {
            out.push(format!("{stem}ek"));
        }
        if let Some(stem) = base.strip_suffix('c') {
            out.push(format!("{stem}ec"));
        }
        // Krajčová → Krajčo
        out.push(format!("{base}o"));
    }
    if let Some(base) = female.strip_suffix('á') {
        out.push(format!("{base}ý"));
    }
    // slovensky po dlouhé slabice krátce: Čierna → Čierny
    if let Some(base) = female.strip_suffix('a') {
        let man = format!("{base}y");
        if crate::gedcom::is_slovak_adjective(&man) {
            out.push(man);
        }
    }
    // polsky: Kowalska → Kowalski, dřívější tvary Nowakowa a Nowakówna → Nowak
    if ["ska", "cka", "dzka"].iter().any(|e| female.ends_with(e)) {
        out.push(format!("{}i", &female[..female.len() - 1]));
    }
    for ending in ["owa", "ówna"] {
        if let Some(base) = female.strip_suffix(ending)
            && base.chars().count() > 1
        {
            out.extend([base.to_string(), format!("{base}a"), format!("{base}o")]);
        }
    }
    out
}

impl Store {
    pub fn name_frequencies(
        &self,
        options: &FrequencyOptions,
    ) -> Result<NameFrequencies, StoreError> {
        let data = self.calendar_data()?;
        let people = data.persons.iter().filter(|p| match options.sex {
            SexFilter::All => true,
            SexFilter::Male => p.sex == Sex::Male,
            SexFilter::Female => p.sex == Sex::Female,
        });
        // (jméno, pohlaví) pro každou osobu
        let mut entries: Vec<(String, Sex)> = Vec::new();
        let mut total = 0;
        for p in people {
            let value = match options.field {
                NameField::Given => p.given.clone(),
                NameField::Surname if !p.surname.is_empty() => p.surname.clone(),
                NameField::Surname => p.birth_surname.clone(),
                NameField::BirthSurname if !p.birth_surname.is_empty() => p.birth_surname.clone(),
                NameField::BirthSurname => p.surname.clone(),
            };
            let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
            if value.is_empty() {
                continue;
            }
            total += 1;
            if options.field == NameField::Given && options.split_given {
                let mut seen = HashSet::new();
                for part in value.split(' ') {
                    if seen.insert(part) {
                        entries.push((part.to_string(), p.sex));
                    }
                }
            } else {
                entries.push((value, p.sex));
            }
        }
        if options.field != NameField::Given && options.merge_female_forms {
            let names: HashSet<String> = entries.iter().map(|(n, _)| n.clone()).collect();
            for (name, _) in entries.iter_mut() {
                if let Some(male) = male_forms(name).into_iter().find(|m| names.contains(m)) {
                    *name = male;
                }
            }
        }
        let mut counts: HashMap<String, NameCount> = HashMap::new();
        for (name, sex) in entries {
            let row = counts.entry(name.clone()).or_insert(NameCount {
                name,
                count: 0,
                men: 0,
                women: 0,
                percent: 0.0,
            });
            row.count += 1;
            match sex {
                Sex::Male => row.men += 1,
                Sex::Female => row.women += 1,
                Sex::Unknown => {}
            }
        }
        let mut rows: Vec<NameCount> = counts.into_values().collect();
        for r in &mut rows {
            r.percent = if total > 0 {
                r.count as f64 * 100.0 / total as f64
            } else {
                0.0
            };
        }
        rows.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| collate_key(&a.name).cmp(&collate_key(&b.name)))
        });
        Ok(NameFrequencies {
            distinct: rows.len(),
            rows,
            total,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::male_forms;

    #[test]
    fn female_surname_forms() {
        assert!(male_forms("Nováková").contains(&"Novák".to_string()));
        assert!(male_forms("Svobodová").contains(&"Svoboda".to_string()));
        assert!(male_forms("Havlová").contains(&"Havel".to_string()));
        assert!(male_forms("Černá").contains(&"Černý".to_string()));
        assert!(male_forms("Čierna").contains(&"Čierny".to_string()));
        assert!(male_forms("Kowalska").contains(&"Kowalski".to_string()));
        assert!(male_forms("Nowakówna").contains(&"Nowak".to_string()));
        assert!(male_forms("Zarembowa").contains(&"Zaremba".to_string()));
        assert!(male_forms("Svoboda").is_empty());
        assert!(male_forms("Novák").is_empty());
    }
}
