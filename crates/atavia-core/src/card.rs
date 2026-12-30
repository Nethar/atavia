//! Karta osoby: všechny údaje o jedné osobě a jejích nejbližších příbuzných
//! pohromadě, jak je zobrazuje hlavní okno (rodiče, sourozenci, partneři, děti).

use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::model::{FamilyId, Name, PersonId, Sex};
use crate::relation;
use crate::store::{Store, StoreError, name_kind_from};

pub type MediaId = i64;

/// Pořadí událostí osoby podle života (tabulka `event e`), stejné jako v `eventOrder.ts`.
pub(crate) const EVENT_ORDER: &str = "CASE e.kind WHEN 'birth' THEN 0 WHEN 'baptism' THEN 1 \
     WHEN 'death' THEN 6 WHEN 'cremation' THEN 7 WHEN 'burial' THEN 8 WHEN 'probate' THEN 9 ELSE 5 END";

/// Pevné pořadí údajů u události bez ohledu na to, kdy byly přidány (SQL výraz pro `ORDER BY`);
/// stejné jako `DETAIL_ORDER` v `eventDetails.ts`. Stejné druhy zůstávají v pořadí zadání.
pub(crate) const DETAIL_ORDER: &str = "CASE kind WHEN 'midwife' THEN 0 WHEN 'godparent' THEN 1 \
     WHEN 'cause' THEN 2 WHEN 'last_rites' THEN 3 WHEN 'officiant' THEN 4 WHEN 'witness' THEN 5 \
     WHEN 'witnesses' THEN 6 ELSE 7 END";

