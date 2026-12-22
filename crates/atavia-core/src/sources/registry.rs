//! Převod poznámek „Informace o matrikách“ z Ancestry 1 (poznámka osoby druhu `registry`)
//! na prameny a zápisy. Text je volný, každý ho psal po svém, proto se nejdřív
//! připraví návrh (`registry_plan`), který si uživatel v náhledu upraví, a teprve pak
//! se převede (`apply_registry`) jedním krokem historie.
//!
//! Z řádku se odhadne kniha, strana, odkaz a údaj, ke kterému patří. Řádky se stejnou
//! knihou u různých osob se seskupí do jednoho pramene. Původní řádek se vždy uloží
//! do přepisu zápisu, takže se nic neztratí.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::model::PersonId;
use crate::search::fold;
use crate::store::{Store, StoreError};

use super::{SourceData, SourceId, insert_source};

/// Jeden řádek poznámky Matriky.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RegistryLine {
    pub person: PersonId,
    /// Jméno osoby (jen pro náhled).
    pub name: String,
    /// Původní řádek, jak je v poznámce.
    pub text: String,
    /// Odhadnutá kniha („Matrika N Zhoř 1843–1890, sign. 3095“); prázdné = nepoznáno.
    pub book: String,
    pub page: String,
    pub url: String,
    /// Druh události, ke které řádek patří (`birth`, `marriage` …); `None` = k osobě obecně.
    pub event_kind: Option<String>,
    /// Událost osoby, ke které se zápis připojí.
    pub event: Option<i64>,
}

/// Skupina řádků, ze které vznikne jeden pramen (nebo se použije existující).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RegistryGroup {
    /// Navržený název nového pramene.
    pub title: String,
    /// Existující pramen se stejným názvem nebo signaturou; `None` = založit nový.
    pub source: Option<SourceId>,
    /// `false` = řádky, ve kterých se kniha nepoznala.
    pub recognized: bool,
    pub lines: Vec<RegistryLine>,
}

/// Začátky částí, které patří ke straně.
const PAGE_WORDS: [&str; 12] = [
    "pag", "fol", "folio", "str", "strana", "s", "f", "snimek", "sn", "list", "zaznam", "c. z",
];

/// Označení údaje na začátku řádku nebo ve slovech řádku → druh události.
const EVENT_WORDS: [(&str, &str); 22] = [
    ("narozeni", "birth"),
    ("narozen", "birth"),
    ("narozena", "birth"),
    ("nar", "birth"),
    ("n", "birth"),
    ("krest", "baptism"),
    ("pokrten", "baptism"),
    ("pokrtena", "baptism"),
    ("kr", "baptism"),
    ("snatek", "marriage"),
    ("svatba", "marriage"),
    ("oddani", "marriage"),
    ("oddan", "marriage"),
    ("oddana", "marriage"),
    ("o", "marriage"),
    ("umrti", "death"),
    ("zemrel", "death"),
    ("zemrela", "death"),
    ("zem", "death"),
    ("z", "death"),
    ("pohreb", "burial"),
    ("pohrben", "burial"),
];

fn page_word(folded: &str) -> bool {
    PAGE_WORDS.iter().any(|w| {
        folded
            .strip_prefix(w)
            .is_some_and(|rest| match rest.chars().next() {
                // jednopísmenné zkratky (s., f.) jen s tečkou nebo číslem
                Some('.') => true,
                Some(c) if c.is_ascii_digit() => true,
                Some(' ') | Some(':') => {
                    w.len() > 1
                        && rest
                            .trim_start_matches([' ', ':'])
                            .starts_with(|c: char| c.is_ascii_digit())
                }
                None => false,
                _ => false,
            })
    })
}

fn is_number_like(s: &str) -> bool {
    let s = s.trim();
    !s.is_empty()
        && s.len() <= 7
        && s.chars().next().is_some_and(|c| c.is_ascii_digit())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "/-–. ".contains(c))
}

