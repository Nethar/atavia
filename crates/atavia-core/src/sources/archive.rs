//! Údaje pramene z textu zkopírovaného na webu archivu (průvodce „Vyplnit z webu archivu“).
//! Nic se nestahuje: uživatel text zkopíruje v prohlížeči a vloží ho do Atavie.
//!
//! Každý archiv má svůj rozbor. Co se nepozná jistě, zůstane prázdné. Nový archiv =
//! funkce [`Parser`] a řádek v [`ARCHIVES`].

use serde::{Deserialize, Serialize};

use super::scope::{SourceScope, letter_kinds, stem_kinds, years_in};
use super::{SourceData, SourceId};
use crate::search::fold;
use crate::store::{Store, StoreError};

/// Údaje knihy a jestli je to rejstřík (index).
type Parser = fn(&str) -> Option<(SourceData, bool)>;

/// Podporované archivy (klíč používá i rozhraní).
const ARCHIVES: [(&str, Parser); 3] = [
    ("opava", parse_opava),
    ("hradec", parse_hradec),
    ("brno", parse_brno),
];

/// Co se z vloženého textu poznalo. Název se nevyplňuje, skládá ho formulář z rozsahu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchiveRecord {
    /// Archiv, ze kterého text je (`opava`, `hradec`, `brno`).
    pub archive: String,
    pub data: SourceData,
    /// Pramen se stejnou signaturou a archivem, který už v rodokmenu je.
    pub existing: Option<SourceId>,
    /// Kniha je rejstřík (index), ne matrika.
    pub index: bool,
    /// Číslo snímku, když je zkopírovaná stránka se snímkem.
    pub image: Option<u32>,
}

/// Rozebere vložený text. `None`, když neodpovídá žádnému podporovanému archivu.
pub fn parse_archive(text: &str) -> Option<ArchiveRecord> {
    let text = text.replace('\u{a0}', " ");
    ARCHIVES.iter().find_map(|(id, parse)| {
        let (mut data, index) = parse(&text)?;
        data.scope = data.scope.cleaned();
        Some(ArchiveRecord {
            archive: id.to_string(),
            data,
            existing: None,
            index,
            image: if *id == "opava" {
                opava_viewer(&text).and_then(|v| v.image)
            } else {
                None
            },
        })
    })
}

impl Store {
    /// Rozebere text z archivu a najde pramen, který už v rodokmenu nejspíš je.
    pub fn archive_record(&self, text: &str) -> Result<Option<ArchiveRecord>, StoreError> {
        let Some(mut rec) = parse_archive(text) else {
            return Ok(None);
        };
        rec.existing = self.same_source(&rec.data)?;
        Ok(Some(rec))
    }

    /// Pramen, který je nejspíš tatáž kniha.
    pub(super) fn same_source(&self, data: &SourceData) -> Result<Option<SourceId>, StoreError> {
        Ok(self
            .sources()?
            .into_iter()
            .find(|s| same_book(&s.data, data))
            .map(|s| s.id))
    }
}

/// Popisky na stránce Digitální badatelny (Zemský archiv v Opavě), delší před kratšími.
/// I nepoužité jsou potřeba: končí jimi hodnota předchozího údaje.
const OPAVA_LABELS: [&str; 21] = [
    "Číslo a název archivního souboru",
    "Číslo a název pomůcky",
    "Územní rozsah (pův. text)",
    "Evidenční jednotka + počet",
    "Souhrnná identifikace",
    "Sbírka matr. listin",
    "Převzato do archivu",
    "Existence kopií JP",
    "Inventární číslo",
    "Původce matriky",
    "Typ (vyznání)",
    "Místo uložení",
    "Datace vzniku",
    "Popis obsahu",
    "Územní rozsah",
    "Signatura",
    "Poznámka",
    "Mikrofilm",
    "Indexy",
    "Archiv",
    "Opis",
];

/// Popisek na začátku řádku a hodnota za ním. Prohlížeče kopírují tabulku různě: hodnota
/// je za tabulátorem, na dalším řádku, nebo nalepená hned za popiskem („ArchivZA v Opavě“).
fn opava_label(line: &str) -> Option<(&'static str, &str)> {
    let label = OPAVA_LABELS.into_iter().find(|l| line.starts_with(l))?;
    let rest = &line[label.len()..];
    // „Archivní pomůcky“ není popisek „Archiv“
    if matches!(label, "Archiv" | "Signatura" | "Poznámka" | "Indexy")
        && rest.starts_with(char::is_lowercase)
    {
        return None;
    }
    Some((label, rest.trim_start_matches([':', ' ', '\t']).trim()))
}

/// Záhlaví stránky se snímkem v Digitální badatelně: „O • Albrechtice, Karviná“, číslo snímku,
/// „ZAO“, „1853-1877“ a „NAD 165 Sbírka matrik … • sign. Ka II 20 • inv.č. 3015“.
struct OpavaViewer<'a> {
    kinds: &'a str,
    places: Vec<String>,
    years: Vec<i32>,
    fund: &'a str,
    call_number: &'a str,
    inventory: &'a str,
    image: Option<u32>,
}

