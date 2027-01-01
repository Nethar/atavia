//! Co pramen zaznamenává (GEDCOM `SOUR.DATA.EVEN`): druhy zápisů (matrika narozených,
//! oddaných, zemřelých), období a obce. Podle toho program při přidávání citace nabídne
//! nejdřív prameny, které k události sedí, a u události bez pramene poradí, kde hledat.
//!
//! Rozsah se dá zapsat u pramene, odhadnout z názvu („Matrika N 1784–1830, Mirotice“)
//! a doplnit z citací, které pramen už má (citace narození z Obor 1790–1825).

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::SourceId;
use crate::date::GenDate;
use crate::places::gazetteer::{is_known_town, split_house_number};
use crate::places::town::town_of;
use crate::search::fold;
use crate::store::{Store, StoreError};

/// Druhy zápisů pramene: narození (a křty), sňatky, úmrtí (a pohřby).
pub const SCOPE_KINDS: [&str; 3] = ["birth", "marriage", "death"];

/// O kolik let se smí událost lišit od období odhadnutého z citací (kniha bývá delší
/// než úsek, ze kterého už jsou citace).
const INFERRED_SLACK: i32 = 5;

/// Kolik naposledy použitých pramenů nabídnout.
const RECENT: usize = 5;

/// Rozsah pramene: druhy zápisů, roky od–do a obce. Prázdný údaj = neurčeno.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SourceScope {
    /// `birth`, `marriage`, `death` (viz [`SCOPE_KINDS`]).
    pub kinds: Vec<String>,
    pub from: Option<i32>,
    pub to: Option<i32>,
    /// Obce (farnost, sčítací obvod …).
    pub places: Vec<String>,
    /// Svazek knihy („XIX“, „3“).
    pub volume: String,
}

impl SourceScope {
    pub fn is_empty(&self) -> bool {
        !self.has_records() && self.volume.is_empty()
    }

    /// Je určený druh, období nebo obec?
    pub(crate) fn has_records(&self) -> bool {
        !(self.kinds.is_empty()
            && self.from.is_none()
            && self.to.is_none()
            && self.places.is_empty())
    }

    /// Očištěný rozsah: známé druhy v pevném pořadí, obce bez prázdných a dvojic,
    /// období se správným pořadím let.
    pub(crate) fn cleaned(&self) -> SourceScope {
        let kinds = SCOPE_KINDS
            .iter()
            .filter(|k| self.kinds.iter().any(|x| x == *k))
            .map(|k| k.to_string())
            .collect();
        let mut places: Vec<String> = Vec::new();
        for p in &self.places {
            let p = p.trim();
            if !p.is_empty() && !places.iter().any(|x| fold(x) == fold(p)) {
                places.push(p.to_string());
            }
        }
        let (from, to) = match (self.from, self.to) {
            (Some(a), Some(b)) if a > b => (Some(b), Some(a)),
            other => other,
        };
        SourceScope {
            kinds,
            from,
            to,
            places,
            volume: self.volume.trim().to_string(),
        }
    }

    /// Druhy do sloupce `source.scope_kinds` (`birth,death`).
    pub(crate) fn kinds_text(&self) -> String {
        self.kinds.join(",")
    }

    /// Obce do sloupce `source.scope_places` (jedna na řádek).
    pub(crate) fn places_text(&self) -> String {
        self.places.join("\n")
    }

    pub(crate) fn from_columns(
        kinds: &str,
        from: Option<i32>,
        to: Option<i32>,
        places: &str,
        volume: String,
    ) -> SourceScope {
        let split = |s: &str, sep: char| -> Vec<String> {
            s.split(sep)
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(String::from)
                .collect()
        };
        SourceScope {
            kinds: split(kinds, ','),
            from,
            to,
            places: split(places, '\n'),
            volume,
        }
    }
}