/// Slovo na začátku řádku, které říká, k čemu řádek patří („Narození:“, „N:“, „O -“).
fn leading_event(line: &str) -> Option<(&'static str, usize)> {
    let head_end = line.find([':', '-', '–', ' ', '\t']).unwrap_or(line.len());
    let head = &line[..head_end];
    let folded = fold(head.trim_end_matches('.'));
    let kind = EVENT_WORDS.iter().find(|(w, _)| *w == folded)?.1;
    let rest = &line[head_end..];
    let trimmed = rest.trim_start_matches([':', '-', '–', ' ', '\t', '.']);
    // „N Zhoř …“ bez dvojtečky je spíš začátek názvu knihy, „N: …“ označení údaje
    let separated = rest.starts_with(':') || rest.trim_start().starts_with(['-', '–']);
    if folded.len() == 1 && !separated {
        return None;
    }
    Some((kind, line.len() - trimmed.len()))
}

/// Druh knihy z názvu („Matrika N …“, „Kniha zemřelých“).
fn kind_in_book(book: &str) -> Option<&'static str> {
    let folded = fold(book);
    for token in folded.split(|c: char| !c.is_alphanumeric()) {
        match token {
            "n" | "narozenych" | "krtu" | "krtenych" => return Some("birth"),
            "o" | "oddanych" | "snatku" => return Some("marriage"),
            "z" | "zemrelych" | "umrti" => return Some("death"),
            _ => {}
        }
    }
    None
}

/// Rozloží řádek poznámky Matriky.
pub fn parse_registry_line(line: &str) -> RegistryLine {
    let mut text = line.trim().to_string();
    let mut url = String::new();
    if let Some(start) = text
        .find("http://")
        .or_else(|| text.find("https://"))
        .or_else(|| text.find("www."))
    {
        let end = text[start..]
            .find(char::is_whitespace)
            .map_or(text.len(), |e| start + e);
        url = text[start..end]
            .trim_end_matches([',', ';', ')'])
            .to_string();
        text.replace_range(start..end, "");
    }
    let mut event_kind = None;
    let mut body = text.trim();
    if let Some((kind, skip)) = leading_event(body) {
        event_kind = Some(kind.to_string());
        body = body[skip..].trim();
    }
    let mut book: Vec<String> = Vec::new();
    let mut page: Vec<String> = Vec::new();
    for part in body
        .split([',', ';'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        if !page.is_empty() {
            // za stranou bývá rok nebo poznámka, zůstanou jen v přepisu
            if page_word(&fold(part)) {
                page.push(part.to_string());
            }
            continue;
        }
        // strana uvnitř části: „Zhoř 3095 fol. 12“
        let folded = fold(part);
        let inner = part
            .char_indices()
            .filter(|(i, c)| *c == ' ' && *i > 0)
            .map(|(i, _)| i + 1)
            .find(|&i| page_word(&fold(&part[i..])));
        if page_word(&folded) {
            page.push(part.to_string());
        } else if let Some(i) = inner {
            book.push(part[..i].trim().to_string());
            page.push(part[i..].trim().to_string());
        } else {
            book.push(part.to_string());
        }
    }
    // bez slova „fol.“: poslední číslo za čárkou je strana („Zhoř 3095, 75“)
    if page.is_empty() && book.len() > 1 && is_number_like(book.last().map_or("", |s| s)) {
        page.push(book.pop().unwrap_or_default());
    }
    let book = book
        .join(", ")
        .trim_end_matches([':', '-', '–', ' ', '.'])
        .to_string();
    if event_kind.is_none() {
        event_kind = kind_in_book(&book).map(str::to_string);
    }
    RegistryLine {
        text: line.trim().to_string(),
        book,
        page: page.join(", "),
        url,
        event_kind,
        ..Default::default()
    }
}

/// Rozdělí poznámku na zápisy. Řádek s knihou a stranou (nebo odkazem či signaturou)
/// začíná zápis a řádky pod ním (přepis: datum, otec, matka, kmotři …) patří k němu až
/// po další takový řádek nebo prázdný řádek. Text bez knihy zůstane pohromadě jako jeden
/// zápis (každý si poznámku psal po svém, rozsekat ji po řádcích by ji rozházelo).
pub fn split_entries(text: &str) -> Vec<RegistryLine> {
    let mut out: Vec<RegistryLine> = Vec::new();
    let mut current: Option<usize> = None;
    for raw in text.lines() {
        if raw.trim().is_empty() {
            current = None;
            continue;
        }
        let line = parse_registry_line(raw);
        let head = !line.book.is_empty()
            && (!line.page.is_empty() || !line.url.is_empty() || fold(&line.book).contains("sign"));
        match current {
            // přepis pod knihou nebo další řádek textu bez knihy: patří k předchozímu
            Some(i) if !head => {
                out[i].text.push('\n');
                out[i].text.push_str(raw.trim());
            }
            _ => {
                out.push(line);
                current = Some(out.len() - 1);
            }
        }
    }
    out
}

/// Klíč pro seskupení stejných knih: bez diakritiky, velikosti písmen a rozdílů v pomlčkách.
fn book_key(book: &str) -> String {
    fold(book)
        .replace(['–', '—'], "-")
        .split(|c: char| c.is_whitespace() || c == ',' || c == '.')
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" - ", "-")
}

