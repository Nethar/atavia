//! Nabídky hodnot při psaní (jako v Ancestry 1): jména, příjmení, tituly,
//! příčiny úmrtí, vyznání a další údaje, které už rodokmen obsahuje, doplněné
//! o běžné české hodnoty. Řazeno podle české abecedy jako v Ancestry 1.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::store::{Store, StoreError};

/// Běžné tituly před jménem (nabízejí se vždy).
pub const PREFIX_TITLES: &[&str] = &[
    "Bc.",
    "BcA.",
    "doc.",
    "Dr.",
    "Ing.",
    "Ing. arch.",
    "JUDr.",
    "MgA.",
    "Mgr.",
    "MUDr.",
    "MVDr.",
    "MDDr.",
    "PaedDr.",
    "PharmDr.",
    "PhDr.",
    "prof.",
    "RNDr.",
    "ThDr.",
    "ThLic.",
    "ThMgr.",
];

/// Běžné tituly za jménem.
pub const SUFFIX_TITLES: &[&str] = &[
    "CSc.",
    "DiS.",
    "dr. h. c.",
    "DrSc.",
    "Ph.D.",
    "Th.D.",
    "MBA",
    "LL.M.",
];

/// Běžné příčiny úmrtí v jazyce programu.
pub fn death_causes() -> Vec<&'static str> {
    (1..=12)
        .map(|i| crate::i18n::text(&format!("suggest.death_cause.{i}")))
        .collect()
}

/// Údaje osoby, u kterých nabídka nedává smysl (kontakty).
const NO_SUGGEST_ATTRIBUTES: &[&str] = &["email", "phone", "web"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Suggestions {
    pub given: Vec<String>,
    pub surnames: Vec<String>,
    /// Příjmení pro muže: ta, která nosí některý muž, a ta, u kterých pohlaví nositelů neznáme.
    #[serde(default)]
    pub surnames_male: Vec<String>,
    /// Příjmení pro ženy: ta, která nosí některá žena, a ta, u kterých pohlaví nositelů neznáme.
    #[serde(default)]
    pub surnames_female: Vec<String>,
    pub prefix_titles: Vec<String>,
    pub suffix_titles: Vec<String>,
    /// Podrobnosti událostí podle druhu (`cause`, `godparent`, `officiant`, `witnesses`).
    pub details: BTreeMap<String, Vec<String>>,
    /// Údaje osoby podle druhu (`religion`, `nationality`, `citizenship`, `custom1`…).
    pub attributes: BTreeMap<String, Vec<String>>,
    /// Popisy událostí podle druhu (`occupation`, `education`…).
    pub descriptions: BTreeMap<String, Vec<String>>,
}

/// Hodnoty z rodokmenu doplněné o běžné hodnoty, které v něm zatím nejsou, podle abecedy.
fn merge(used: Vec<String>, common: &[&str]) -> Vec<String> {
    let mut out = used;
    for c in common {
        if !out.iter().any(|u| u == c) {
            out.push((*c).to_owned());
        }
    }
    sort_cs(&mut out);
    out
}

/// Seřadí hodnoty podle české abecedy (ch za h, č za c …), jako nabídky v Ancestry 1.
pub(crate) fn sort_cs(values: &mut [String]) {
    values.sort_by_cached_key(|v| (crate::calendar::collate_key(v), v.clone()));
}

impl Store {
    fn sorted(&self, sql: &str) -> Result<Vec<String>, StoreError> {
        let mut stmt = self.conn.prepare(sql)?;
        let mut values = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        sort_cs(&mut values);
        Ok(values)
    }

    fn sorted_by_kind(&self, sql: &str) -> Result<BTreeMap<String, Vec<String>>, StoreError> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (kind, value) in rows {
            out.entry(kind).or_default().push(value);
        }
        for values in out.values_mut() {
            sort_cs(values);
        }
        Ok(out)
    }

    /// Rozdělí příjmení podle pohlaví jejich nositelů (Novák mužům, Novotná ženám).
    /// Příjmení, které nosí jen osoby neznámého pohlaví, dostanou oba seznamy.
    fn surnames_by_sex(
        &self,
        surnames: &[String],
    ) -> Result<(Vec<String>, Vec<String>), StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT trim(n.surname) AS v, p.sex FROM person_name n JOIN person p ON p.id = n.person_id
             WHERE trim(n.surname) <> '' GROUP BY v, p.sex",
        )?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        let mut male = std::collections::HashSet::new();
        let mut female = std::collections::HashSet::new();
        for (v, sex) in rows {
            match sex.as_str() {
                "M" => male.insert(v),
                "F" => female.insert(v),
                _ => false,
            };
        }
        let pick = |own: &std::collections::HashSet<String>| {
            surnames
                .iter()
                .filter(|v| own.contains(*v) || (!male.contains(*v) && !female.contains(*v)))
                .cloned()
                .collect::<Vec<_>>()
        };
        Ok((pick(&male), pick(&female)))
    }

    /// Nabídky hodnot pro formuláře.
    pub fn suggestions(&self) -> Result<Suggestions, StoreError> {
        let column = |col: &str| {
            format!(
                "SELECT trim({col}) AS v FROM person_name WHERE trim({col}) <> ''
                 GROUP BY v"
            )
        };
        let given = self.sorted(&column("given"))?;
        let surnames = self.sorted(&column("surname"))?;
        let (surnames_male, surnames_female) = self.surnames_by_sex(&surnames)?;
        let prefix_titles = merge(self.sorted(&column("prefix_title"))?, PREFIX_TITLES);
        let suffix_titles = merge(self.sorted(&column("suffix_title"))?, SUFFIX_TITLES);

        let mut details = self.sorted_by_kind(
            "SELECT kind, trim(value) AS v FROM event_detail WHERE trim(value) <> ''
             GROUP BY kind, v",
        )?;
        let causes = details.remove("cause").unwrap_or_default();
        details.insert("cause".into(), merge(causes, &death_causes()));

        let mut attributes = self.sorted_by_kind(
            "SELECT kind, trim(value) AS v FROM person_attribute WHERE trim(value) <> ''
             GROUP BY kind, v",
        )?;
        attributes.retain(|k, _| !NO_SUGGEST_ATTRIBUTES.contains(&k.as_str()));

        let mut descriptions = self.sorted_by_kind(
            "SELECT kind, trim(description) AS v FROM event WHERE trim(description) <> ''
             GROUP BY kind, v",
        )?;

        // u povolání a vzdělání se nabízí jen název, ne poznámka pod ním
        for kind in ["occupation", "education"] {
            if let Some(values) = descriptions.get_mut(kind) {
                for v in values.iter_mut() {
                    *v = crate::event_note::first_line(v).to_owned();
                }
                sort_cs(values);
                values.dedup();
            }
        }

        Ok(Suggestions {
            given,
            surnames,
            surnames_male,
            surnames_female,
            prefix_titles,
            suffix_titles,
            details,
            attributes,
            descriptions,
        })
    }
}
