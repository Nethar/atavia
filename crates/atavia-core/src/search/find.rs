//! Rozšířené hledání: slova ve zvolených polích a data událostí (přesně, od–do, po, před).

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::card::PersonRef;
use crate::date::GenDate;
use crate::model::PersonId;
use crate::store::{Store, StoreError};

use super::words::Words;

/// Nejvýš tolik výsledků se vrátí (víc by seznam stejně nikdo neprošel).
pub const MAX_HITS: usize = 2000;

/// Pole, ve kterých se hledají slova (jako v Ancestry 1, s několika navíc).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextField {
    Given,
    Surname,
    BirthSurname,
    Titles,
    Ident,
    BirthPlace,
    BaptismPlace,
    Godparents,
    DeathPlace,
    BurialPlace,
    DeathCause,
    /// Porodní bába u narození.
    Midwife,
    /// Kdo křtil (oddávající u křtu).
    BaptizedBy,
    /// Kdo biřmoval (oddávající u biřmování).
    ConfirmedBy,
    /// Kdo zaopatřil umírajícího.
    LastRites,
    /// Kdo pohřbil (oddávající u pohřbu).
    BuriedBy,
    /// Popis události osoby (bydliště, vzdělání a povolání mají vlastní pole).
    EventNote,
    MarriagePlace,
    Officiant,
    Witnesses,
    Residence,
    Education,
    Occupation,
    Religion,
    Nationality,
    Citizenship,
    Contacts,
    Custom,
    Notes,
    Registry,
    /// Místo ostatních událostí osoby i svazku (ty hlavní mají vlastní pole).
    EventPlace,
    /// Prameny u údajů: název pramene, strana a přepis zápisu.
    Citations,
    /// Názvy a popisy fotek, dokumentů a souborů osoby.
    Media,
    /// Data všech událostí osoby i svazku; nález má místo kódu pole druh události.
    Dates,
}

impl TextField {
    /// Dotaz vracející dvojice (osoba, text) pro dané pole. Při `wide` se u míst
    /// hledá i v jiných názvech místa a v názvech nadřazených míst.
    fn sql(self, wide: bool) -> String {
        let sql = self.base_sql(if wide { "wide" } else { "place" });
        if wide && sql.contains("wide pl") {
            format!("{WIDE_PLACES} {sql}")
        } else {
            sql
        }
    }