/// Údaje se poznají podle tvaru, ne podle pořadí na stránce, aby snesly její drobné změny.
/// Seznam nalezených knih má signatur víc, z něj se nevybírá.
fn opava_viewer(text: &str) -> Option<OpavaViewer<'_>> {
    let lines = || text.lines().map(str::trim);
    let pieces = || lines().flat_map(|l| l.split('•')).map(str::trim);
    // hodnota za „sign.“ nebo „inv.č.“, jen když je v textu jediná
    let only = |labels: &[&str]| -> Option<&str> {
        let mut found = pieces()
            .filter_map(|p| labels.iter().find_map(|l| p.strip_prefix(l)))
            .map(|v| v.trim_start_matches([':', ' ']))
            .filter(|v| !v.is_empty());
        let first = found.next()?;
        found.all(|v| v == first).then_some(first)
    };
    let opava = lines().any(|l| l == "ZAO" || l.contains("Severomoravského kraje"));
    let call_number = only(&["sign."])?;
    if !opava || lines().any(|l| opava_label(l).is_some()) {
        return None;
    }
    let is_kinds = |t: &str| {
        !t.is_empty()
            && t.split([' ', ',', ';'])
                .filter(|w| !w.is_empty())
                .all(|w| !letter_kinds(w.strip_prefix("I-").unwrap_or(w)).is_empty())
    };
    let (at, kinds, rest) = lines().enumerate().find_map(|(i, l)| {
        let (kinds, rest) = l.split_once('•')?;
        is_kinds(kinds.trim()).then_some((i, kinds.trim(), rest))
    })?;
    let years = lines()
        .find(|l| {
            !years_in(l).is_empty()
                && l.chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, ' ' | '-' | '–' | ','))
        })
        .map(years_in)
        .unwrap_or_default();
    // samotné číslo za nadpisem je snímek; „1 / 10“ a „12345678910“ jsou stránky náhledů
    let image = lines()
        .skip(at + 1)
        .find(|l| !l.is_empty())
        .filter(|l| l.len() <= 4)
        .and_then(|l| l.parse().ok());
    Some(OpavaViewer {
        kinds,
        places: rest.split('•').flat_map(place_list).collect(),
        years,
        fund: pieces()
            .find_map(|p| p.strip_prefix("NAD "))
            .unwrap_or("")
            .trim(),
        call_number,
        inventory: only(&["inv.č.", "inv. č."]).unwrap_or(""),
        image,
    })
}

/// Části obsahu „N, I-N“: jestli je to rejstřík a které druhy zápisů.
fn opava_kinds(content: &str) -> Vec<(bool, Vec<String>)> {
    content
        .split([' ', ',', ';', '•'])
        .filter_map(|word| {
            let (is_index, letters) = match word.strip_prefix("I-").or(word.strip_prefix('i')) {
                Some(rest) => (true, rest),
                None => (false, word),
            };
            let kinds = letter_kinds(letters);
            (!kinds.is_empty()).then_some((is_index, kinds))
        })
        .collect()
}

fn inventory_note(inventory: &str) -> String {
    if inventory.is_empty() {
        String::new()
    } else {
        format!("inv. č. {inventory}")
    }
}

fn parse_opava(text: &str) -> Option<(SourceData, bool)> {
    let Some(v) = opava_viewer(text) else {
        return parse_opava_details(text);
    };
    let (index, kinds, indexed) = book_contents(opava_kinds(v.kinds));
    let data = SourceData {
        repository: "Zemský archiv v Opavě".to_string(),
        call_number: v.call_number.to_string(),
        note: join_filled(&[v.fund.to_string(), inventory_note(v.inventory), indexed]),
        scope: SourceScope {
            kinds,
            from: v.years.iter().min().copied(),
            to: v.years.iter().max().copied(),
            places: v.places,
            ..Default::default()
        },
        ..Default::default()
    };
    Some((data, index))
}

/// Stránka s podrobnostmi knihy.
fn parse_opava_details(text: &str) -> Option<(SourceData, bool)> {
    let mut fields: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some((label, value)) = opava_label(line) {
            fields.push((label, Vec::new()));
            if !value.is_empty() {
                fields.last_mut()?.1.push(value);
            }
        } else if let Some((_, values)) = fields.last_mut() {
            values.push(line);
        }
    }
    let all = |label: &str| -> &[&str] {
        fields
            .iter()
            .find(|(l, v)| *l == label && !v.is_empty())
            .map_or(&[], |(_, v)| v.as_slice())
    };
    let one = |label: &str| all(label).first().copied().unwrap_or("");

    let archive = one("Archiv");
    // „Zemský archiv v Opavě, pobočka Olomouc“: archiv je pro všechny knihy stejný, pobočka
    // patří do poznámky
    let (stored, branch) = match one("Místo uložení").split_once(',') {
        Some((name, branch)) => (name.trim(), branch.trim()),
        None => (one("Místo uložení"), ""),
    };
    if !fold(&format!("{archive} {stored}")).contains("opav") {
        return None;
    }
    let content = one("Popis obsahu");
    let call_number = one("Signatura");
    if content.is_empty() && call_number.is_empty() {
        return None;
    }
    // „N • 1860-1904“, rejstřík „I-N • 1784-1835“, matrika s rejstříkem „N, I-N • …“
    let (index, kinds, indexed) = book_contents(opava_kinds(content));
    let mut years = years_in(content);
    if years.is_empty() {
        years = years_in(one("Datace vzniku"));
    }
    let mut places = place_list(one("Územní rozsah (pův. text)"));
    if places.is_empty() {
        // „1860-1907“ a pod ním obce „Rokytnice (Přerov, Česko), obec v okrese Přerov“
        places = all("Územní rozsah")
            .iter()
            .filter_map(|l| l.split_once(" (").map(|(name, _)| name.trim().to_string()))
            .collect();
    }
    let note = [
        one("Číslo a název archivního souboru").to_string(),
        inventory_note(one("Inventární číslo")),
        branch.to_string(),
        indexed,
    ];
    let data = SourceData {
        author: one("Původce matriky").to_string(),
        repository: if stored.is_empty() {
            "Zemský archiv v Opavě".to_string()
        } else {
            stored.to_string()
        },
        call_number: call_number.to_string(),
        note: join_filled(&note),
        scope: SourceScope {
            kinds,
            from: years.iter().min().copied(),
            to: years.iter().max().copied(),
            places,
            ..Default::default()
        },
        ..Default::default()
    };
    Some((data, index))
}

