//! Export osob do tabulky (CSV, XLSX) s volbou sloupců.
//! Nahrazuje „Export TXT pro Excel“ z Ancestry 1.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::card::{CardEvent, PersonCard};
use crate::model::{NameKind, Sex};
use crate::store::{Store, StoreError};

use super::data::{Dataset, Entry, Selection};

/// Sloupec tabulky.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Column {
    Ident,
    Given,
    Surname,
    BirthSurname,
    TitleBefore,
    TitleAfter,
    Sex,
    Living,
    BirthDate,
    BirthPlace,
    BirthCoords,
    BaptismDate,
    BaptismPlace,
    DeathDate,
    DeathPlace,
    DeathCoords,
    DeathCause,
    Age,
    BurialDate,
    BurialPlace,
    FatherIdent,
    FatherName,
    MotherIdent,
    MotherName,
    PartnerIdents,
    PartnerNames,
    MarriageDate,
    MarriagePlace,
    MarriageCoords,
    Children,
    Residence,
    Education,
    Occupation,
    Religion,
    Nationality,
    Citizenship,
    Email,
    Phone,
    Web,
    Custom1,
    Custom2,
    Custom3,
    Custom4,
    Custom5,
    Groups,
    Note,
}

impl Column {
    /// Všechny sloupce v pořadí nabídky.
    pub const ALL: [Column; 46] = [
        Column::Ident,
        Column::Given,
        Column::Surname,
        Column::BirthSurname,
        Column::TitleBefore,
        Column::TitleAfter,
        Column::Sex,
        Column::Living,
        Column::BirthDate,
        Column::BirthPlace,
        Column::BirthCoords,
        Column::BaptismDate,
        Column::BaptismPlace,
        Column::DeathDate,
        Column::DeathPlace,
        Column::DeathCoords,
        Column::DeathCause,
        Column::Age,
        Column::BurialDate,
        Column::BurialPlace,
        Column::FatherIdent,
        Column::FatherName,
        Column::MotherIdent,
        Column::MotherName,
        Column::PartnerIdents,
        Column::PartnerNames,
        Column::MarriageDate,
        Column::MarriagePlace,
        Column::MarriageCoords,
        Column::Children,
        Column::Residence,
        Column::Education,
        Column::Occupation,
        Column::Religion,
        Column::Nationality,
        Column::Citizenship,
        Column::Email,
        Column::Phone,
        Column::Web,
        Column::Custom1,
        Column::Custom2,
        Column::Custom3,
        Column::Custom4,
        Column::Custom5,
        Column::Groups,
        Column::Note,
    ];

    /// Výchozí výběr sloupců (jako zaškrtnuté položky v Ancestry 1).
    pub const DEFAULT: [Column; 10] = [
        Column::Ident,
        Column::Given,
        Column::Surname,
        Column::BirthSurname,
        Column::Sex,
        Column::BirthDate,
        Column::BirthPlace,
        Column::DeathDate,
        Column::DeathPlace,
        Column::Occupation,
    ];

    pub fn label(self) -> String {
        crate::i18n::text(match self {
            Column::Ident => "table.ident",
            Column::Given => "table.given",
            Column::Surname => "table.surname",
            Column::BirthSurname => "table.birth_surname",
            Column::TitleBefore => "table.title_before",
            Column::TitleAfter => "table.title_after",
            Column::Sex => "table.sex",
            Column::Living => "table.living",
            Column::BirthDate => "table.birth_date",
            Column::BirthPlace => "table.birth_place",
            Column::BirthCoords => "table.birth_coords",
            Column::BaptismDate => "table.baptism_date",
            Column::BaptismPlace => "table.baptism_place",
            Column::DeathDate => "table.death_date",
            Column::DeathPlace => "table.death_place",
            Column::DeathCoords => "table.death_coords",
            Column::Age => "table.age",
            Column::DeathCause => "table.death_cause",
            Column::BurialDate => "table.burial_date",
            Column::BurialPlace => "table.burial_place",
            Column::FatherIdent => "table.father_ident",
            Column::FatherName => "table.father_name",
            Column::MotherIdent => "table.mother_ident",
            Column::MotherName => "table.mother_name",
            Column::PartnerIdents => "table.partner_idents",
            Column::PartnerNames => "table.partner_names",
            Column::MarriageDate => "table.marriage_date",
            Column::MarriagePlace => "table.marriage_place",
            Column::MarriageCoords => "table.marriage_coords",
            Column::Children => "table.children",
            Column::Residence => "table.residence",
            Column::Education => "table.education",
            Column::Occupation => "table.occupation",
            Column::Religion => "table.religion",
            Column::Nationality => "table.nationality",
            Column::Citizenship => "table.citizenship",
            Column::Email => "table.email",
            Column::Phone => "table.phone",
            Column::Web => "table.web",
            Column::Custom1 => "table.custom_1",
            Column::Custom2 => "table.custom_2",
            Column::Custom3 => "table.custom_3",
            Column::Custom4 => "table.custom_4",
            Column::Custom5 => "table.custom_5",
            Column::Groups => "table.groups",
            Column::Note => "table.note",
        })
        .to_string()
    }