/// Krátký odkaz na osobu pro rychlý přeskok (jméno a životní data).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonRef {
    pub id: PersonId,
    pub name: String,
    pub sex: Sex,
    pub living: bool,
    pub birth: Option<String>,
    pub death: Option<String>,
    pub portrait: Option<MediaId>,
    /// Části jména zvlášť, aby rozhraní mohlo ukázat rodné příjmení podle volby
    /// „Jména žen“ (`name` je jméno podle téže volby v době načtení, viz [`crate::names`]).
    #[serde(default)]
    pub given: String,
    #[serde(default)]
    pub surname: String,
    #[serde(default)]
    pub birth_surname: String,
    /// Má aspoň jedno manželství (druhé příjmení ženy je „provd.“, jinak „pozd.“).
    #[serde(default)]
    pub wedded: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EventDetail {
    pub kind: String,
    pub value: String,
    /// Osoba v rodokmenu, kterou údaj označuje (kmotr, svědek …), je-li propojená.
    #[serde(default)]
    pub person: Option<PersonId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardEvent {
    pub id: i64,
    /// Kód druhu události (`birth`, `death`, `marriage` …).
    pub kind: String,
    pub date: String,
    pub place: String,
    pub description: String,
    pub primary: bool,
    /// Údaj čeká na ověření v prameni (na kartě slovo „neověřené“).
    #[serde(default)]
    pub unverified: bool,
    /// Co a proč ověřit.
    #[serde(default)]
    pub verify_note: String,
    pub details: Vec<EventDetail>,
    /// Prameny, ze kterých údaje události pocházejí.
    #[serde(default)]
    pub citations: Vec<crate::sources::Citation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attribute {
    /// Kód údaje (`email`, `religion`, `custom1` …).
    pub kind: String,
    /// Název uživatelského pole, pokud ho rodokmen definuje.
    pub label: Option<String>,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardNote {
    /// `note` (doplňující text) nebo `registry` (informace o matrikách).
    pub kind: String,
    pub text: String,
}

/// Rodina, ve které osoba vyrůstala.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParentFamily {
    pub family_id: FamilyId,
    /// Vztah osoby k rodině (`birth`, `adopted` …); `birth` má rodina, ve které je aspoň
    /// jeden vlastní rodič a ze které se kreslí předci.
    pub relation: String,
    /// Vztah k otci a k matce zvlášť.
    pub father_relation: String,
    pub mother_relation: String,
    /// Otec nebo matka, které zatím nepotvrzuje pramen.
    pub father_unverified: bool,
    pub mother_unverified: bool,
    pub father: Option<PersonRef>,
    pub mother: Option<PersonRef>,
    /// Vlastní sourozenci, i z dalších svazků týchž dvou rodičů (rozvod a nová svatba).
    pub siblings: Vec<PersonRef>,
    /// Sourozenci z jiného svazku týchž rodičů a rodina, ve které jsou zapsaní.
    pub sibling_families: BTreeMap<PersonId, FamilyId>,
    /// Nevlastní sourozenci po otci (z jeho dalších svazků).
    pub paternal_half_siblings: Vec<PersonRef>,
    /// Nevlastní sourozenci po matce (z jejích dalších svazků).
    pub maternal_half_siblings: Vec<PersonRef>,
}

impl ParentFamily {
    /// Otec, je-li vlastní.
    pub fn own_father(&self) -> Option<&PersonRef> {
        self.father
            .as_ref()
            .filter(|_| self.father_relation == relation::BIRTH)
    }

    /// Matka, je-li vlastní.
    pub fn own_mother(&self) -> Option<&PersonRef> {
        self.mother
            .as_ref()
            .filter(|_| self.mother_relation == relation::BIRTH)
    }

    /// Společný vztah k oběma rodičům (k tomu, kdo je zapsaný); `None`, když se liší.
    pub fn common_relation(&self) -> Option<&str> {
        match (&self.father, &self.mother) {
            (Some(_), Some(_)) if self.father_relation != self.mother_relation => None,
            (Some(_), _) => Some(&self.father_relation),
            (None, Some(_)) => Some(&self.mother_relation),
            (None, None) => Some(&self.relation),
        }
    }
}

/// Partnerský svazek osoby a děti z něj.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Union {
    pub family_id: FamilyId,
    /// `partners`, `married` nebo `divorced`.
    pub kind: String,
    pub partner: Option<PersonRef>,
    pub events: Vec<CardEvent>,
    pub children: Vec<PersonRef>,
    /// Vztah dětí, kterým osoba z karty není vlastním rodičem (`adopted`, `step`, `foster`).
    #[serde(default)]
    pub child_relations: BTreeMap<PersonId, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaInfo {
    pub id: MediaId,
    /// `photo`, `document` nebo `file`.
    pub kind: String,
    pub title: String,
    pub year: String,
    pub comment: String,
    pub file_type: String,
    /// Soubor není uložený v rodokmenu, jen odkazovaný.
    pub linked_path: Option<String>,
    pub has_data: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonCard {
    pub person: PersonRef,
    pub names: Vec<Name>,
    pub locked: bool,
    /// Otec je neznámý (třeba u nemanželského dítěte), ne jen nevyplněný; v Ancestry 1 „otec neznámý“.
    pub father_unknown: bool,
    pub events: Vec<CardEvent>,
    pub attributes: Vec<Attribute>,
    pub notes: Vec<CardNote>,
    pub parents: Vec<ParentFamily>,
    pub unions: Vec<Union>,
    pub media: Vec<MediaInfo>,
    pub groups: Vec<String>,
    /// Čísla skupin osoby (pro zaškrtávání ve formuláři).
    pub group_ids: Vec<i64>,
    /// Prameny k osobě obecně (ne ke konkrétní události).
    pub citations: Vec<crate::sources::Citation>,
    /// Kde už se osoba hledala a co zbývá projít; prameny osoby to nejsou.
    #[serde(default)]
    pub searches: Vec<crate::sources::SourceSearch>,
    /// Kde je osoba zapsaná u cizích událostí (kmotr, svědek …).
    pub roles: Vec<crate::sources::EventRole>,
    /// Prarodiče a vnoučata (jen čísla osob, pro zvýraznění příbuzných v seznamu).
    #[serde(default)]
    pub grandparents: Vec<PersonId>,
    #[serde(default)]
    pub grandchildren: Vec<PersonId>,
    pub created_at: Option<String>,
    pub changed_at: Option<String>,
}

/// Obsah média pro zobrazení.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaContent {
    pub file_type: String,
    pub data: Vec<u8>,
}

static PERSON_REF_SQL: LazyLock<String> = LazyLock::new(|| {
    format!(
        "SELECT p.id, p.sex, p.living, p.portrait_media_id,
        (SELECT date_text FROM event WHERE person_id = p.id AND kind = 'birth' ORDER BY is_primary DESC, id LIMIT 1),
        (SELECT date_text FROM event WHERE person_id = p.id AND kind = 'death' ORDER BY is_primary DESC, id LIMIT 1),
        trim(coalesce(n.given, '')), trim(coalesce(n.surname, '')), trim(coalesce(b.surname, '')),
        {}
     FROM person p
     LEFT JOIN person_name n ON n.id = (SELECT id FROM person_name WHERE person_id = p.id ORDER BY kind <> 'primary', position LIMIT 1)
     LEFT JOIN person_name b ON b.id = (SELECT id FROM person_name WHERE person_id = p.id AND kind = 'birth' LIMIT 1)
     WHERE p.id = ?1",
        crate::names::wedded_sql()
    )
});

fn non_empty(s: Option<String>) -> Option<String> {
    s.filter(|s| !s.trim().is_empty())
}

impl Store {
    /// Odkaz na osobu (jméno, data narození a úmrtí, portrét).
    pub fn person_ref(&self, id: PersonId) -> Result<Option<PersonRef>, StoreError> {
        Ok(self
            .conn
            .prepare_cached(&PERSON_REF_SQL)?
            .query_row([id], |r| {
                let given: String = r.get(6)?;
                let surname: String = r.get(7)?;
                let birth_surname: String = r.get(8)?;
                Ok(PersonRef {
                    id: r.get(0)?,
                    sex: Sex::from_code(&r.get::<_, String>(1)?),
                    living: r.get(2)?,
                    portrait: r.get(3)?,
                    name: crate::names::full_name(&given, &surname, &birth_surname),
                    birth: non_empty(r.get(4)?),
                    death: non_empty(r.get(5)?),
                    given,
                    surname,
                    birth_surname,
                    wedded: r.get(9)?,
                })
            })
            .optional()?)
    }

    pub(crate) fn refs(
        &self,
        ids: impl IntoIterator<Item = PersonId>,
    ) -> Result<Vec<PersonRef>, StoreError> {
        let mut out = Vec::new();
        for id in ids {
            if let Some(r) = self.person_ref(id)? {
                out.push(r);
            }
        }
        Ok(out)
    }

    fn events_where(&self, column: &str, id: i64) -> Result<Vec<CardEvent>, StoreError> {
        let sql = format!(
            "SELECT e.id, e.kind, e.date_text, coalesce(pl.name, ''), e.description, e.is_primary, e.unverified, e.verify_note, e.sort_key
             FROM event e LEFT JOIN place pl ON pl.id = e.place_id
             WHERE e.{column} = ?1
             ORDER BY {EVENT_ORDER},
                      e.position IS NULL, e.position, e.sort_key IS NULL, e.sort_key, e.id"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let events = stmt
            .query_map([id], |r| {
                let event = CardEvent {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    date: r.get(2)?,
                    place: r.get(3)?,
                    description: r.get(4)?,
                    primary: r.get(5)?,
                    unverified: r.get(6)?,
                    verify_note: r.get(7)?,
                    details: Vec::new(),
                    citations: Vec::new(),
                };
                Ok((event, r.get::<_, Option<i64>>(8)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        // události svazku zůstávají v pořadí zadání
        let events = if column == "person_id" {
            crate::event_order::by_date(events, |(e, _)| e.kind.as_str(), |(_, key)| *key)
        } else {
            events
        };
        let mut events: Vec<CardEvent> = events.into_iter().map(|(e, _)| e).collect();
        let mut stmt = self.conn.prepare(
            &format!("SELECT kind, value, person_id FROM event_detail WHERE event_id = ?1 ORDER BY {DETAIL_ORDER}, id"),
        )?;
        for e in &mut events {
            e.details = stmt
                .query_map([e.id], |r| {
                    let (value, person): (String, Option<PersonId>) = (r.get(1)?, r.get(2)?);
                    Ok(EventDetail {
                        kind: crate::witness::kind_of(r.get(0)?, &value, person.is_some()),
                        value,
                        person,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            e.citations = crate::sources::read_citations(&self.conn, "event_id", e.id)?;
        }
        Ok(events)
    }

    /// Všechny svazky téže dvojice (po rozvodu se mohla vzít znovu) v pořadí, jak šly po sobě.
    /// S jedním známým partnerem jen rodina sama.
    pub(crate) fn couple_families(&self, family: FamilyId) -> Result<Vec<FamilyId>, StoreError> {
        let ids = self
            .conn
            .prepare_cached(
                "SELECT o.id FROM family f JOIN family o ON o.id = f.id
                     OR (o.partner1 = f.partner1 AND o.partner2 = f.partner2)
                     OR (o.partner1 = f.partner2 AND o.partner2 = f.partner1)
                 WHERE f.id = ?1
                 ORDER BY CASE WHEN o.partner1 = f.partner1 THEN o.position1 ELSE o.position2 END, o.id",
            )?
            .query_map([family], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(ids)
    }

    fn children_of(&self, family: FamilyId) -> Result<Vec<PersonId>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT person_id FROM family_child WHERE family_id = ?1 ORDER BY position, person_id",
        )?;
        let ids = stmt
            .query_map([family], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ids)
    }

    /// Celá karta osoby. Vrací `None`, pokud osoba neexistuje.
    pub fn person_card(&self, id: PersonId) -> Result<Option<PersonCard>, StoreError> {
        let Some(person) = self.person_ref(id)? else {
            return Ok(None);
        };
        let (locked, father_unknown, created_at, changed_at): (
            bool,
            bool,
            Option<String>,
            Option<String>,
        ) = self.conn.query_row(
            "SELECT locked, father_unknown, created_at, changed_at FROM person WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;

        let mut stmt = self.conn.prepare(
            "SELECT kind, given, surname, prefix_title, suffix_title
             FROM person_name WHERE person_id = ?1 ORDER BY position",
        )?;
        let names = stmt
            .query_map([id], |r| {
                Ok(Name {
                    kind: name_kind_from(&r.get::<_, String>(0)?),
                    given: r.get(1)?,
                    surname: r.get(2)?,
                    prefix_title: r.get(3)?,
                    suffix_title: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut stmt = self.conn.prepare(&format!(
            "SELECT a.kind, m.value, a.value FROM person_attribute a
             LEFT JOIN meta m ON m.key = a.kind || '_label'
             WHERE a.person_id = ?1 ORDER BY {}",
            crate::person_fields::ATTRIBUTE_ORDER
        ))?;
        let attributes = stmt
            .query_map([id], |r| {
                Ok(Attribute {
                    kind: r.get(0)?,
                    label: non_empty(r.get(1)?),
                    value: r.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut stmt = self
            .conn
            .prepare("SELECT kind, text FROM note WHERE person_id = ?1 ORDER BY id")?;
        let notes = stmt
            .query_map([id], |r| {
                Ok(CardNote {
                    kind: r.get(0)?,
                    text: r.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        // Rodiny, ve kterých je osoba dítětem.
        let mut parents = Vec::new();
        let unverified = relation::unverified::of_child(&self.conn, id)?;
        for link in relation::links(&self.conn, id)? {
            let family_id = link.family;
            let mut father = None;
            let mut mother = None;
            for p in link.partners() {
                let Some(r) = self.person_ref(p)? else {
                    continue;
                };
                match (r.sex, father.is_none(), mother.is_none()) {
                    (Sex::Female, _, true) => mother = Some(r),
                    (Sex::Male, true, _) | (Sex::Unknown, true, _) => father = Some(r),
                    (_, _, true) => mother = Some(r),
                    _ => father = Some(r),
                }
            }
            let own_family = self.children_of(family_id)?;
            let mut sibling_ids = Vec::new();
            let mut sibling_families = BTreeMap::new();
            for family in self.couple_families(family_id)? {
                for child in self.children_of(family)? {
                    if child == id || sibling_ids.contains(&child) {
                        continue;
                    }
                    sibling_ids.push(child);
                    if !own_family.contains(&child) {
                        sibling_families.insert(child, family);
                    }
                }
            }
            let half = |parent: &Option<PersonRef>| -> Result<Vec<PersonRef>, StoreError> {
                let Some(parent) = parent else {
                    return Ok(Vec::new());
                };
                let mut ids: Vec<PersonId> = self
                    .conn
                    .prepare(
                        "SELECT fc.person_id FROM family f JOIN family_child fc ON fc.family_id = f.id
                         WHERE (f.partner1 = ?1 OR f.partner2 = ?1) AND f.id <> ?2 AND fc.person_id <> ?3
                         ORDER BY CASE WHEN f.partner1 = ?1 THEN f.position1 ELSE f.position2 END, f.id, fc.position",
                    )?
                    .query_map(params![parent.id, family_id, id], |r| r.get(0))?
                    .collect::<Result<_, _>>()?;
                // dítě může být ve víc svazcích rodiče, vypíše se jednou; děti obou rodičů
                // jsou vlastní sourozenci
                let mut seen: HashSet<PersonId> = sibling_ids.iter().copied().collect();
                ids.retain(|&c| seen.insert(c));
                self.refs(ids)
            };
            let paternal_half_siblings = half(&father)?;
            let maternal_half_siblings = half(&mother)?;
            let siblings = self.refs(sibling_ids)?;
            let relation_to = |p: &Option<PersonRef>| {
                p.as_ref()
                    .map_or(link.relation(), |p| link.of(p.id))
                    .to_owned()
            };
            let is_unverified =
                |p: &Option<PersonRef>| p.as_ref().is_some_and(|p| unverified.contains(&p.id));
            parents.push(ParentFamily {
                family_id,
                relation: link.relation().to_owned(),
                father_relation: relation_to(&father),
                mother_relation: relation_to(&mother),
                father_unverified: is_unverified(&father),
                mother_unverified: is_unverified(&mother),
                paternal_half_siblings,
                maternal_half_siblings,
                father,
                mother,
                siblings,
                sibling_families,
            });
        }

        // Partnerské svazky osoby v pořadí, jak po sobě následovaly.
        let mut stmt = self.conn.prepare(
            "SELECT id, kind, CASE WHEN partner1 = ?1 THEN partner2 ELSE partner1 END,
                    CASE WHEN partner1 = ?1 THEN position1 ELSE position2 END AS pos
             FROM family WHERE partner1 = ?1 OR partner2 = ?1
             ORDER BY pos, id",
        )?;
        let rows = stmt
            .query_map([id], |r| {
                Ok((
                    r.get::<_, FamilyId>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<PersonId>>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut unions = Vec::new();
        for (family_id, kind, partner) in rows {
            let partner = match partner {
                Some(p) => self.person_ref(p)?,
                None => None,
            };
            let children = self.refs(self.children_of(family_id)?)?;
            let mut child_relations = BTreeMap::new();
            for child in &children {
                if let Some(link) = relation::link_in(&self.conn, family_id, child.id)?
                    && !link.is_own(id)
                {
                    child_relations.insert(child.id, link.of(id).to_owned());
                }
            }
            unions.push(Union {
                family_id,
                kind,
                partner,
                events: self.events_where("family_id", family_id)?,
                children,
                child_relations,
            });
        }

        let mut stmt = self.conn.prepare(
            "SELECT m.id, m.kind, m.title, m.year, m.comment, m.file_type, m.linked_path, m.data IS NOT NULL
             FROM media_link l JOIN media m ON m.id = l.media_id
             WHERE l.person_id = ?1 ORDER BY l.position, m.id",
        )?;
        let media = stmt
            .query_map([id], |r| {
                Ok(MediaInfo {
                    id: r.get(0)?,
                    kind: r.get(1)?,
                    title: r.get(2)?,
                    year: r.get(3)?,
                    comment: r.get(4)?,
                    file_type: r.get(5)?,
                    linked_path: r.get(6)?,
                    has_data: r.get(7)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut stmt = self.conn.prepare(
            "SELECT g.name FROM group_member gm JOIN person_group g ON g.id = gm.group_id
             WHERE gm.person_id = ?1 ORDER BY g.name COLLATE NOCASE",
        )?;
        let groups = stmt
            .query_map([id], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Some(PersonCard {
            events: self.events_where("person_id", id)?,
            person,
            names,
            locked,
            father_unknown,
            attributes,
            notes,
            parents,
            unions,
            media,
            groups,
            group_ids: self.person_groups(id)?,
            citations: crate::sources::read_citations(&self.conn, "person_id", id)?,
            searches: crate::sources::searches::read_searches(&self.conn, id)?,
            roles: self.event_roles(id)?,
            grandparents: self.generation(id, true)?,
            grandchildren: self.generation(id, false)?,
            created_at,
            changed_at,
        }))
    }

    /// Prarodiče (`up`), nebo vnoučata osoby: o dvě generace výš či níž.
    fn generation(&self, id: PersonId, up: bool) -> Result<Vec<PersonId>, StoreError> {
        let sql = if up {
            "SELECT f.partner1, f.partner2 FROM family f JOIN family_child fc ON fc.family_id = f.id
             WHERE fc.person_id = ?1"
        } else {
            "SELECT fc.person_id, NULL FROM family f JOIN family_child fc ON fc.family_id = f.id
             WHERE f.partner1 = ?1 OR f.partner2 = ?1"
        };
        let mut stmt = self.conn.prepare_cached(sql)?;
        let mut step = |ids: &[PersonId]| -> Result<Vec<PersonId>, StoreError> {
            let mut out = Vec::new();
            for &p in ids {
                let rows = stmt.query_map([p], |r| {
                    Ok([r.get::<_, Option<i64>>(0)?, r.get::<_, Option<i64>>(1)?])
                })?;
                for row in rows {
                    for q in row?.into_iter().flatten() {
                        if !out.contains(&q) {
                            out.push(q);
                        }
                    }
                }
            }
            Ok(out)
        };
        let first = step(&[id])?;
        let mut second = step(&first)?;
        second.retain(|&p| p != id);
        Ok(second)
    }

    /// Obsah média uloženého v rodokmenu. U odkazovaných souborů vrací `None`.
    pub fn media_content(&self, id: MediaId) -> Result<Option<MediaContent>, StoreError> {
        Ok(self
            .conn
            .query_row(
                "SELECT file_type, data FROM media WHERE id = ?1 AND data IS NOT NULL",
                params![id],
                |r| {
                    Ok(MediaContent {
                        file_type: crate::media::paths::safe_ext(&r.get::<_, String>(0)?),
                        data: r.get(1)?,
                    })
                },
            )
            .optional()?)
    }

    /// Velikost média v bajtech, aniž by se četl jeho obsah (nedostupné = 0).
    pub(crate) fn media_size(&self, id: MediaId) -> Result<usize, StoreError> {
        let (stored, linked): (Option<i64>, Option<String>) = self.conn.query_row(
            "SELECT length(data), linked_path FROM media WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(match (stored, linked) {
            (Some(n), _) => usize::try_from(n).unwrap_or(0),
            (None, Some(path)) => std::fs::metadata(path)
                .map_or(0, |m| usize::try_from(m.len()).unwrap_or(usize::MAX)),
            (None, None) => 0,
        })
    }

    /// Nejvýš `len` prvních bajtů média uloženého v rodokmenu.
    pub(crate) fn media_start(&self, id: MediaId, len: u32) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.conn.query_row(
            "SELECT substr(data, 1, ?2) FROM media WHERE id = ?1",
            params![id, len],
            |r| r.get(0),
        )?)
    }

    /// Odkazovaný soubor média (u médií, která nejsou uložena přímo v rodokmenu).
    pub fn media_linked_path(&self, id: MediaId) -> Result<Option<String>, StoreError> {
        Ok(self
            .conn
            .query_row(
                "SELECT linked_path FROM media WHERE id = ?1",
                params![id],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten())
    }
}