    fn base_sql(self, place: &str) -> String {
        // Události rodiny (sňatek) patří oběma partnerům.
        const PARTNERS: &str = "(SELECT id, partner1 AS pid FROM family WHERE partner1 IS NOT NULL
             UNION ALL SELECT id, partner2 FROM family WHERE partner2 IS NOT NULL)";
        let event_place = |kind: &str| {
            format!(
                "SELECT e.person_id, pl.name FROM event e JOIN {place} pl ON pl.id = e.place_id
                 WHERE e.kind = '{kind}' AND e.person_id IS NOT NULL"
            )
        };
        let person_detail = |kind: &str| {
            format!(
                "SELECT e.person_id, d.value FROM event_detail d JOIN event e ON e.id = d.event_id
                 WHERE d.kind = '{kind}' AND e.person_id IS NOT NULL"
            )
        };
        let event_detail = |event: &str, kind: &str| {
            format!(
                "SELECT e.person_id, d.value FROM event_detail d JOIN event e ON e.id = d.event_id
                 WHERE d.kind = '{kind}' AND e.kind = '{event}' AND e.person_id IS NOT NULL"
            )
        };
        let family_detail = |kind: &str| {
            format!(
                "SELECT p.pid, d.value FROM event_detail d JOIN event e ON e.id = d.event_id
                 JOIN {PARTNERS} p ON p.id = e.family_id WHERE d.kind = '{kind}'"
            )
        };
        let description = |kind: &str| {
            format!(
                "SELECT e.person_id, trim(e.description || ' ' || coalesce(pl.name, ''))
                 FROM event e LEFT JOIN {place} pl ON pl.id = e.place_id
                 WHERE e.kind = '{kind}' AND e.person_id IS NOT NULL"
            )
        };
        let attribute =
            |cond: &str| format!("SELECT person_id, value FROM person_attribute WHERE {cond}");
        match self {
            TextField::Given => "SELECT person_id, given FROM person_name".into(),
            TextField::Surname => {
                "SELECT person_id, surname FROM person_name WHERE kind <> 'birth'".into()
            }
            TextField::BirthSurname => {
                "SELECT person_id, surname FROM person_name WHERE kind = 'birth'".into()
            }
            TextField::Titles => {
                "SELECT person_id, trim(prefix_title || ' ' || suffix_title) FROM person_name"
                    .into()
            }
            TextField::Ident => {
                "SELECT id, coalesce(nullif(trim(legacy_id), ''), CAST(id AS TEXT)) FROM person"
                    .into()
            }
            TextField::BirthPlace => event_place("birth"),
            TextField::BaptismPlace => event_place("baptism"),
            TextField::Godparents => person_detail("godparent"),
            TextField::DeathPlace => event_place("death"),
            TextField::BurialPlace => event_place("burial"),
            TextField::DeathCause => person_detail("cause"),
            TextField::Midwife => event_detail("birth", "midwife"),
            TextField::BaptizedBy => event_detail("baptism", "officiant"),
            TextField::ConfirmedBy => event_detail("confirmation", "officiant"),
            TextField::EventNote => format!(
                "SELECT person_id, description FROM event
                 WHERE person_id IS NOT NULL AND description <> ''
                   AND kind NOT IN ('residence', 'education', 'occupation')
                 UNION ALL SELECT p.pid, e.description FROM event e
                 JOIN {PARTNERS} p ON p.id = e.family_id WHERE e.description <> ''"
            ),
            TextField::LastRites => event_detail("death", "last_rites"),
            TextField::BuriedBy => event_detail("burial", "officiant"),
            TextField::MarriagePlace => format!(
                "SELECT p.pid, pl.name FROM event e JOIN {place} pl ON pl.id = e.place_id
                 JOIN {PARTNERS} p ON p.id = e.family_id WHERE e.kind = 'marriage'"
            ),
            TextField::Officiant => family_detail("officiant"),
            TextField::Witnesses => {
                // starší soubory mají svědky v jednom údaji, program je zapisuje po jednom
                format!("{} OR d.kind = 'witness'", family_detail("witnesses"))
            }
            TextField::Residence => description("residence"),
            TextField::Education => description("education"),
            TextField::Occupation => description("occupation"),
            TextField::Religion => attribute("kind = 'religion'"),
            TextField::Nationality => attribute("kind = 'nationality'"),
            TextField::Citizenship => attribute("kind = 'citizenship'"),
            TextField::Contacts => attribute("kind IN ('email', 'phone', 'web')"),
            TextField::Custom => attribute("kind LIKE 'custom%'"),
            TextField::Notes => "SELECT person_id, text FROM note WHERE kind = 'note'".into(),
            TextField::Registry => {
                "SELECT person_id, text FROM note WHERE kind = 'registry'".into()
            }
            TextField::EventPlace => format!(
                "SELECT e.person_id, pl.name FROM event e JOIN {place} pl ON pl.id = e.place_id
                 WHERE e.person_id IS NOT NULL AND e.kind NOT IN ('birth', 'baptism', 'death',
                       'burial', 'residence', 'education', 'occupation')
                 UNION ALL SELECT p.pid, pl.name FROM event e JOIN {place} pl ON pl.id = e.place_id
                 JOIN {PARTNERS} p ON p.id = e.family_id WHERE e.kind <> 'marriage'"
            ),
            TextField::Citations => format!(
                "SELECT coalesce(c.person_id, e.person_id, p.pid),
                        s.title || ' ' || c.page || ' ' || c.note
                 FROM citation c JOIN source s ON s.id = c.source_id
                 LEFT JOIN event e ON e.id = c.event_id
                 LEFT JOIN {PARTNERS} p ON p.id = e.family_id
                 WHERE coalesce(c.person_id, e.person_id, p.pid) IS NOT NULL"
            ),
            TextField::Media => "SELECT l.person_id, trim(m.title || ' ' || m.comment)
                 FROM media_link l JOIN media m ON m.id = l.media_id"
                .into(),
            TextField::Dates => format!(
                "SELECT person_id, date_text, kind FROM event
                 WHERE person_id IS NOT NULL AND date_text <> ''
                 UNION ALL SELECT p.pid, e.date_text, e.kind FROM event e
                 JOIN {PARTNERS} p ON p.id = e.family_id WHERE e.date_text <> ''"
            ),
        }
    }
}

