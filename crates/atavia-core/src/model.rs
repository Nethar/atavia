//! Datový model rodokmenu. Osoby, rodiny a události jsou oddělené entity
//! (stejně jako v GEDCOM 7), takže jedna událost může mít více účastníků
//! a každý údaj může mít zdroj.

use serde::{Deserialize, Serialize};

use crate::date::GenDate;

pub type PersonId = i64;
pub type FamilyId = i64;
pub type EventId = i64;
pub type PlaceId = i64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Sex {
    Male,
    Female,
    Unknown,
}

impl Sex {
    pub fn code(self) -> &'static str {
        match self {
            Sex::Male => "M",
            Sex::Female => "F",
            Sex::Unknown => "U",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "M" => Sex::Male,
            "F" => Sex::Female,
            _ => Sex::Unknown,
        }
    }
}

/// Jméno osoby. Osoba může mít více jmen (rodné, po sňatku, přezdívka).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Name {
    pub given: String,
    pub surname: String,
    pub prefix_title: String,
    pub suffix_title: String,
    pub kind: NameKind,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NameKind {
    #[default]
    Primary,
    Birth,
    Married,
    Nickname,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub id: PersonId,
    pub sex: Sex,
    pub names: Vec<Name>,
    pub living: bool,
    pub note: String,
}

impl Person {
    /// Zobrazované jméno: hlavní jméno, případně první dostupné. Osoba s prázdným
    /// příjmením, ale s rodným, se ukáže s rodným.
    pub fn display_name(&self) -> String {
        let name = self
            .names
            .iter()
            .find(|n| n.kind == NameKind::Primary)
            .or_else(|| self.names.first());
        match name {
            Some(n) => {
                let surname = if n.surname.trim().is_empty() {
                    self.names
                        .iter()
                        .find(|b| b.kind == NameKind::Birth && !b.surname.trim().is_empty())
                        .map_or(n.surname.as_str(), |b| b.surname.as_str())
                } else {
                    n.surname.as_str()
                };
                format!("{} {}", n.given, surname).trim().to_string()
            }
            None => String::new(),
        }
    }
}

/// Typ partnerského vztahu (ve staré verzi: partneři, oddáni, rozvedeni).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UnionKind {
    Partners,
    Married,
    Divorced,
}

/// Vztah dítěte k rodině.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChildRelation {
    Birth,
    Adopted,
    Step,
    Foster,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Family {
    pub id: FamilyId,
    pub partner1: Option<PersonId>,
    pub partner2: Option<PersonId>,
    pub kind: UnionKind,
    pub children: Vec<(PersonId, ChildRelation)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EventKind {
    Birth,
    Baptism,
    Death,
    Burial,
    Marriage,
    Divorce,
    Residence,
    Occupation,
    Education,
    Custom(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub id: EventId,
    pub kind: EventKind,
    pub date: Option<GenDate>,
    pub place: Option<PlaceId>,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub id: PlaceId,
    pub name: String,
    pub parent: Option<PlaceId>,
}

impl EventKind {
    pub fn code(&self) -> &str {
        match self {
            EventKind::Birth => "birth",
            EventKind::Baptism => "baptism",
            EventKind::Death => "death",
            EventKind::Burial => "burial",
            EventKind::Marriage => "marriage",
            EventKind::Divorce => "divorce",
            EventKind::Residence => "residence",
            EventKind::Occupation => "occupation",
            EventKind::Education => "education",
            EventKind::Custom(s) => s,
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "birth" => EventKind::Birth,
            "baptism" => EventKind::Baptism,
            "death" => EventKind::Death,
            "burial" => EventKind::Burial,
            "marriage" => EventKind::Marriage,
            "divorce" => EventKind::Divorce,
            "residence" => EventKind::Residence,
            "occupation" => EventKind::Occupation,
            "education" => EventKind::Education,
            other => EventKind::Custom(other.to_string()),
        }
    }
}

impl UnionKind {
    pub fn code(self) -> &'static str {
        match self {
            UnionKind::Partners => "partners",
            UnionKind::Married => "married",
            UnionKind::Divorced => "divorced",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "married" => UnionKind::Married,
            "divorced" => UnionKind::Divorced,
            _ => UnionKind::Partners,
        }
    }
}

impl ChildRelation {
    pub fn code(self) -> &'static str {
        match self {
            ChildRelation::Birth => "birth",
            ChildRelation::Adopted => "adopted",
            ChildRelation::Step => "step",
            ChildRelation::Foster => "foster",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        [Self::Birth, Self::Adopted, Self::Step, Self::Foster]
            .into_iter()
            .find(|r| r.code() == code)
    }
}

/// Stručné údaje o osobě pro seznamy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonSummary {
    pub id: PersonId,
    pub given: String,
    pub surname: String,
    pub birth_surname: String,
    pub sex: Sex,
    pub living: bool,
    pub birth: Option<String>,
    pub death: Option<String>,
    /// Identifikátor osoby, který může uživatel změnit (v Ancestry 1 „ID“).
    pub ident: String,
    /// Klíč pro řazení podle data narození.
    pub birth_sort: Option<i64>,
    /// Procento vyplněných důležitých údajů (jako v Ancestry 1).
    pub filled: u8,
}

/// Počty záznamů v rodokmenu.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeStats {
    pub people: i64,
    pub families: i64,
    pub events: i64,
    pub media: i64,
    pub groups: i64,
}