/// Událost osoby, ke které zápis patří (narození se nahradí křtem a naopak).
fn person_event(
    conn: &Connection,
    person: PersonId,
    kind: &str,
) -> Result<Option<i64>, StoreError> {
    let order: &[&str] =
        match kind {
            "birth" => &["birth", "baptism"],
            "baptism" => &["baptism", "birth"],
            "death" => &["death", "burial"],
            "burial" => &["burial", "death"],
            "marriage" => &["marriage"],
            other => return Ok(conn
                .query_row(
                    "SELECT id FROM event WHERE person_id = ?1 AND kind = ?2 ORDER BY id LIMIT 1",
                    params![person, other],
                    |r| r.get(0),
                )
                .optional()?),
        };
    for k in order {
        let id: Option<i64> = conn
            .query_row(
                "SELECT e.id FROM event e LEFT JOIN family f ON f.id = e.family_id
                 WHERE e.kind = ?2 AND (e.person_id = ?1 OR f.partner1 = ?1 OR f.partner2 = ?1)
                 ORDER BY e.sort_key IS NULL, e.sort_key, e.id LIMIT 1",
                params![person, k],
                |r| r.get(0),
            )
            .optional()?;
        if id.is_some() {
            return Ok(id);
        }
    }
    Ok(None)
}

impl Store {
    /// Kolik osob má vyplněnou poznámku Matriky.
    pub fn registry_note_count(&self) -> Result<usize, StoreError> {
        let n: i64 = self.conn.query_row(
            "SELECT count(DISTINCT person_id) FROM note WHERE kind = 'registry' AND trim(text) <> ''",
            [],
            |r| r.get(0),
        )?;
        Ok(n as usize)
    }