    fn custom_index(self) -> Option<usize> {
        match self {
            Column::Custom1 => Some(1),
            Column::Custom2 => Some(2),
            Column::Custom3 => Some(3),
            Column::Custom4 => Some(4),
            Column::Custom5 => Some(5),
            _ => None,
        }
    }
}

/// Sloupec pro nabídku v okně exportu.
#[derive(Debug, Clone, Serialize)]
pub struct ColumnInfo {
    pub column: Column,
    pub label: String,
    pub default: bool,
}

/// Sloupce s popisky; uživatelská pole nesou název z rodokmenu, nepojmenovaná se nenabízejí,
/// pokud je nikdo nevyplnil.
pub fn columns(store: &Store) -> Result<Vec<ColumnInfo>, StoreError> {
    let used: Vec<String> = {
        let mut stmt = store.conn.prepare(
            "SELECT DISTINCT kind FROM person_attribute WHERE kind LIKE 'custom%' AND trim(value) <> ''",
        )?;
        stmt.query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?
    };
    let names = store.custom_labels()?;
    let mut out = Vec::new();
    for c in Column::ALL {
        let label = match c.custom_index() {
            Some(i) => match names.get(i - 1) {
                Some(l) if !l.trim().is_empty() => l.clone(),
                _ if used.contains(&format!("custom{i}")) => c.label().to_string(),
                _ => continue,
            },
            None => c.label().to_string(),
        };
        out.push(ColumnInfo {
            column: c,
            label,
            default: Column::DEFAULT.contains(&c),
        });
    }
    Ok(out)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TableOptions {
    pub columns: Vec<Column>,
    pub selection: Selection,
    /// První řádek s názvy sloupců.
    pub header: bool,
    /// Data ve tvaru 1885-03-12 (řadí se správně i jako text, i před rokem 1900).
    pub iso_dates: bool,
}

/// Hotová tabulka (záhlaví a řádky textu).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Table {
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

fn first<'a>(events: &'a [CardEvent], kind: &str) -> Option<&'a CardEvent> {
    events
        .iter()
        .filter(|e| e.kind == kind)
        .max_by_key(|e| e.primary)
}