/// Skupina rozsahu pro druh události (křest patří k narození, pohřeb k úmrtí).
pub fn kind_group(event_kind: &str) -> Option<&'static str> {
    match event_kind {
        "birth" | "baptism" => Some("birth"),
        "marriage" => Some("marriage"),
        "death" | "burial" => Some("death"),
        _ => None,
    }
}

/// Druhy zápisů z písmen N, O, Z jako samostatného slova („N“, „NOZ“, „N-O-Z“, „N+Z“).
pub(crate) fn letter_kinds(text: &str) -> Vec<String> {
    let mut kinds: Vec<String> = Vec::new();
    for word in
        text.split(|c: char| c.is_whitespace() || c == ',' || c == ';' || c == '(' || c == ')')
    {
        let letters: Vec<char> = word
            .chars()
            .filter(|c| !matches!(c, '-' | '+' | '/' | '.' | '–'))
            .collect();
        if letters.is_empty()
            || letters.len() > 3
            || !letters.iter().all(|c| matches!(c, 'N' | 'O' | 'Z'))
        {
            continue;
        }
        for c in letters {
            kinds.push(
                match c {
                    'N' => "birth",
                    'O' => "marriage",
                    _ => "death",
                }
                .to_string(),
            );
        }
    }
    kinds
}

/// Druhy zápisů ze slov („narozených“, „oddaných“, „zemřelých“, „křtů“, „pohřbů“).
pub(crate) fn stem_kinds(text: &str) -> Vec<String> {
    let folded = fold(text);
    [
        ("narozen", "birth"),
        ("krtu", "birth"),
        ("krtenych", "birth"),
        ("oddan", "marriage"),
        ("snatk", "marriage"),
        ("zemrel", "death"),
        ("umrt", "death"),
        ("pohrb", "death"),
    ]
    .into_iter()
    .filter(|(stem, _)| folded.contains(stem))
    .map(|(_, kind)| kind.to_string())
    .collect()
}

/// Odhad rozsahu z názvu pramene: „Matrika N 1784–1830, Mirotice“ → narození,
/// 1784–1830, Mirotice. Pozná písmena N, O, Z (i spojená „NOZ“ nebo „N-O-Z“),
/// slova jako „narozených“, „oddaných“, „zemřelých“, „křtů“, „pohřbů“, rok nebo
/// rozmezí let, obce za první čárkou a svazek („svazek XIX“, „kniha 3“).
pub fn guess_scope(title: &str) -> SourceScope {
    if is_document(title) {
        return SourceScope::default();
    }
    let (title, mut volume) = take_volume(title);
    let (own, title) = own_title(&title);
    let (head, tail) = match title.split_once(',') {
        Some((h, t)) => (h, t),
        None => (title, ""),
    };
    let mut kinds = own;
    kinds.extend(letter_kinds(head));
    kinds.extend(stem_kinds(head));
    let mut years = years_in(head);
    if years.is_empty() {
        // „Matrika N Zhoř, Lhota 1843–1892“: roky až za čárkou
        years = years_in(tail);
    }
    let (from, to) = match years.as_slice() {
        [] => (None, None),
        [y] => (Some(*y), Some(*y)),
        [a, b, ..] => (Some(*a), Some(*b)),
    };
    // „Gemeinde Solca 1878, V.“: samotné římské číslo je svazek, ne obec
    let roman = |p: &str| {
        let p = p.trim().trim_end_matches('.');
        !p.is_empty() && p.chars().all(|c| "IVXLCDM".contains(c))
    };
    if volume.is_empty()
        && let Some(found) = tail.split([',', ';']).find(|p| roman(p))
    {
        volume = found.trim().trim_end_matches('.').to_string();
    }
    let mut places: Vec<String> = tail
        .split([',', ';'])
        .filter(|p| !roman(p))
        .map(|p| {
            p.trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '–' | '-' | ' '))
                .trim()
        })
        .filter(|p| {
            p.chars().next().is_some_and(char::is_uppercase)
                && !p.chars().any(|c| c.is_ascii_digit())
        })
        .map(String::from)
        .collect();
    // obce i před čárkou („Matrika N Zhoř, Lhota 1843–1892“, „Mirotice NOZ …, Obory“)
    for (i, p) in places_in_head(head).into_iter().enumerate() {
        if !places.contains(&p) {
            places.insert(i, p);
        }
    }
    SourceScope {
        kinds,
        from,
        to,
        places,
        volume,
    }
    .cleaned()
}