/// Druhy zápisů knihy z jejích částí (rejstřík ano/ne, druhy). Je-li v knize matrika i rejstřík,
/// platí druhy matriky a rejstřík se jen zapíše do poznámky.
pub(super) fn book_contents(parts: Vec<(bool, Vec<String>)>) -> (bool, Vec<String>, String) {
    let (indexes, books): (Vec<_>, Vec<_>) = parts.into_iter().partition(|(index, _)| *index);
    let flat = |list: Vec<(bool, Vec<String>)>| -> Vec<String> {
        list.into_iter().flat_map(|(_, kinds)| kinds).collect()
    };
    let (indexes, books) = (flat(indexes), flat(books));
    if books.is_empty() {
        return (!indexes.is_empty(), indexes, String::new());
    }
    let names: Vec<&str> = [
        ("birth", "narozených"),
        ("marriage", "oddaných"),
        ("death", "zemřelých"),
    ]
    .into_iter()
    .filter(|(kind, _)| indexes.iter().any(|k| k == kind))
    .map(|(_, name)| name)
    .collect();
    let note = match names.as_slice() {
        [] => String::new(),
        [one] => format!("obsahuje rejstřík {one}"),
        [first @ .., last] => format!("obsahuje rejstřík {} a {last}", first.join(", ")),
    };
    (false, books, note)
}

/// Web Státního oblastního archivu v Hradci Králové: celá zkopírovaná stránka, nebo citace.
fn parse_hradec(text: &str) -> Option<(SourceData, bool)> {
    let line = text.lines().find(|l| is_hradec_citation(l));
    if let Some((_, _, years)) = hradec_heading(text) {
        let (mut data, index) = line
            .and_then(parse_hradec_citation)
            .or_else(|| parse_hradec_page(text))?;
        // období celé knihy je jen na stránce
        set_years(&mut data.scope, &years);
        return Some((data, index));
    }
    // citace bývá na jednom řádku, zalomená se spojí
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    parse_hradec_citation(line.unwrap_or(&joined))
}

fn is_hradec_citation(line: &str) -> bool {
    let f = fold(line);
    f.contains("archiv v hradci kralove") && f.contains("sign") && line.matches(';').count() >= 2
}

fn set_years(scope: &mut SourceScope, years: &[i32]) {
    if !years.is_empty() {
        scope.from = years.iter().min().copied();
        scope.to = years.iter().max().copied();
    }
}

/// Nadpis stránky „Státní oblastní archiv v Hradci Králové: Sbírka matrik Východočeského
/// kraje, sign.: 3095 (poř.č. 1314), 1843-1890“: pořadí řádku, řádek a roky. Bere se
/// poslední takový řádek, první je v drobečkové navigaci.
fn hradec_heading(text: &str) -> Option<(usize, &str, Vec<i32>)> {
    let (i, line) = text
        .lines()
        .enumerate()
        .filter(|(_, l)| {
            let f = fold(l);
            f.contains("archiv v hradci kralove:") && f.contains("sign.:")
        })
        .last()?;
    let (_, tail) = line.rsplit_once("sign.:")?;
    let period = tail.rsplit(')').next().unwrap_or(tail);
    Some((i, line, years_in(period)))
}

fn parse_hradec_page(text: &str) -> Option<(SourceData, bool)> {
    let (i, line, _) = hradec_heading(text)?;
    let (_, tail) = line.rsplit_once("sign.:")?;
    let (head, _) = line.rsplit_once("sign.:")?;
    let start = head.rfind("Státní oblastní archiv").unwrap_or(0);
    let (repository, fund) = head[start..].split_once(':')?;
    let sign = match tail.split_once(')') {
        Some((s, _)) => s,
        None => tail.split(',').next().unwrap_or(""),
    };
    // popis knihy je pod nadpisem; nad ním je strom s popisy jiných knih
    let content = text
        .lines()
        .skip(i + 1)
        .map(str::trim)
        .find(|l| {
            let f = fold(l);
            !stem_kinds(l).is_empty() && (f.contains("matrika") || f.contains("index"))
        })
        .unwrap_or("");
    let citation = format!(
        "{}; {}; sign. {sign}; {content}",
        repository.trim(),
        fund.trim().trim_end_matches(','),
    );
    parse_hradec_citation(&citation)
}

/// Citace, kterou vytvoří web Státního oblastního archivu v Hradci Králové:
/// „Státní oblastní archiv v Hradci Králové; Sbírka matrik … (NAD 190); sign. 3095
/// (poř.č. 1314); …; římskokatolická matrika NAROZENÝCH, Zhoř (5.1843-10.1883), …“.
fn parse_hradec_citation(line: &str) -> Option<(SourceData, bool)> {
    if !is_hradec_citation(line) {
        return None;
    }
    // text před názvem archivu do citace nepatří
    let start = line.find("Státní oblastní archiv").unwrap_or(0);
    let mut parts = line[start..]
        .split(';')
        .map(str::trim)
        .filter(|p| !p.is_empty());
    let mut data = SourceData {
        repository: parts.next()?.to_string(),
        ..Default::default()
    };
    let mut note: Vec<String> = Vec::new();
    let mut content: Vec<&str> = Vec::new();
    for part in parts {
        let folded = fold(part);
        if !content.is_empty() || folded.contains("matrika") || folded.contains("index") {
            content.push(part);
        } else if data.call_number.is_empty()
            && let Some(sign) = part.strip_prefix("sign.")
            && !sign.trim_start().starts_with("pův")
        {
            // „3095 (poř.č. 1314)“: pořadové číslo patří do poznámky
            let (number, extra) = sign.split_once('(').unwrap_or((sign, ""));
            data.call_number = number.trim().to_string();
            note.push(extra.trim().trim_end_matches(')').to_string());
        } else {
            note.push(part.to_string());
        }
    }
    // „farnost Česká Třebová (…) + filiální obvod Třebovice (…)“
    let content = content.join(", ").replace(" + ", ", ");
    let mut items = split_outside_parens(&content);
    // „římskokatolická matrika NAROZENÝCH“ a případně další druhy, pak obce
    let is_kind = |s: &str| !stem_kinds(s).is_empty() || fold(s).contains("matrika");
    let kinds_text: Vec<&str> = items.iter().copied().filter(|s| is_kind(s)).collect();
    data.scope.kinds = stem_kinds(&kinds_text.join(" "));
    let kinds_note = kinds_text.join(", ");
    let folded_kinds = fold(&kinds_note);
    let index = folded_kinds.contains("index") && !folded_kinds.contains("matrika");
    if folded_kinds.contains("index") {
        note.push(kinds_note);
    }
    items.retain(|s| !is_kind(s));
    let mut from: Vec<i32> = Vec::new();
    let mut to: Vec<i32> = Vec::new();
    let mut open = false;
    for item in items {
        let (name, period) = item.split_once('(').unwrap_or((item, ""));
        let name = name.trim();
        let period = period.split(')').next().unwrap_or("");
        if !period.is_empty() && !period.contains(|c: char| c.is_ascii_digit()) {
            // „farnost Česká Třebová (Česká Třebová, Lhotka)“: v závorce jsou obce
            data.scope.places.extend(place_list(period));
            continue;
        }
        let name = name
            .trim_start_matches("farnost ")
            .trim_start_matches("filiální obvod ");
        // „O 10.1684-7.1723“ není obec
        if !name.starts_with(char::is_uppercase) || name.contains(|c: char| c.is_ascii_digit()) {
            continue;
        }
        data.scope.places.push(name.to_string());
        let years = years_in(period);
        let folded = fold(period);
        match years.as_slice() {
            [] => {}
            [y] if folded.starts_with("od") => {
                from.push(*y);
                open = true;
            }
            [y] if folded.starts_with("do") => to.push(*y),
            _ => {
                from.extend(years.iter().min());
                to.extend(years.iter().max());
            }
        }
    }
    data.scope.from = from.into_iter().min();
    // „Svinná (od 1866)“: kniha pokračuje a její konec citace neuvádí
    data.scope.to = if open { None } else { to.into_iter().max() };
    data.note = join_filled(&note);
    (!data.call_number.is_empty() || !data.scope.is_empty()).then_some((data, index))
}