/// Místa s rozšířeným názvem pro hledání: „Brno (Brünn, Morava, Česko)“ – vlastní
/// název, jiné a historické názvy a názvy všech nadřazených míst (i jejich jiné názvy).
pub(super) const WIDE_PLACES: &str = "WITH RECURSIVE
    up(start, id, depth) AS (
        SELECT id, id, 0 FROM place
        UNION SELECT up.start, p.parent, up.depth + 1 FROM up JOIN place p ON p.id = up.id
              WHERE p.parent IS NOT NULL AND up.depth < 50),
    alias(start, n, depth) AS (
        SELECT up.start, pl.name, up.depth FROM up JOIN place pl ON pl.id = up.id
              WHERE up.depth > 0
        UNION ALL SELECT up.start, pn.name, up.depth FROM up
              JOIN place_name pn ON pn.place_id = up.id),
    wide(id, name) AS (
        SELECT p.id, p.name || coalesce(' (' || (SELECT group_concat(n, ', ') FROM
            (SELECT a.n FROM alias a WHERE a.start = p.id AND a.n <> p.name
             AND trim(a.n) <> '' GROUP BY a.n ORDER BY min(a.depth), a.n)) || ')', '')
        FROM place p)";

/// Hledání slov. Osoba vyhovuje, když každé slovo najde v některém ze zvolených polí.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextQuery {
    pub text: String,
    pub fields: Vec<TextField>,
    /// U míst hledat i v jiných (historických, cizojazyčných) názvech a v nadřazených
    /// místech, takže „Morava“ najde i narozené v Brně.
    #[serde(default)]
    pub place_hierarchy: bool,
}

/// Datum, podle kterého se hledá.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateField {
    Birth,
    Baptism,
    Death,
    Burial,
    Marriage,
    Divorce,
}

impl DateField {
    fn code(self) -> &'static str {
        match self {
            DateField::Birth => "birth",
            DateField::Baptism => "baptism",
            DateField::Death => "death",
            DateField::Burial => "burial",
            DateField::Marriage => "marriage",
            DateField::Divorce => "divorce",
        }
    }
}

/// Jak porovnat datum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateMode {
    /// V daný den, měsíc nebo rok.
    Exact,
    /// Od – do (včetně).
    Between,
    /// Ten den a později.
    After,
    /// Ten den a dříve.
    Before,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DateQuery {
    pub fields: Vec<DateField>,
    pub mode: DateMode,
    pub from: String,
    #[serde(default)]
    pub to: String,
}

/// Údaj, ve kterém se osoba našla.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HitMatch {
    /// Kód pole (`birth_place` …), u data druh události (`marriage` …).
    pub field: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchHit {
    pub person: PersonRef,
    pub matches: Vec<HitMatch>,
}

/// Výsledky hledání. `total` je počet všech nalezených osob, i když se jich vrátí méně.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    pub total: usize,
}

pub(super) fn code<T: Serialize>(v: T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn invalid(msg: impl Into<String>) -> StoreError {
    StoreError::Invalid(msg.into())
}

/// Rozmezí dnů zadaného data pro hledání.
fn query_span(text: &str, what: &str) -> Result<(i64, i64), StoreError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(invalid(tr!("search.enter", what = what)));
    }
    GenDate::parse_legacy(text)
        .as_ref()
        .and_then(crate::check::date_span)
        .ok_or_else(|| invalid(tr!("search.bad_date", date = text)))
}