/// Začátek názvu, jak ho program skládá v ostatních jazycích: slovo pro matriku (bez diakritiky)
/// a písmena pro narození, oddané a zemřelé (`registerWord`, `indexWord` a `kindShort` v rozhraní).
const OWN_TITLES: &[(&[&str], [char; 3])] = &[
    (&["matrika", "index"], ['N', 'S', 'Z']),
    (&["register", "index"], ['B', 'M', 'D']),
    (&["metryki", "indeks"], ['U', 'M', 'Z']),
    (&["registos", "indice"], ['N', 'C', 'Ó']),
    (&["kirchenbuch", "index"], ['G', 'H', 'S']),
    (&["registre", "index"], ['N', 'M', 'D']),
];

/// Oddělí z názvu „Register BM Telč 1843–1866“ druhy zápisů a vrátí zbytek „Telč 1843–1866“.
/// Název, který takhle nezačíná, zůstane celý.
fn own_title(title: &str) -> (Vec<String>, &str) {
    let mut words = title.trim_start().splitn(3, ' ');
    let (Some(word), Some(letters), Some(rest)) = (words.next(), words.next(), words.next()) else {
        return (Vec::new(), title);
    };
    let word = fold(word);
    let kinds = OWN_TITLES.iter().find_map(|(starts, own)| {
        if !starts.contains(&word.as_str()) || letters.is_empty() {
            return None;
        }
        letters
            .chars()
            .map(|c| own.iter().position(|o| *o == c))
            .map(|i| i.map(|i| ["birth", "marriage", "death"][i].to_string()))
            .collect::<Option<Vec<_>>>()
    });
    match kinds {
        Some(kinds) => (kinds, rest),
        None => (Vec::new(), title),
    }
}

/// Slova před číslem svazku (bez diakritiky a tečky), i v jazycích programu.
const VOLUME_WORDS: &[&str] = &[
    "svazek", "sv", "kniha", "kn", "dil", "zvazok", "zv", "tom", "tome", "ksiega", "band", "bd",
    "volume", "vol", "livro",
];

/// Vyjme z názvu svazek: „…1910, svazek XIX“ → („…1910“, „XIX“). Číslo je římské nebo
/// nejvýš třímístné, aby se za svazek nevzal rok ani signatura.
fn take_volume(title: &str) -> (String, String) {
    let words: Vec<&str> = title.split_whitespace().collect();
    let number = |w: &str| {
        let roman = w.chars().all(|c| "IVXLCDM".contains(c));
        let arabic = w.len() <= 3 && w.chars().all(|c| c.is_ascii_digit());
        !w.is_empty() && (roman || arabic)
    };
    for (i, word) in words.iter().enumerate() {
        let word = fold(word.trim_matches(|c: char| !c.is_alphabetic()));
        if !VOLUME_WORDS.contains(&word.as_str()) {
            continue;
        }
        // „svazek č. 3“
        let at = i + 1 + usize::from(words.get(i + 1).is_some_and(|w| fold(w) == "c."));
        let Some(found) = words.get(at) else { continue };
        let volume = found.trim_matches(|c: char| !c.is_alphanumeric());
        if !number(volume) {
            continue;
        }
        let mut rest = words[..i].join(" ");
        // čárka před svazkem zmizí s ním, čárka za ním zůstane
        let comma = found.ends_with(',');
        if words.len() == at + 1 {
            rest = rest.trim_end_matches([',', ' ']).to_string();
        } else if comma && !rest.ends_with(',') {
            rest.push(',');
        }
        rest = format!("{rest} {}", words[at + 1..].join(" "));
        return (rest.trim().to_string(), volume.to_string());
    }
    (title.to_string(), String::new())
}