/// Acta Publica (Moravský zemský archiv v Brně): záhlaví matriky a záložka „Podrobnosti
/// o matrice“. Obce jsou jen v záložce, původce (farnost) za ně nejde zaměnit: kniha bývá
/// vedená jen pro některou obec farnosti.
fn parse_brno(text: &str) -> Option<(SourceData, bool)> {
    let folded = fold(text);
    // označená jen část stránky nemá záhlaví ani patičku webu, pozná se podle vlastních popisků
    let own_labels = ["cislo knihy", "puvodce", "index narozeni", "index oddani"];
    if !folded.contains("acta publica")
        && !folded.contains("moravsky zemsky archiv v brne")
        && !own_labels.iter().all(|l| folded.contains(l))
    {
        return None;
    }
    // kopie s formátováním má před položkami seznamu hvězdičky
    let cells: Vec<&str> = text
        .split(['\n', '\t'])
        .map(|c| c.trim().trim_start_matches("* ").trim())
        .filter(|c| !c.is_empty() && *c != "*")
        .collect();
    let position = |label: &str| cells.iter().position(|c| *c == label);
    // „Číslo knihy“ / „7858“, i „Číslo knihy 7858“
    let after = |label: &str, skip: &str| {
        cells.iter().enumerate().find_map(|(i, c)| {
            let rest = c.strip_prefix(label)?.trim_start_matches(':').trim();
            if !rest.is_empty() {
                return Some(rest);
            }
            cells[i + 1..].iter().copied().find(|v| *v != skip)
        })
    };
    let number = after("Číslo knihy", "Původní číslo knihy")
        .filter(|n| n.starts_with(|c: char| c.is_ascii_digit()))?;

    // záhlaví „Narození: 1837 - 1881“, „Index narození: -“; v tabulce podrobností
    // „Narození od-do“, „index narození“ a pod sebou obě hodnoty
    let years = |header: &str, table: &str, nth: usize| {
        let value = after(header, "").or_else(|| {
            let i = position(table)?;
            cells.get(i + 2 + nth).copied()
        });
        years_in(value.unwrap_or(""))
    };
    let (mut books, mut indexes) = (Vec::new(), Vec::new());
    for (kind, header, index, table) in [
        ("birth", "Narození:", "Index narození:", "Narození od-do"),
        ("marriage", "Oddaní:", "Index oddaní:", "Oddaní od-do"),
        ("death", "Zemřelí:", "Index zemřelí:", "Zemřelí od-do"),
    ] {
        books.push((kind, years(header, table, 0)));
        indexes.push((kind, years(index, table, 1)));
    }
    books.retain(|(_, y)| !y.is_empty());
    indexes.retain(|(_, y)| !y.is_empty());
    // rejstřík bývá svázaný s matrikou; samostatná kniha je rejstřík, jen když nic jiného nemá
    let index = books.is_empty() && !indexes.is_empty();
    let parts = if index { indexes } else { books };

    let mut scope = SourceScope {
        kinds: parts.iter().map(|(k, _)| k.to_string()).collect(),
        ..Default::default()
    };
    let all: Vec<i32> = parts.into_iter().flat_map(|(_, y)| y).collect();
    set_years(&mut scope, &all);
    if let Some(i) = position("Obce a jiné lokality") {
        // „Rašovice (Raschowitz), okres: Vyškov“
        scope.places = cells[i + 1..]
            .iter()
            .take_while(|c| **c != "Technické informace")
            .flat_map(|c| place_list(c))
            .collect();
    }

    let mut note = vec!["Sbírka matrik (fond E 67)".to_string()];
    if let Some(i) = position("Původní číslo knihy")
        && let Some(old) = cells.get(i + 2).filter(|c| **c != "Číslo svazku")
    {
        note.push(format!("původní č. {old}"));
    }
    if let Some(volume) = after("Číslo svazku", "").filter(|v| *v != "Původce") {
        scope.volume = volume.to_string();
    }
    let data = SourceData {
        author: after("Původce", "Typ původce").unwrap_or("").to_string(),
        repository: "Moravský zemský archiv v Brně".into(),
        call_number: number.to_string(),
        note: join_filled(&note),
        scope,
        ..Default::default()
    };
    Some((data, index))
}