impl Store {
    /// Osoba, text a u dat událostí druh události.
    fn field_rows(&self, sql: &str) -> Result<Vec<(PersonId, String, Option<String>)>, StoreError> {
        let mut stmt = self.conn.prepare(sql)?;
        let with_kind = stmt.column_count() > 2;
        let rows = stmt
            .query_map([], |r| {
                let kind = if with_kind { r.get(2)? } else { None };
                Ok((
                    r.get::<_, PersonId>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    kind,
                ))
            })?
            .filter_map(|r| match r {
                Ok((id, Some(v), kind)) if !v.trim().is_empty() => Some(Ok((id, v, kind))),
                Ok(_) => None,
                Err(e) => Some(Err(e)),
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Seřadí nalezené osoby podle jména a doplní jejich odkazy.
    fn hits(&self, found: BTreeMap<PersonId, Vec<HitMatch>>) -> Result<SearchResult, StoreError> {
        let total = found.len();
        let mut hits = Vec::new();
        for (id, matches) in found {
            if let Some(person) = self.person_ref(id)? {
                hits.push(SearchHit { person, matches });
            }
        }
        hits.sort_by(|a, b| {
            crate::web::data::cmp_cs(&a.person.name, &b.person.name)
                .then_with(|| a.person.id.cmp(&b.person.id))
        });
        hits.truncate(MAX_HITS);
        Ok(SearchResult { hits, total })
    }

    /// Hledání slov ve zvolených polích, bez ohledu na velikost písmen a diakritiku.
    pub fn search_text(&self, query: &TextQuery) -> Result<SearchResult, StoreError> {
        let words = Words::parse(&query.text);
        if words.0.is_empty() {
            return Err(invalid(tr!("search.no_words")));
        }
        if query.fields.is_empty() {
            return Err(invalid(tr!("search.no_fields")));
        }
        let mut fields = query.fields.clone();
        fields.sort();
        fields.dedup();
        // pro každou osobu: která slova se našla a ve kterých údajích
        let mut found: HashMap<PersonId, (u32, Vec<HitMatch>)> = HashMap::new();
        let mut buf = String::new();
        for field in fields {
            for (id, value, kind) in self.field_rows(&field.sql(query.place_hierarchy))? {
                let mask = words.mask(&mut buf, &value, field == TextField::Dates);
                if mask == 0 {
                    continue;
                }
                let entry = found.entry(id).or_default();
                entry.0 |= mask;
                let m = HitMatch {
                    field: kind.unwrap_or_else(|| code(field)),
                    value: value.trim().to_string(),
                };
                if !entry.1.contains(&m) {
                    entry.1.push(m);
                }
            }
        }
        let found = found
            .into_iter()
            .filter(|(_, (seen, _))| *seen == words.all())
            .map(|(id, (_, m))| (id, m))
            .collect();
        self.hits(found)
    }

    /// Hledání podle data narození, křtu, úmrtí, pohřbu, sňatku nebo rozvodu.
    /// Neúplná a přibližná data vyhovují, když se jejich možné rozmezí s hledaným překrývá.
    pub fn search_dates(&self, query: &DateQuery) -> Result<SearchResult, StoreError> {
        if query.fields.is_empty() {
            return Err(invalid(tr!("search.no_events")));
        }
        const OPEN: i64 = i64::MAX / 2;
        let (min, max) = match query.mode {
            DateMode::Exact => query_span(&query.from, &tr!("search.date"))?,
            DateMode::After => (query_span(&query.from, &tr!("search.date"))?.0, OPEN),
            DateMode::Before => (-OPEN, query_span(&query.from, &tr!("search.date"))?.1),
            DateMode::Between => {
                let from = query_span(&query.from, &tr!("search.start_date"))?;
                let to = query_span(&query.to, &tr!("search.end_date"))?;
                if from.0 > to.1 {
                    return Err(invalid(tr!("search.range_reversed")));
                }
                (from.0, to.1)
            }
        };
        let mut found: BTreeMap<PersonId, Vec<HitMatch>> = BTreeMap::new();
        let mut fields = query.fields.clone();
        fields.sort();
        fields.dedup();
        for field in fields {
            let kind = field.code();
            let sql = match field {
                DateField::Marriage | DateField::Divorce => format!(
                    "SELECT p.pid, e.date_json, e.date_text FROM event e
                     JOIN (SELECT id, partner1 AS pid FROM family WHERE partner1 IS NOT NULL
                           UNION ALL SELECT id, partner2 FROM family WHERE partner2 IS NOT NULL) p
                       ON p.id = e.family_id
                     WHERE e.kind = '{kind}' AND e.date_json IS NOT NULL"
                ),
                _ => format!(
                    "SELECT person_id, date_json, date_text FROM event
                     WHERE kind = '{kind}' AND person_id IS NOT NULL AND date_json IS NOT NULL"
                ),
            };
            let mut stmt = self.conn.prepare(&sql)?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, PersonId>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            for (id, json, text) in rows {
                let Some((a, b)) = serde_json::from_str::<GenDate>(&json)
                    .ok()
                    .as_ref()
                    .and_then(crate::check::date_span)
                else {
                    continue;
                };
                if a <= max && b >= min {
                    found.entry(id).or_default().push(HitMatch {
                        field: kind.to_string(),
                        value: text,
                    });
                }
            }
        }
        self.hits(found)
    }
}