/// Název samostatného dokumentu („Křestní a rodný list Jana Nováka“): slova s velkým
/// písmenem jsou jména osob, ne obce, a rozsah jako kniha takový pramen nemá.
fn is_document(title: &str) -> bool {
    let folded = fold(title);
    let has = |words: &[&str]| {
        folded
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| words.contains(&w))
    };
    has(&[
        "list",
        "listu",
        "parte",
        "dopis",
        "vysvedceni",
        "prukaz",
        "pas",
        "knizka",
    ]) && !has(&["matrika", "matriky", "scitaci", "scitani"])
}

/// Slova v názvu, která nejsou obcí.
const NOT_PLACES: &[&str] = &[
    "matrika",
    "matriky",
    "kniha",
    "knihy",
    "scitani",
    "lidu",
    "index",
    "rejstrik",
    "fara",
    "farnost",
    "dil",
    "sv",
    "svazek",
    "inventar",
    "kronika",
    "obecni",
    "farni",
    "pozemkova",
    "gemeinde",
    "pfarre",
    "pfarrei",
    "gmina",
    "parafia",
];

/// Obce z názvu bez čárky („Matrika N Zhoř 1843–1892“ → Zhoř): souvislé řady slov
/// s velkým písmenem, mimo písmena N/O/Z a obecná slova.
fn places_in_head(head: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut run: Vec<&str> = Vec::new();
    let flush = |run: &mut Vec<&str>, out: &mut Vec<String>| {
        if !run.is_empty() {
            out.push(run.join(" "));
            run.clear();
        }
    };
    for word in head.split(|c: char| c.is_whitespace() || c == ';' || c == '(' || c == ')') {
        let w = word.trim_matches(|c: char| !c.is_alphabetic());
        let capital = w.chars().next().is_some_and(char::is_uppercase);
        let letters_only = !w.is_empty() && w.chars().all(char::is_alphabetic);
        let noz = !w.is_empty() && w.len() <= 3 && w.chars().all(|c| matches!(c, 'N' | 'O' | 'Z'));
        let common = NOT_PLACES.contains(&fold(w).as_str());
        if capital && letters_only && !noz && !common && word.chars().all(|c| !c.is_ascii_digit()) {
            run.push(w);
        } else {
            flush(&mut run, &mut out);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// Čtyřmístné roky v textu (1500–2100).
pub(crate) fn years_in(text: &str) -> Vec<i32> {
    let mut out = Vec::new();
    let mut digits = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        if digits.len() == 4
            && let Ok(y) = digits.parse::<i32>()
            && (1500..=2100).contains(&y)
        {
            out.push(y);
        }
        digits.clear();
    }
    out
}

/// Obec z místa události: první část před čárkou („Obory, Písek“ → „obory“).
fn place_key(place: &str) -> String {
    fold(place.split(',').next().unwrap_or("").trim())
}

fn place_matches(event_place: &str, scope_place: &str) -> bool {
    let e = place_key(event_place);
    let s = fold(scope_place.trim());
    !e.is_empty() && !s.is_empty() && (e == s || e.starts_with(&format!("{s} ")))
}

/// Údaje události, ke které se hledá pramen (i neuložené z formuláře).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EventQuery {
    /// Druh události (`birth`, `marriage` …).
    pub kind: String,
    /// Datum, jak je napsané.
    pub date: String,
    pub place: String,
}

/// Prameny nabízené k události.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Suggestions {
    /// Prameny, které k události sedí (druh, rok, obec), nejlepší první.
    pub fits: Vec<SourceId>,
    /// Naposledy použité prameny (bez těch, které sedí).
    pub recent: Vec<SourceId>,
}