pub(super) fn join_filled(parts: &[String]) -> String {
    parts
        .iter()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Části oddělené čárkou, ale ne čárkou v závorce.
fn split_outside_parens(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0);
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth <= 0 => {
                out.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(text[start..].trim());
    out.retain(|p| !p.is_empty());
    out
}

/// Obce ze seznamu odděleného čárkami, bez závorek a letopočtů za názvem.
fn place_list(text: &str) -> Vec<String> {
    split_outside_parens(text)
        .into_iter()
        .flat_map(|p| p.split(';'))
        .map(|p| p.split(['(', ':']).next().unwrap_or("").trim())
        .filter(|p| p.starts_with(char::is_uppercase))
        .map(String::from)
        .collect()
}

/// Obecná slova v názvu archivu, podle kterých se dva archivy neliší.
const ARCHIVE_WORDS: [&str; 9] = [
    "archiv", "statni", "oblastni", "zemsky", "pobocka", "sbirka", "matrik", "kraje", "okresni",
];

/// Signatura k porovnání: jen písmena a číslice, v názvu souboru je z „L 183/5“ „l1835“.
pub(super) fn sign_key(s: &SourceData) -> String {
    fold(s.call_number.split('(').next().unwrap_or(""))
        .replace("sign.", "")
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Období obou knih se vylučují.
pub(super) fn periods_differ(a: &SourceData, b: &SourceData) -> bool {
    let ends_before = |x: &SourceData, y: &SourceData| matches!((x.scope.to, y.scope.from), (Some(to), Some(from)) if to < from);
    ends_before(a, b) || ends_before(b, a)
}

/// Archivy jsou vyplněné a nemají společné vlastní jméno („SOA v Hradci Králové“ a „Státní
/// oblastní archiv v Hradci Králové“ ho mají).
pub(super) fn archives_differ(a: &SourceData, b: &SourceData) -> bool {
    let words = |s: &SourceData| -> Vec<Vec<char>> {
        fold(&s.repository)
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() >= 4 && !ARCHIVE_WORDS.contains(w))
            .map(|w| w.chars().collect())
            .collect()
    };
    let (wa, wb) = (words(a), words(b));
    // „Litoměřice“ a „v Litoměřicích“: stačí společný začátek slova
    let alike = |x: &[char], y: &[char]| {
        let common = x.iter().zip(y).take_while(|(p, q)| p == q).count();
        let shorter = x.len().min(y.len());
        // „Brno“ a „v Brně“ mají společná jen tři písmena
        common >= shorter.saturating_sub(2).max(4.min(shorter - 1))
    };
    !wa.is_empty() && !wb.is_empty() && !wa.iter().any(|x| wb.iter().any(|y| alike(x, y)))
}

/// Jde nejspíš o tutéž knihu: stejná signatura (když u některé chybí, inventární číslo),
/// archivy, které si neodporují, a období, která se nevylučují.
pub(super) fn same_book(a: &SourceData, b: &SourceData) -> bool {
    let (sa, sb) = (sign_key(a), sign_key(b));
    let same = if sa.is_empty() || sb.is_empty() {
        let (ia, ib) = (inventory_number(a), inventory_number(b));
        ia.is_some() && ia == ib
    } else {
        sa == sb
    };
    same && !periods_differ(a, b) && !archives_differ(a, b)
}

/// Inventární číslo z poznámky nebo signatury („inv. č. 8903“).
fn inventory_number(s: &SourceData) -> Option<String> {
    [&s.note, &s.call_number].into_iter().find_map(|text| {
        let folded = fold(text);
        let rest = &folded[folded.find("inv.")? + 4..];
        let digits: String = rest
            .chars()
            .skip_while(|c| matches!(c, ' ' | '.' | 'c' | ':'))
            .take_while(char::is_ascii_digit)
            .collect();
        (!digits.is_empty()).then_some(digits)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stránka zkopírovaná celá (⌘A, ⌘C): popisek a hodnota jsou slepené.
    const OPAVA: &str = "DIGITÁLNÍ BADATELNA\nÚvod\nNalezené záznamy\nVybrané záznamy\n1 / 19\n\
Zobrazeno 181\n N • Rokytnice\n181\nArchivZA v Opavě \nSouhrnná identifikaceKategorie: Matriky • \
Úroveň: Jednotlivost • zao//165 Sbírka matrik Severomoravského kraje I • • č. pom. • sign. Př VIII 18 • \
inv.č. 9942 \nPůvodce matriky:\nFarní úřad Kokory \nČíslo a název archivního souboru165 Sbírka matrik \
Severomoravského kraje I \nČíslo a název pomůckySbírka matrik Severomoravského kraje \nInventární \
číslo9942\nSignaturaPř VIII 18\nPopis obsahuN • 1860-1904 \nÚzemní rozsah:1860-1907\nRokytnice \
(Přerov, Česko), obec v okrese Přerov\nÚzemní rozsah (pův. text)Rokytnice\nIndexy161469496 zao//165 • \
inv.č.7272 • sign.Př VIII 15 ● I-N • Čelechovice, Kokory, Lhotka, Rokytnice \nTyp \
(vyznání)katolická \nDatace vzniku1860-1904\nEvidenční jednotka + početúřední kniha \nSbírka matr. \
listinne \nPřevzato do archivuano \nOpisne \nMikrofilmne \nExistence kopií JPano \nPoznámka\n\
Rokytnice: R: 1860 - 1904 \nMísto uloženíZemský archiv v Opavě, pobočka Olomouc";

    const HRADEC: &str = "Státní oblastní archiv v Hradci Králové; Sbírka matrik Východočeského kraje \
(NAD 190); sign. 3095 (poř.č. 1314); sign. pův. III.; ukl. j. 1155; římskokatolická matrika NAROZENÝCH, \
Zhoř (5.1843-10.1883), Svinná (od 1866)";

    /// Záhlaví, jak ho zkopíruje prohlížeč, a záložka Podrobnosti o matrice.
    const BRNO: &str = "ACTA PUBLICA\n Vyhledávání\nVyhledávání podle čísla knihy\nNápověda\nMatrika\n\
Číslo knihy\n12756\nPůvodce\nKřižanovice\n\n\nNarození: 1784 - 1833\nOddaní: 1784 - 1832\nZemřelí: -\n\
Index narození: -\nIndex oddaní: -\nIndex zemřelí: -\n";
    const BRNO_DETAILS: &str = "Základní údaje\nČíslo knihy\nPůvodní číslo knihy\t12756\n728\n\
Číslo svazku\tIII\nPůvodce\nTyp původce\tKřižanovice\nřímskokatolická církev\n\
Narození od-do\nindex narození\t1784 - 1833\n-\nOddaní od-do\nindex oddaní\t1784 - 1832\n-\n\
Zemřelí od-do\nindex zemřelí\t-\n-\nObce a jiné lokality\nRašovice (Raschowitz, Rassowitz), okres: Vyškov\n\
Jalový dvůr, okres: Vyškov\nTechnické informace\nVazba\tpoloplátěná\nPoznámka o původci\tBrněnské biskupství\n\
R. 1938 farnost tvoří: Křižanovice, Rašovice.\n";
    const BRNO_FOOT: &str = "Provozovatel: Moravský zemský archiv v Brně. Všechna práva vyhrazena.";

    #[test]
    fn brno_header_and_details() {
        let header = parse_archive(&format!("{BRNO}Snímek:\nz 133\n{BRNO_FOOT}")).unwrap();
        assert_eq!((header.archive.as_str(), header.index), ("brno", false));
        let d = &header.data;
        assert_eq!(d.repository, "Moravský zemský archiv v Brně");
        assert_eq!(
            (d.call_number.as_str(), d.author.as_str()),
            ("12756", "Křižanovice")
        );
        assert_eq!(d.note, "Sbírka matrik (fond E 67)");
        assert_eq!(d.scope.kinds, ["birth", "marriage"]);
        assert_eq!((d.scope.from, d.scope.to), (Some(1784), Some(1833)));
        // farnost není obec, kterou kniha zapisuje
        assert!(d.scope.places.is_empty());

        // se záložkou i jen záložka sama
        for text in [
            format!("{BRNO}{BRNO_DETAILS}{BRNO_FOOT}"),
            format!("{BRNO_DETAILS}{BRNO_FOOT}"),
        ] {
            let full = parse_archive(&text).unwrap().data;
            assert_eq!(full.scope.places, ["Rašovice", "Jalový dvůr"]);
            assert_eq!(full.note, "Sbírka matrik (fond E 67), původní č. 728");
            assert_eq!(
                (&full.author, &full.call_number),
                (&d.author, &d.call_number)
            );
            assert_eq!(full.scope.kinds, d.scope.kinds);
            assert_eq!((full.scope.from, full.scope.to), (Some(1784), Some(1833)));
        }
    }

    #[test]
    fn brno_part_of_page_without_site_header_and_footer() {
        let text = "Matrika\nČíslo knihy\n17035\nPůvodce\nBrno – sv. Tomáš\nNarození: -\n\
Oddaní: 1909 - 1913\nZemřelí: -\nIndex narození: -\nIndex oddaní: -\nIndex zemřelí: -\n\
Základní údaje\nČíslo knihy\nPůvodní číslo knihy\t17035\nČíslo svazku\tXI\nPůvodce\n\
Typ původce\tBrno – sv. Tomáš\nřímskokatolická církev\nNarození od-do\nindex narození\t-\n-\n\
Oddaní od-do\nindex oddaní\t1909 - 1913\n-\nZemřelí od-do\nindex zemřelí\t-\n-\n\
Obce a jiné lokality\nBrno (Brünn), okres: Brno-město\nTechnické informace\nVazba\tpolokožená\n\
Jazyk\tněm.čes.\nTexty\nPoznámka\t\nPoznámka o původci\tBrněnské biskupství\n\
děk. Brno-město č.3\nFara vznikla 1.9. 1784 vyfařením ze sv. Jakuba.";
        let details = &text[text.find("Základní").unwrap()..];
        let header = &text[..text.find("Základní").unwrap()];
        for part in [text, details, header] {
            let rec = parse_archive(part).unwrap();
            assert_eq!((rec.archive.as_str(), rec.index), ("brno", false));
            let d = rec.data;
            assert_eq!(d.call_number, "17035");
            assert_eq!(d.author, "Brno – sv. Tomáš");
            assert_eq!(d.scope.kinds, ["marriage"]);
            assert_eq!((d.scope.from, d.scope.to), (Some(1909), Some(1913)));
            if part != header {
                assert_eq!(d.scope.places, ["Brno"]);
                assert_eq!(d.note, "Sbírka matrik (fond E 67)");
                assert_eq!(d.scope.volume, "XI");
            }
        }
    }

    #[test]
    fn brno_formatted_copy_index_and_missing_values() {
        let text = "ACTA PUBLICA\n* Matrika \n* Číslo knihy\n10757a\n* Původce\nOpatov\n* \n* \n   * \n\
   * Narození: - \n   * Oddaní: - \n   * Zemřelí: - \n   * Index narození: 1837 - 1881 \n   * Index oddaní: - \n\
   * Index zemřelí: 1840 - 1890 \n";
        let rec = parse_archive(text).unwrap();
        assert!(rec.index);
        assert_eq!(rec.data.call_number, "10757a");
        assert_eq!(rec.data.author, "Opatov");
        assert_eq!(rec.data.scope.kinds, ["birth", "death"]);
        assert_eq!(
            (rec.data.scope.from, rec.data.scope.to),
            (Some(1837), Some(1890))
        );
        // kniha bez původního čísla
        let text = format!("{BRNO_DETAILS}{BRNO_FOOT}").replace("12756\n728\n", "12756\n");
        assert_eq!(
            parse_archive(&text).unwrap().data.note,
            "Sbírka matrik (fond E 67)"
        );
        // stránka hledání žádnou knihu nepopisuje
        assert_eq!(
            parse_archive(&format!(
                "ACTA PUBLICA\nČíslo knihy\nPůvodce\nNarození\n{BRNO_FOOT}"
            )),
            None
        );
    }

    #[test]
    fn brno_book_already_in_tree() {
        let mut store = Store::in_memory().unwrap();
        let mut book = |repository: &str| {
            store
                .create_source(&SourceData {
                    title: "Kniha".into(),
                    repository: repository.into(),
                    call_number: "12756".into(),
                    ..Default::default()
                })
                .unwrap()
        };
        book("SOA Plzeň");
        let id = book("MZA Brno");
        assert_eq!(
            store.archive_record(BRNO).unwrap().unwrap().existing,
            Some(id)
        );
    }

    fn opava_data() -> SourceData {
        SourceData {
            author: "Farní úřad Kokory".into(),
            repository: "Zemský archiv v Opavě".into(),
            call_number: "Př VIII 18".into(),
            note: "165 Sbírka matrik Severomoravského kraje I, inv. č. 9942, pobočka Olomouc"
                .into(),
            scope: SourceScope {
                kinds: vec!["birth".into()],
                from: Some(1860),
                to: Some(1904),
                places: vec!["Rokytnice".into()],
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn opava_whole_page() {
        let rec = parse_archive(OPAVA).unwrap();
        assert_eq!(rec.archive, "opava");
        assert_eq!(rec.data, opava_data());
    }

    #[test]
    fn opava_other_browsers_separate_label_and_value() {
        for sep in ["\t", "\n", "\n\n"] {
            let mut text = OPAVA.to_string();
            for (label, value) in [
                ("Archiv", "ZA v"),
                ("Inventární číslo", "9942"),
                ("Signatura", "Př"),
                ("Popis obsahu", "N •"),
                ("Územní rozsah (pův. text)", "Rokytnice"),
                ("Místo uložení", "Zemský"),
            ] {
                text = text.replace(&format!("{label}{value}"), &format!("{label}{sep}{value}"));
            }
            assert_eq!(parse_archive(&text).unwrap().data, opava_data(), "{sep:?}");
        }
    }

    #[test]
    fn opava_page_with_image() {
        let page = "DIGITÁLNÍ BADATELNA\n\nÚvod\nNalezené záznamy\nPomocný pohled\nVybrané záznamy\n\n\
1 / 10\nZobrazeno 95\nStran celkem 10\n12345678910\nO • Albrechtice, Karviná, Solca, Stonava\n7\n\nZAO\n\
1853-1877\nNAD 165 Sbírka matrik Severomoravského kraje I • č. pom. • sign. Ka II 20 • inv.č. 3015";
        let rec = parse_archive(page).unwrap();
        assert_eq!(
            (rec.archive.as_str(), rec.index, rec.image),
            ("opava", false, Some(7))
        );
        let expected = SourceData {
            repository: "Zemský archiv v Opavě".into(),
            call_number: "Ka II 20".into(),
            note: "165 Sbírka matrik Severomoravského kraje I, inv. č. 3015".into(),
            scope: SourceScope {
                kinds: vec!["marriage".into()],
                from: Some(1853),
                to: Some(1877),
                places: ["Albrechtice", "Karviná", "Solca", "Stonava"]
                    .map(String::from)
                    .to_vec(),
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(rec.data, expected);

        // jiné pořadí částí údajům nevadí, číslo snímku se jen nepozná
        let mut lines: Vec<&str> = page.lines().collect();
        lines.reverse();
        let rec = parse_archive(&lines.join("\n")).unwrap();
        assert_eq!((rec.data, rec.image), (expected, None));

        // rejstřík a seznam více knih
        let index = parse_archive(&page.replace("O • Alb", "I-O • Alb")).unwrap();
        assert!(index.index);
        let list = format!("{page}\nN • Lhota\nNAD 165 • sign. Ka II 21 • inv.č. 3016");
        assert_eq!(parse_archive(&list), None);
    }

    #[test]
    fn opava_mixed_book_with_more_places() {
        let text = OPAVA
            .replace(
                "Popis obsahuN • 1860-1904",
                "Popis obsahuN, O, Z • 1784-1835",
            )
            .replace(
                "(pův. text)Rokytnice",
                "(pův. text)Kokory, Lhotka (část), Rokytnice",
            );
        let scope = parse_archive(&text).unwrap().data.scope;
        assert_eq!(scope.kinds, ["birth", "marriage", "death"]);
        assert_eq!((scope.from, scope.to), (Some(1784), Some(1835)));
        assert_eq!(scope.places, ["Kokory", "Lhotka", "Rokytnice"]);
    }

    #[test]
    fn hradec_citation() {
        let expected = SourceData {
            repository: "Státní oblastní archiv v Hradci Králové".into(),
            call_number: "3095".into(),
            note: "Sbírka matrik Východočeského kraje (NAD 190), poř.č. 1314, sign. pův. III., ukl. j. 1155"
                .into(),
            scope: SourceScope {
                kinds: vec!["birth".into()],
                from: Some(1843),
                to: None,
                places: vec!["Zhoř".into(), "Svinná".into()],
                ..Default::default()
            },
            ..Default::default()
        };
        let rec = parse_archive(HRADEC).unwrap();
        assert_eq!(rec.archive, "hradec");
        assert_eq!(rec.data, expected);
        // zalomená citace i citace uvnitř delšího textu
        assert_eq!(
            parse_archive(&HRADEC.replace("; ", ";\n")).unwrap().data,
            expected
        );
        assert_eq!(
            parse_archive(&format!("Citace\nZkopírovat\n{HRADEC}\nZavřít"))
                .unwrap()
                .data,
            expected
        );
    }

    #[test]
    fn hradec_whole_page_uses_book_period() {
        // nad popisem knihy je drobečková navigace a strom s popisy ostatních knih farnosti
        let page = "ARchiv ONline\nÚvod\n   /   \nČeská Třebová\n   /   \n\
Státní oblastní archiv v Hradci Králové: Sbírka matrik Východočeského kraje, sign.: 3095 (poř.č. 1314), 1843-1890\n\
Státní oblastní archiv v Hradci Králové: Sbírka matrik Východočeského kraje\nŘímskokatolická církev\n\
římskokatolická matrika NAROZENÝCH, ZEMŘELÝCH, ODDANÝCH, Dlouhá Třebová\n\
římskokatolická matrika NAROZENÝCH, Zhoř\nřímskokatolický index ZEMŘELÝCH, Rybník, Skuhrov\n\
fary D\n / 291\n1\n2\n;\n1/291 - \n\
Státní oblastní archiv v Hradci Králové: Sbírka matrik Východočeského kraje, sign.: 3095 (poř.č. 1314), 1843-1890\n\
NAJÍT SOUVISEJÍCÍ\nřímskokatolická matrika NAROZENÝCH, Zhoř (5.1843-10.1883), Svinná (od 1866)\n\
VYTVOŘIT CITACI\nArchivní popis\nDRUH ARCHIVÁLIE\núřední knihamatrika\nDRUH ZÁZNAMU\nzáznamy narozených\n\
DATACE VZNIKU\n1843 - 1890\nSIGNATURA PŘIDĚLENÁ PŮVODCEM\nIII.\nMATRIČNÍ MÍSTO\n\
Zhoř (Němčice, Svitavy, Česko), část obce Němčice v okrese Svitavy\nINSTITUCE\nStátní oblastní archiv v Hradci Králové";
        for text in [page.to_string(), format!("{page}\n{HRADEC}")] {
            let data = parse_archive(&text).unwrap().data;
            assert_eq!(data.repository, "Státní oblastní archiv v Hradci Králové");
            assert_eq!(data.call_number, "3095");
            assert!(data.note.starts_with("Sbírka matrik Východočeského kraje"));
            assert!(data.note.contains("poř.č. 1314"));
            assert_eq!(data.scope.kinds, ["birth"]);
            assert_eq!((data.scope.from, data.scope.to), (Some(1843), Some(1890)));
            assert_eq!(data.scope.places, ["Zhoř", "Svinná"]);
        }
    }

    #[test]
    fn hradec_mixed_book_and_open_period() {
        let text = HRADEC
            .replace("NAROZENÝCH", "NAROZENÝCH, ODDANÝCH, ZEMŘELÝCH")
            .replace("Zhoř (5.1843-10.1883), Svinná", "Svinná");
        let scope = parse_archive(&text).unwrap().data.scope;
        assert_eq!(scope.kinds, ["birth", "marriage", "death"]);
        assert_eq!((scope.from, scope.to), (Some(1866), None));
        assert_eq!(scope.places, ["Svinná"]);
    }

    #[test]
    fn hradec_parish_with_villages() {
        let text = HRADEC.replace(
            "NAROZENÝCH, Zhoř (5.1843-10.1883), Svinná (od 1866)",
            "NAROZENÝCH, ODDANÝCH, filiální obvod Třebovice (Helvíkov, Třebovice) N do 11.1723 + \
dodatečný zápis 6.1724, O 10.1684-7.1723, farnost Česká Třebová (Česká Třebová, Lhotka)",
        );
        let scope = parse_archive(&text).unwrap().data.scope;
        assert_eq!(scope.kinds, ["birth", "marriage"]);
        assert_eq!(
            scope.places,
            ["Helvíkov", "Třebovice", "Česká Třebová", "Lhotka"]
        );
    }

    #[test]
    fn index_books() {
        let rec = parse_archive(&OPAVA.replace("Popis obsahuN •", "Popis obsahuI-N •")).unwrap();
        assert!(rec.index);
        assert_eq!(rec.data.scope.kinds, ["birth"]);
        // matrika svázaná s rejstříkem
        for content in ["N, I-N", "I-N, N"] {
            let text = OPAVA.replace("Popis obsahuN •", &format!("Popis obsahu{content} •"));
            let rec = parse_archive(&text).unwrap();
            assert!(!rec.index, "{content}");
            assert_eq!(rec.data.scope.kinds, ["birth"]);
            assert!(rec.data.note.ends_with(", obsahuje rejstřík narozených"));
        }
        let rec = parse_archive(&HRADEC.replace("matrika NAROZENÝCH", "index ZEMŘELÝCH")).unwrap();
        assert!(rec.index);
        assert_eq!(rec.data.scope.kinds, ["death"]);
        assert!(!parse_archive(HRADEC).unwrap().index);
    }

    #[test]
    fn unknown_text_is_not_recognized() {
        for text in [
            "",
            "Rokytnice",
            "Zemský archiv v Opavě",
            "Matrika N Zhoř 1843–1890, sign. 3095, pag. 75",
            "Archiv\tSOA Třeboň\nSignatura\t12",
            "Státní oblastní archiv v Hradci Králové",
        ] {
            assert_eq!(parse_archive(text), None, "{text}");
        }
    }

    #[test]
    fn finds_book_already_in_tree() {
        let mut store = Store::in_memory().unwrap();
        let id = store
            .create_source(&SourceData {
                title: "Matrika N Zhoř 1843–1890".into(),
                repository: "SOA v Hradci Králové, Sbírka matrik".into(),
                call_number: "3095 (poř. č. 1314)".into(),
                ..Default::default()
            })
            .unwrap();
        let found = |s: &Store, t: &str| s.archive_record(t).unwrap().unwrap().existing;
        assert_eq!(found(&store, HRADEC), Some(id));
        assert_eq!(found(&store, OPAVA), None);
        // stejná signatura v jiném archivu je jiná kniha
        assert_eq!(found(&store, &HRADEC.replace("3095", "3096")), None);
        store
            .create_source(&SourceData {
                title: "Jiná".into(),
                repository: "SOA Třeboň".into(),
                call_number: "Př VIII 18".into(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(found(&store, OPAVA), None);
    }
}