    /// Má poznámku Matriky vyplněnou aspoň jedna osoba? Podle toho formulář ukazuje pole
    /// Matriky u všech osob. Ptá se po každé úpravě, proto skončí u první nalezené.
    pub fn uses_registry_notes(&self) -> Result<bool, StoreError> {
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM note
             WHERE kind = 'registry' AND person_id IS NOT NULL AND trim(text) <> '')",
            [],
            |r| r.get(0),
        )?)
    }

    /// Návrh převodu poznámek Matriky na prameny.
    pub fn registry_plan(&self) -> Result<Vec<RegistryGroup>, StoreError> {
        let notes: Vec<(PersonId, String)> = {
            let mut stmt = self.conn.prepare(
                "SELECT person_id, text FROM note
                 WHERE kind = 'registry' AND person_id IS NOT NULL ORDER BY person_id, id",
            )?;
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?
        };
        let sources: Vec<(SourceId, String, String)> = {
            let mut stmt = self
                .conn
                .prepare("SELECT id, title, call_number FROM source")?;
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<Result<_, _>>()?
        };
        let mut names: HashMap<PersonId, String> = HashMap::new();
        let mut groups: Vec<RegistryGroup> = Vec::new();
        let mut by_key: HashMap<String, usize> = HashMap::new();
        let mut unknown = RegistryGroup {
            title: tr!("sources.registry_unknown"),
            recognized: false,
            ..Default::default()
        };
        for (person, text) in notes {
            let name = match names.get(&person) {
                Some(n) => n.clone(),
                None => {
                    let n = self.person_ref(person)?.map(|r| r.name).unwrap_or_default();
                    names.insert(person, n.clone());
                    n
                }
            };
            for mut line in split_entries(&text) {
                line.person = person;
                line.name = name.clone();
                if let Some(kind) = &line.event_kind {
                    line.event = person_event(&self.conn, person, kind)?;
                }
                if line.book.is_empty() {
                    unknown.lines.push(line);
                    continue;
                }
                let key = book_key(&line.book);
                let i = *by_key.entry(key.clone()).or_insert_with(|| {
                    let existing = sources.iter().find(|(_, title, sign)| {
                        book_key(title) == key
                            || (!sign.trim().is_empty()
                                && key.contains(&book_key(sign))
                                && book_key(sign).len() >= 3)
                    });
                    groups.push(RegistryGroup {
                        title: line.book.clone(),
                        source: existing.map(|(id, _, _)| *id),
                        recognized: true,
                        lines: Vec::new(),
                    });
                    groups.len() - 1
                });
                groups[i].lines.push(line);
            }
        }
        // řádek, který se nepodobá žádnému jinému a nemá stranu ani odkaz, není kniha
        let (lonely, mut groups): (Vec<_>, Vec<_>) = groups.into_iter().partition(|g| {
            g.lines.len() == 1 && g.lines[0].page.is_empty() && g.lines[0].url.is_empty()
        });
        for g in lonely {
            unknown.lines.extend(g.lines);
        }
        groups.sort_by(|a, b| {
            b.lines
                .len()
                .cmp(&a.lines.len())
                .then(a.title.cmp(&b.title))
        });
        if !unknown.lines.is_empty() {
            groups.push(unknown);
        }
        Ok(groups)
    }

    /// Převede skupiny z náhledu: založí prameny, připojí zápisy (původní řádek
    /// v přepisu) a podle `remove` smaže převedené řádky z poznámek Matriky.
    /// Vrací počet vytvořených zápisů.
    pub fn apply_registry(
        &mut self,
        groups: &[RegistryGroup],
        remove: bool,
    ) -> Result<usize, StoreError> {
        let total: usize = groups.iter().map(|g| g.lines.len()).sum();
        if total == 0 {
            return Ok(0);
        }
        let label = tr!("history.registry_convert");
        self.edit(&label, |c| {
            let mut done: HashMap<PersonId, Vec<String>> = HashMap::new();
            for g in groups.iter().filter(|g| !g.lines.is_empty()) {
                let source = match g.source {
                    Some(id) => id,
                    None => {
                        let title = match g.title.trim() {
                            "" => tr!("sources.registry_unknown"),
                            t => t.to_string(),
                        };
                        insert_source(c, &SourceData { title, ..Default::default() })?
                    }
                };
                for l in &g.lines {
                    // událost musí patřit osobě (náhled mohl být mezitím zastaralý)
                    let event = match l.event {
                        Some(e) => c
                            .query_row(
                                "SELECT e.id FROM event e LEFT JOIN family f ON f.id = e.family_id
                                 WHERE e.id = ?1 AND (e.person_id = ?2 OR f.partner1 = ?2 OR f.partner2 = ?2)",
                                params![e, l.person],
                                |r| r.get::<_, i64>(0),
                            )
                            .optional()?,
                        None => None,
                    };
                    let (column, owner) = match event {
                        Some(e) => ("event_id", e),
                        None => ("person_id", l.person),
                    };
                    let extra = if event.is_none() { " AND event_id IS NULL" } else { "" };
                    let position: i64 = c.query_row(
                        &format!("SELECT coalesce(max(position), -1) + 1 FROM citation WHERE {column} = ?1{extra}"),
                        [owner],
                        |r| r.get(0),
                    )?;
                    c.execute(
                        &format!(
                            "INSERT INTO citation (source_id, {column}, position, page, url, note)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
                        ),
                        params![source, owner, position, l.page.trim(), l.url.trim(), l.text.trim()],
                    )?;
                    done.entry(l.person)
                        .or_default()
                        .extend(l.text.lines().map(|t| t.trim().to_string()));
                }
            }
            if remove {
                for (person, mut lines) in done {
                    let notes: Vec<(i64, String)> = {
                        let mut stmt = c.prepare(
                            "SELECT id, text FROM note WHERE person_id = ?1 AND kind = 'registry' ORDER BY id",
                        )?;
                        stmt.query_map([person], |r| Ok((r.get(0)?, r.get(1)?)))?
                            .collect::<Result<_, _>>()?
                    };
                    for (id, text) in notes {
                        let kept: Vec<&str> = text
                            .lines()
                            .filter(|l| {
                                match lines.iter().position(|d| d == l.trim()) {
                                    Some(i) => {
                                        lines.remove(i);
                                        false
                                    }
                                    None => true,
                                }
                            })
                            .collect();
                        let kept = kept.join("\n").trim().to_string();
                        if kept.trim().is_empty() {
                            c.execute("DELETE FROM note WHERE id = ?1", [id])?;
                        } else if kept != text {
                            c.execute("UPDATE note SET text = ?2 WHERE id = ?1", params![id, kept])?;
                        }
                    }
                }
            }
            Ok(total)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(line: &str) -> (String, String, String, Option<String>) {
        let l = parse_registry_line(line);
        (l.book, l.page, l.url, l.event_kind)
    }

    #[test]
    fn parses_typical_lines() {
        assert_eq!(
            p("Narození: Matrika N Zhoř 1843–1890, sign. 3095, fol. 75"),
            (
                "Matrika N Zhoř 1843–1890, sign. 3095".into(),
                "fol. 75".into(),
                String::new(),
                Some("birth".into())
            )
        );
        assert_eq!(
            p("O: Zhoř 1850-1900 str. 12 https://example.org/scan/12"),
            (
                "Zhoř 1850-1900".into(),
                "str. 12".into(),
                "https://example.org/scan/12".into(),
                Some("marriage".into())
            )
        );
        // „N Zhoř“ bez dvojtečky je název knihy, údaj se pozná z něj
        assert_eq!(
            p("N Zhoř 1843-1890, 75"),
            (
                "N Zhoř 1843-1890".into(),
                "75".into(),
                String::new(),
                Some("birth".into())
            )
        );
        assert_eq!(p("Kniha zemřelých Svinná, s. 4").3, Some("death".into()));
        // nic se nepozná: celý řádek je kniha, bez strany
        assert_eq!(p("bratr dědečka").0, "bratr dědečka");
    }

    #[test]
    fn transcript_lines_belong_to_the_book_line_above() {
        let e = split_entries(
            "Matrika N Zhoř 1845–1890, sign. 3095, pag. 75\nDatum: Dne 3. února narozen\nOtec: Doležal Jan, chalupník\n\nstrýc z Brna\nbydlel u tety\nZ: Svinná 1900-1950, fol. 4",
        );
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].book, "Matrika N Zhoř 1845–1890, sign. 3095");
        assert!(e[0].text.ends_with("Otec: Doležal Jan, chalupník"));
        assert_eq!(e[0].text.lines().count(), 3);
        assert_eq!(e[1].text, "strýc z Brna\nbydlel u tety");
        assert_eq!(e[2].event_kind.as_deref(), Some("death"));
    }

    #[test]
    fn researcher_transcript_becomes_one_entry() {
        // smyšlený zápis ve tvaru, jak ho badatelé přepisují
        let e = split_entries(
            "Matrika N Lhota 1845–1890, sign. 1234, pag. 12, snímek 15, rok 1861\n\
             Datum: Dne 5. března narozen, 6. pokřtěn.\n\
             Číslo domu: 7\n\
             Otec: Novák Petr, chalupník v Lhotě č. d. 7, okresu Ústeckého.\n\
             Kmotři: Novák Karel, syn Václava Nováka, sedláka v Lhotě č. d. 3; +++ t. j. Marie.\n\
             Pozn.: +++ = kmotra se podepsala křížky.",
        );
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].book, "Matrika N Lhota 1845–1890, sign. 1234");
        assert_eq!(e[0].page, "pag. 12, snímek 15");
        assert_eq!(e[0].event_kind.as_deref(), Some("birth"));
        assert_eq!(e[0].text.lines().count(), 6);
    }

    #[test]
    fn same_book_written_slightly_differently_groups_together() {
        assert_eq!(
            book_key("Matrika N Zhoř 1843–1890"),
            book_key("matrika n Zhoř 1843 - 1890")
        );
    }
}