/// Obec bez čísla domu („Lhota 12“ → „Lhota“): kniha je pro celou obec. Místo, které
/// začíná ulicí („Dlouhá 5, Lhota“), zůstane, jak je, aby k němu kniha dál seděla.
fn without_house_number(place: &str) -> String {
    let (first, rest) = place.split_once(',').unwrap_or((place, ""));
    // „Lhota, č. 12“
    let whole = split_house_number(place).filter(|(base, _)| !base.contains(','));
    // za číslem domu je další obec: na začátku byla ulice („okres Kladno“ obec není)
    let street = rest
        .split(',')
        .any(|part| !fold(part.trim()).starts_with("okr") && is_known_town(part));
    whole
        .or_else(|| split_house_number(first).filter(|_| !street))
        .map_or_else(|| place.to_string(), |(base, _)| base)
}

/// Co o prameni víme z jeho citací.
#[derive(Debug, Clone, Default)]
pub(crate) struct Usage {
    pub inferred: SourceScope,
    /// Číslo poslední citace (pro „naposledy použité“).
    pub last_citation: Option<i64>,
    /// Strana poslední citace.
    pub last_page: String,
}

/// Rozsah a použití všech citovaných pramenů rodokmenu.
pub(crate) fn usages(conn: &Connection) -> Result<HashMap<SourceId, Usage>, StoreError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT c.id, c.source_id, c.page, e.kind, {KNOWN_SORT_KEY}, coalesce(p.name, '')
         FROM citation c
         LEFT JOIN event e ON e.id = c.event_id
         LEFT JOIN place p ON p.id = e.place_id
         ORDER BY c.id",
        KNOWN_SORT_KEY = crate::date::KNOWN_SORT_KEY,
    ))?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, SourceId>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<i64>>(4)?,
            r.get::<_, String>(5)?,
        ))
    })?;
    let mut out: HashMap<SourceId, Usage> = HashMap::new();
    for row in rows {
        let (id, source, page, kind, sort_key, place) = row?;
        let u = out.entry(source).or_default();
        u.last_citation = Some(id);
        u.last_page = page;
        if let Some(g) = kind.as_deref().and_then(kind_group)
            && !u.inferred.kinds.iter().any(|k| k == g)
        {
            u.inferred.kinds.push(g.to_string());
        }
        // jen události, jejichž druh do matrik patří (bydliště nic neříká o rozsahu knihy)
        if kind.as_deref().and_then(kind_group).is_some() {
            if let Some(year) = sort_key.map(|k| (k / 10_000) as i32) {
                u.inferred.from = Some(u.inferred.from.map_or(year, |f| f.min(year)));
                u.inferred.to = Some(u.inferred.to.map_or(year, |t| t.max(year)));
            }
            let place = without_house_number(place.trim());
            if !place.is_empty() && !u.inferred.places.iter().any(|p| fold(p) == fold(&place)) {
                u.inferred.places.push(place);
            }
        }
    }
    for u in out.values_mut() {
        u.inferred = u.inferred.cleaned();
    }
    Ok(out)
}

/// Rok události z data, jak je napsané („12. 3. 1801“, „asi 1801“, „1801–1803“).
fn year_of(date: &str) -> Option<i32> {
    GenDate::parse_legacy(date)?.known_year()
}