/// Text události pro buňku: popis, místo a datum (např. „učitel, Praha (1920–1935)“).
pub(crate) fn event_text(e: &CardEvent) -> String {
    let main = [e.description.trim(), e.place.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    match (main.is_empty(), e.date.trim().is_empty()) {
        (_, true) => main,
        (true, false) => e.date.trim().to_string(),
        (false, false) => format!("{main} ({})", e.date.trim()),
    }
}

fn detail(e: Option<&CardEvent>, kind: &str) -> String {
    e.map(|e| {
        e.details
            .iter()
            .filter(|d| d.kind == kind)
            .map(|d| d.value.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    })
    .unwrap_or_default()
}

fn attr(card: &PersonCard, kind: &str) -> String {
    card.attributes
        .iter()
        .filter(|a| a.kind == kind && !a.value.trim().is_empty())
        .map(|a| a.value.trim())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Nadřazené místo, zeměpisná šířka a délka.
type PlaceRow = (Option<i64>, Option<f64>, Option<f64>);

/// Souřadnice míst událostí (číslo události → „šířka, délka“); místo bez souřadnic
/// převezme souřadnice nadřazeného místa (obec v okrese apod.).
fn event_coords(store: &Store) -> Result<HashMap<i64, String>, StoreError> {
    let places: HashMap<i64, PlaceRow> = store
        .conn
        .prepare("SELECT id, parent, lat, lon FROM place")?
        .query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))?
        .collect::<Result<_, _>>()?;
    let resolve = |mut id: i64| {
        // nejvýš 20 úrovní (ochrana proti zacyklení)
        for _ in 0..20 {
            let (parent, lat, lon) = places.get(&id)?;
            if let (Some(lat), Some(lon)) = (lat, lon) {
                return Some(format!("{lat:.5}, {lon:.5}"));
            }
            id = (*parent)?;
        }
        None
    };
    let mut out = HashMap::new();
    let mut stmt = store
        .conn
        .prepare("SELECT id, place_id FROM event WHERE place_id IS NOT NULL")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
    for row in rows {
        let (event, place) = row?;
        if let Some(c) = resolve(place) {
            out.insert(event, c);
        }
    }
    Ok(out)
}

/// Věk v celých letech: u zemřelého věk při úmrtí, u žijícího dnešní věk.
fn age(entry: &Entry, birth: &str, death: &str) -> String {
    if birth.trim().is_empty() || (!entry.summary.living && death.trim().is_empty()) {
        return String::new();
    }
    let to = (!entry.summary.living).then_some(death);
    crate::tree::age_between(birth, to)
        .map(|a| a.to_string())
        .unwrap_or_default()
}

fn cell(entry: &Entry, data: &Dataset, coords: &HashMap<i64, String>, column: Column) -> String {
    let card = &entry.card;
    let s = &entry.summary;
    let ev = |kind| first(&card.events, kind);
    let date = |kind| ev(kind).map(|e| e.date.clone()).unwrap_or_default();
    let place = |kind| ev(kind).map(|e| e.place.clone()).unwrap_or_default();
    let all = |kind: &str| {
        card.events
            .iter()
            .filter(|e| e.kind == kind)
            .map(event_text)
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("; ")
    };
    let name = card
        .names
        .iter()
        .find(|n| n.kind == NameKind::Primary)
        .or(card.names.first());
    let parents = card.parents.first();
    let coords_of = |e: Option<&CardEvent>| {
        e.and_then(|e| coords.get(&e.id).cloned())
            .unwrap_or_default()
    };
    // sňatky ze všech svazků (víc sňatků oddělí středník)
    let marriages = || {
        card.unions
            .iter()
            .filter_map(|u| first(&u.events, "marriage"))
            .collect::<Vec<_>>()
    };
    let join = |items: Vec<String>| {
        if items.iter().all(|i| i.trim().is_empty()) {
            String::new()
        } else {
            items.join("; ")
        }
    };
    let ident = |id| data.idents.get(&id).cloned().unwrap_or_default();
    match column {
        Column::Ident => s.ident.clone(),
        Column::Given => s.given.clone(),
        Column::Surname => s.surname.clone(),
        Column::BirthSurname => s.birth_surname.clone(),
        Column::TitleBefore => name.map(|n| n.prefix_title.clone()).unwrap_or_default(),
        Column::TitleAfter => name.map(|n| n.suffix_title.clone()).unwrap_or_default(),
        Column::Sex => match s.sex {
            Sex::Male => tr!("table.male"),
            Sex::Female => tr!("table.female"),
            Sex::Unknown => String::new(),
        },
        Column::Living => {
            if s.living {
                tr!("table.yes")
            } else {
                tr!("table.no")
            }
        }
        Column::BirthDate => date("birth"),
        Column::BirthPlace => place("birth"),
        Column::BirthCoords => coords_of(ev("birth")),
        Column::BaptismDate => date("baptism"),
        Column::BaptismPlace => place("baptism"),
        // Jako v Ancestry 1: u zemřelého bez data otazník, u žijícího nic.
        Column::DeathDate => match (s.living, date("death")) {
            (true, _) => String::new(),
            (false, d) if d.trim().is_empty() => "?".into(),
            (false, d) => d,
        },
        Column::DeathPlace => place("death"),
        Column::DeathCoords => coords_of(ev("death")),
        Column::Age => age(entry, &date("birth"), &date("death")),
        Column::DeathCause => detail(ev("death"), "cause"),
        Column::BurialDate => date("burial"),
        Column::BurialPlace => place("burial"),
        Column::FatherIdent => parents
            .and_then(|p| p.father.as_ref())
            .map(|p| ident(p.id))
            .unwrap_or_default(),
        Column::FatherName => parents
            .and_then(|p| p.father.as_ref())
            .map(|p| p.name.clone())
            .unwrap_or_default(),
        Column::MotherIdent => parents
            .and_then(|p| p.mother.as_ref())
            .map(|p| ident(p.id))
            .unwrap_or_default(),
        Column::MotherName => parents
            .and_then(|p| p.mother.as_ref())
            .map(|p| p.name.clone())
            .unwrap_or_default(),
        Column::PartnerIdents => card
            .unions
            .iter()
            .filter_map(|u| u.partner.as_ref().map(|p| ident(p.id)))
            .collect::<Vec<_>>()
            .join(", "),
        Column::PartnerNames => card
            .unions
            .iter()
            .filter_map(|u| u.partner.as_ref().map(|p| p.name.clone()))
            .collect::<Vec<_>>()
            .join(", "),
        Column::MarriageDate => join(marriages().iter().map(|e| e.date.clone()).collect()),
        Column::MarriagePlace => join(marriages().iter().map(|e| e.place.clone()).collect()),
        Column::MarriageCoords => join(
            marriages()
                .into_iter()
                .map(|e| coords_of(Some(e)))
                .collect(),
        ),
        Column::Children => {
            let n: usize = card.unions.iter().map(|u| u.children.len()).sum();
            if n == 0 { String::new() } else { n.to_string() }
        }
        Column::Residence => all("residence"),
        Column::Education => all("education"),
        Column::Occupation => all("occupation"),
        Column::Religion => attr(card, "religion"),
        Column::Nationality => attr(card, "nationality"),
        Column::Citizenship => attr(card, "citizenship"),
        Column::Email => attr(card, "email"),
        Column::Phone => attr(card, "phone"),
        Column::Web => attr(card, "web"),
        Column::Custom1 | Column::Custom2 | Column::Custom3 | Column::Custom4 | Column::Custom5 => {
            attr(
                card,
                &format!("custom{}", column.custom_index().unwrap_or(1)),
            )
        }
        Column::Groups => card.groups.join("; "),
        Column::Note => card
            .notes
            .iter()
            .filter(|n| n.kind == "note")
            .map(|n| n.text.trim())
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

impl Column {
    /// Sloupec s datem události.
    fn is_date(self) -> bool {
        matches!(
            self,
            Column::BirthDate
                | Column::BaptismDate
                | Column::DeathDate
                | Column::BurialDate
                | Column::MarriageDate
        )
    }
}

/// Přepíše data v textu („12.3.1885“, „3.1885“) do tvaru 1885-03-12 a 1885-03; samotný rok
/// a slova jako „okolo“ nebo „mezi … a …“ zůstanou, jak jsou.
pub fn iso_dates(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        // číslo smí začít jen tam, kde nepokračuje jiné číslo
        if chars[i].is_ascii_digit() && (i == 0 || !chars[i - 1].is_ascii_digit()) {
            let mut parts: Vec<String> = Vec::new();
            let mut j = i;
            loop {
                let start = j;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    j += 1;
                }
                parts.push(chars[start..j].iter().collect());
                if parts.len() < 3
                    && j + 1 < chars.len()
                    && chars[j] == '.'
                    && chars[j + 1].is_ascii_digit()
                {
                    j += 1;
                } else {
                    break;
                }
            }
            let small = |p: &str, max: u32| {
                p.len() <= 2 && p.parse::<u32>().is_ok_and(|n| (1..=max).contains(&n))
            };
            let year = |p: &str| p.len() <= 4 && p.parse::<u32>().is_ok();
            let iso = match parts.as_slice() {
                [d, m, y] if small(d, 31) && small(m, 12) && year(y) => {
                    Some(format!("{:0>4}-{:0>2}-{:0>2}", y, m, d))
                }
                [m, y] if small(m, 12) && y.len() == 4 && year(y) => Some(format!("{y}-{m:0>2}")),
                _ => None,
            };
            match iso {
                Some(v) => out.push_str(&v),
                None => out.extend(&chars[i..j]),
            }
            i = j;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// Sestaví tabulku vybraných osob. `limit` omezí počet řádků (náhled v okně).
pub fn build_table(
    store: &Store,
    options: &TableOptions,
    limit: Option<usize>,
) -> Result<Table, StoreError> {
    Ok(table_preview(store, options, limit)?.0)
}

/// Tabulka jen z prvních `limit` osob a počet všech vybraných osob. Karty se čtou jen
/// pro osoby v tabulce, takže náhled je rychlý i u rodokmenu s desítkami tisíc osob.
pub fn table_preview(
    store: &Store,
    options: &TableOptions,
    limit: Option<usize>,
) -> Result<(Table, usize), StoreError> {
    let (data, total) = Dataset::load_first(store, &options.selection, limit)?;
    let labels = columns(store)?;
    let coords = event_coords(store)?;
    let header = options
        .columns
        .iter()
        .map(|c| {
            labels
                .iter()
                .find(|l| l.column == *c)
                .map(|l| l.label.clone())
                .unwrap_or_else(|| c.label().to_string())
        })
        .collect();
    let rows = data
        .people
        .iter()
        .map(|e| {
            options
                .columns
                .iter()
                .map(|&c| {
                    let v = cell(e, &data, &coords, c);
                    if options.iso_dates && c.is_date() {
                        iso_dates(&v)
                    } else {
                        v
                    }
                })
                .collect()
        })
        .collect();
    Ok((Table { header, rows }, total))
}

/// Oddělovač sloupců v CSV.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delimiter {
    /// Středník – výchozí pro Excel v češtině.
    #[default]
    Semicolon,
    Comma,
    Tab,
    /// Mezera (jako v exportu TXT Ancestry 1).
    Space,
}

impl Delimiter {
    fn char(self) -> char {
        match self {
            Delimiter::Semicolon => ';',
            Delimiter::Comma => ',',
            Delimiter::Tab => '\t',
            Delimiter::Space => ' ',
        }
    }
}

impl Table {
    fn all_rows(&self, header: bool) -> impl Iterator<Item = &Vec<String>> {
        header
            .then_some(&self.header)
            .into_iter()
            .chain(self.rows.iter())
    }

    /// CSV v UTF-8 se značkou BOM, aby ho Excel otevřel se správnou diakritikou.
    pub fn to_csv(&self, delimiter: Delimiter, header: bool) -> Vec<u8> {
        let d = delimiter.char();
        let mut out = String::from("\u{feff}");
        for row in self.all_rows(header) {
            let line = row
                .iter()
                .map(|v| {
                    if v.contains([d, '"', '\n', '\r']) {
                        format!("\"{}\"", v.replace('"', "\"\""))
                    } else {
                        v.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join(&d.to_string());
            out.push_str(&line);
            out.push_str("\r\n");
        }
        out.into_bytes()
    }

    /// Sešit XLSX s jedním listem: tučné záhlaví, ukotvený první řádek, filtr a šířky sloupců.
    pub fn to_xlsx(&self, header: bool, sheet_name: &str) -> std::io::Result<Vec<u8>> {
        let rows: Vec<&Vec<String>> = self.all_rows(header).collect();
        super::xlsx::write(&rows, header, self.header.len(), sheet_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_quoting() {
        let t = Table {
            header: vec!["A".into(), "B".into()],
            rows: vec![vec!["x;y".into(), "řekl \"ahoj\"".into()]],
        };
        let csv = String::from_utf8(t.to_csv(Delimiter::Semicolon, true)).unwrap();
        assert_eq!(csv, "\u{feff}A;B\r\n\"x;y\";\"řekl \"\"ahoj\"\"\"\r\n");
        let csv = String::from_utf8(t.to_csv(Delimiter::Space, false)).unwrap();
        assert_eq!(csv, "\u{feff}x;y \"řekl \"\"ahoj\"\"\"\r\n");
        let csv = String::from_utf8(t.to_csv(Delimiter::Tab, false)).unwrap();
        assert_eq!(csv, "\u{feff}x;y\t\"řekl \"\"ahoj\"\"\"\r\n");
    }
}