/// Jak dobře pramen sedí k události: `None` = nesedí. Údaje zapsané u pramene mají
/// přednost před odhadem z citací; chybějící se doplní z citací.
pub(crate) fn fit(explicit: &SourceScope, inferred: &SourceScope, q: &EventQuery) -> Option<u32> {
    let kinds = if explicit.kinds.is_empty() {
        &inferred.kinds
    } else {
        &explicit.kinds
    };
    let (from, to) = if explicit.from.is_some() || explicit.to.is_some() {
        (explicit.from, explicit.to)
    } else {
        (
            inferred.from.map(|y| y - INFERRED_SLACK),
            inferred.to.map(|y| y + INFERRED_SLACK),
        )
    };
    let places = if explicit.places.is_empty() {
        &inferred.places
    } else {
        &explicit.places
    };
    let mut defined = 0;
    let mut matched = 0;
    if !kinds.is_empty() {
        defined += 1;
        let g = kind_group(&q.kind)?;
        if !kinds.iter().any(|k| k == g) {
            return None;
        }
        matched += 1;
    }
    if from.is_some() || to.is_some() {
        defined += 1;
        if let Some(y) = year_of(&q.date) {
            if from.is_some_and(|f| y < f) || to.is_some_and(|t| y > t) {
                return None;
            }
            matched += 1;
        }
    }
    if !places.is_empty() {
        defined += 1;
        if !q.place.trim().is_empty() {
            if !places.iter().any(|p| place_matches(&q.place, p)) {
                return None;
            }
            matched += 1;
        }
    }
    // jeden shodný údaj nestačí, když pramen určuje víc (narození bez data a místa
    // by sedělo ke každé matrice narozených)
    (matched > 0 && matched >= defined.min(2)).then_some(matched)
}

/// Předvyplnění nové knihy, viz [`Store::source_defaults`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SourceDefaults {
    pub town: String,
    pub repository: String,
}

impl Store {
    /// Co se u nové knihy k události v místě `place` dá předvyplnit: obec (bez čísla domu)
    /// a archiv naposledy použité knihy. Co se nepozná, zůstane prázdné.
    pub fn source_defaults(&self, place: &str) -> Result<SourceDefaults, StoreError> {
        let place = place.trim();
        let town = match self.place_town_names()?.remove(place) {
            Some(town) => town,
            None => town_of(place).unwrap_or_else(|| place.to_owned()),
        };
        let repository = self
            .conn
            .query_row(
                "SELECT s.repository FROM source s LEFT JOIN citation c ON c.source_id = s.id
                 WHERE s.unsorted = 0 AND s.document = '' AND s.repository <> ''
                 GROUP BY s.id ORDER BY coalesce(max(c.id), 0) DESC, s.id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_default();
        Ok(SourceDefaults { town, repository })
    }

    /// Prameny pro události: které sedí a které byly naposledy použité.
    pub fn suggest_sources(&self, queries: &[EventQuery]) -> Result<Vec<Suggestions>, StoreError> {
        let usage = usages(&self.conn)?;
        let sources: Vec<(SourceId, SourceScope)> = {
            let mut stmt = self.conn.prepare(
                "SELECT id, scope_kinds, scope_from, scope_to, scope_places, volume FROM source
                 WHERE unsorted = 0 AND document = ''",
            )?;
            stmt.query_map([], |r| {
                Ok((
                    r.get(0)?,
                    SourceScope::from_columns(
                        &r.get::<_, String>(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        &r.get::<_, String>(4)?,
                        r.get(5)?,
                    ),
                ))
            })?
            .collect::<Result<_, _>>()?
        };
        let empty = Usage::default();
        let mut by_recent: Vec<(i64, SourceId)> = usage
            .iter()
            .filter(|(id, _)| sources.iter().any(|(s, _)| s == *id))
            .filter_map(|(id, u)| u.last_citation.map(|c| (c, *id)))
            .collect();
        by_recent.sort_by(|a, b| b.cmp(a));
        let mut out = Vec::new();
        for q in queries {
            let mut fits: Vec<(u32, i64, SourceId)> = sources
                .iter()
                .filter_map(|(id, scope)| {
                    let u = usage.get(id).unwrap_or(&empty);
                    fit(scope, &u.inferred, q).map(|s| (s, u.last_citation.unwrap_or(0), *id))
                })
                .collect();
            fits.sort_by(|a, b| b.cmp(a));
            let fits: Vec<SourceId> = fits.into_iter().map(|(_, _, id)| id).collect();
            let recent = by_recent
                .iter()
                .map(|(_, id)| *id)
                .filter(|id| !fits.contains(id))
                .take(RECENT)
                .collect();
            out.push(Suggestions { fits, recent });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(kinds: &[&str], from: Option<i32>, to: Option<i32>, places: &[&str]) -> SourceScope {
        SourceScope {
            kinds: kinds.iter().map(|k| k.to_string()).collect(),
            from,
            to,
            places: places.iter().map(|k| k.to_string()).collect(),
            volume: String::new(),
        }
    }

    fn q(kind: &str, date: &str, place: &str) -> EventQuery {
        EventQuery {
            kind: kind.into(),
            date: date.into(),
            place: place.into(),
        }
    }

    #[test]
    fn defaults_for_new_book() {
        let mut store = Store::in_memory().unwrap();
        let none = store.source_defaults("").unwrap();
        assert_eq!((none.town.as_str(), none.repository.as_str()), ("", ""));
        for (title, repository, document) in [
            ("Matrika N Telč", "Moravský zemský archiv v Brně", ""),
            ("Matrika O Telč", "", ""),
            ("Rodný list", "doma", "Rodný list"),
        ] {
            store
                .create_source(&crate::sources::SourceData {
                    title: title.into(),
                    repository: repository.into(),
                    document: document.into(),
                    ..Default::default()
                })
                .unwrap();
        }
        let d = store.source_defaults("Bratrouchov, č. 41").unwrap();
        assert_eq!(d.town, "Bratrouchov");
        assert_eq!(d.repository, "Moravský zemský archiv v Brně");
    }

    #[test]
    fn guesses_scope_from_title() {
        assert_eq!(
            guess_scope("Matrika N 1784–1830, Mirotice"),
            scope(&["birth"], Some(1784), Some(1830), &["Mirotice"])
        );
        assert_eq!(
            guess_scope("Mirotice NOZ 1831-1860, Obory, Lučkovice"),
            scope(
                &["birth", "marriage", "death"],
                Some(1831),
                Some(1860),
                &["Mirotice", "Obory", "Lučkovice"]
            )
        );
        assert_eq!(
            guess_scope("Kniha zemřelých 1900–1950"),
            scope(&["death"], Some(1900), Some(1950), &[])
        );
        assert_eq!(
            guess_scope("Sčítání lidu 1921, Obory"),
            scope(&[], Some(1921), Some(1921), &["Obory"])
        );
        assert_eq!(
            guess_scope("Matrika N Zhoř 1843–1892"),
            scope(&["birth"], Some(1843), Some(1892), &["Zhoř"])
        );
        assert_eq!(
            guess_scope("Nové Město NOZ 1800–1850"),
            scope(
                &["birth", "marriage", "death"],
                Some(1800),
                Some(1850),
                &["Nové Město"]
            )
        );
        assert_eq!(
            guess_scope("Matrika N Zhoř, Lhota 1843–1892"),
            scope(&["birth"], Some(1843), Some(1892), &["Zhoř", "Lhota"])
        );
        assert_eq!(
            guess_scope("Sčítání lidu 1921"),
            scope(&[], Some(1921), Some(1921), &[])
        );
        // dokument jedné osoby: ze jména nejsou obce
        assert_eq!(
            guess_scope("Křestní a rodný list Františka Nováka (* 11. 4. 1868)"),
            SourceScope::default()
        );
        // „O“ uprostřed slova ani signatura s číslem nejsou rozsah
        assert_eq!(
            guess_scope("Obecní kronika, inv. č. 12"),
            SourceScope::default()
        );
    }

    /// Názvy, které program sám skládá v jednotlivých jazycích.
    #[test]
    fn guesses_scope_from_own_titles() {
        for title in [
            "Matrika NS Telč 1843–1866",
            "Register BM Telč 1843–1866",
            "Metryki UM Telč 1843–1866",
            "Registos NC Telč 1843–1866",
            "Kirchenbuch GH Telč 1843–1866",
            "Registre NM Telč 1843–1866",
        ] {
            let expected = scope(&["birth", "marriage"], Some(1843), Some(1866), &["Telč"]);
            assert_eq!(guess_scope(title), expected, "{title}");
        }
        assert_eq!(
            guess_scope("Kirchenbuch S Geinberg, Gimpling 1799–1840"),
            scope(
                &["death"],
                Some(1799),
                Some(1840),
                &["Geinberg", "Gimpling"]
            )
        );
    }

    #[test]
    fn guesses_volume_from_title() {
        let with = |volume: &str, scope: SourceScope| SourceScope {
            volume: volume.into(),
            ..scope
        };
        let ostrava = scope(&["birth"], Some(1910), Some(1910), &["Moravská Ostrava"]);
        for title in [
            "Matrika N Moravská Ostrava 1910, svazek XIX",
            "Matrika N, svazek č. XIX, Moravská Ostrava 1910",
            "Kniha XIX N 1910, Moravská Ostrava",
        ] {
            assert_eq!(guess_scope(title), with("XIX", ostrava.clone()), "{title}");
        }
        assert_eq!(
            guess_scope("Obecní kronika, sv. 12"),
            with("12", SourceScope::default())
        );
        // samotné římské číslo za čárkou
        assert_eq!(
            guess_scope("Gemeinde Solca 1878, V."),
            with("V", scope(&[], Some(1878), Some(1878), &["Solca"]))
        );
        // svatý v názvu farnosti, rok ani signatura nejsou svazek
        for title in [
            "Matrika O Brno – sv. Tomáš 1909",
            "Kniha 1843 N",
            "Matrika Z, kniha 17035",
        ] {
            assert_eq!(guess_scope(title).volume, "", "{title}");
        }
    }

    #[test]
    fn inferred_place_has_no_house_number() {
        assert_eq!(
            without_house_number("Moravská Ostrava 1001"),
            "Moravská Ostrava"
        );
        assert_eq!(without_house_number("Lhota, č. 12"), "Lhota");
        assert_eq!(without_house_number("Lhota č. 12, okres Kladno"), "Lhota");
        for place in ["Obory, Písek", "Dlouhá 5, Třebíč", "Mirotice"] {
            assert_eq!(without_house_number(place), place);
        }
    }

    #[test]
    fn fit_needs_two_matches_when_scope_has_more() {
        let n = scope(&["birth"], Some(1784), Some(1830), &["Mirotice", "Obory"]);
        let none = SourceScope::default();
        assert_eq!(
            fit(&n, &none, &q("birth", "12. 3. 1801", "Obory, Písek")),
            Some(3)
        );
        assert_eq!(fit(&n, &none, &q("baptism", "1801", "")), Some(2));
        // jen druh: bez data a místa se nenabídne
        assert_eq!(fit(&n, &none, &q("birth", "", "")), None);
        assert_eq!(fit(&n, &none, &q("death", "1801", "Obory")), None);
        assert_eq!(fit(&n, &none, &q("birth", "1850", "Obory")), None);
        assert_eq!(fit(&n, &none, &q("birth", "1801", "Čimelice")), None);
        assert_eq!(
            fit(&n, &none, &q("birth", "1801", "Obory u Mirotic")),
            Some(3)
        );
        assert_eq!(fit(&none, &none, &q("birth", "1801", "Obory")), None);
    }

    #[test]
    fn inferred_scope_fills_missing_and_allows_slack() {
        let explicit = scope(&["death"], None, None, &[]);
        let inferred = scope(&["death"], Some(1840), Some(1850), &["Mirotice"]);
        assert_eq!(
            fit(&explicit, &inferred, &q("burial", "1854", "Mirotice")),
            Some(3)
        );
        assert_eq!(
            fit(&explicit, &inferred, &q("death", "1860", "Mirotice")),
            None
        );
    }
}
