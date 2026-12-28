//! Převod souboru GEDCOM do rodokmenu.
//!
//! Převezme osoby, jména, události, údaje, poznámky, prameny (jako text u údaje),
//! fotky a soubory, rodiny a děti. Snese zvláštnosti různých programů
//! (`_MARNM`, `_PRIM`, `_FREL`, nevázané poznámky, chybějící odkazy …).

use std::collections::{BTreeMap, HashMap, HashSet};

use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::dates::from_gedcom;
pub use super::files::MediaSource;
use super::files::{MediaFiles, is_web, link_path};
use super::maiden::MaidenNames;
use super::notes::{
    Search, is_verify_note, marked_primary, own_notes, own_searches_note, witness_kind,
};
use super::parse::{GedFile, Node};
use super::uid::{self, UidKind};
use crate::date::GenDate;
use crate::import::{ImportReport, Writer};
use crate::media::merge_ids::{Mentioned, Removal, remember_removals};
use crate::media::merge_images::{ImageOrder, remember_orders};
use crate::media::merge_verified::{self, Verified, VerifiedMarks};
use crate::model::{ChildRelation, EventKind, Name, NameKind, PersonId, UnionKind};
use crate::sources::SearchState;
use crate::store::{Store, StoreError, insert_names};

/// Volby importu (jako v Ancestry 1).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GedcomImportOptions {
    /// Fotky a soubory jen jako odkazy na soubory na disku (jinak se vloží do rodokmenu).
    pub media_as_links: bool,
    /// Převzít identifikátory osob ze souboru (REFN, jinak značka záznamu).
    pub keep_ids: bool,
    /// Není-li portrét označený, vzít první fotku osoby.
    pub guess_portrait: bool,
    /// Soubor se načítá kvůli spojení: každá poznámka osoby zvlášť, čísla událostí a knih
    /// a vazby k odpojení (`_REMOVE`) se zapamatují.
    pub for_merge: bool,
    /// Ženám, u kterých soubor neuvádí příjmení po sňatku, uložit jejich příjmení jako rodné
    /// a příjmení doplnit po manželovi. Neplatí pro soubory z Atavie, ty mají obojí.
    pub married_surnames: bool,
    /// Doplněné příjmení v ženském tvaru (Novák → Nováková).
    pub female_forms: bool,
}

impl Default for GedcomImportOptions {
    fn default() -> Self {
        Self {
            media_as_links: false,
            keep_ids: true,
            guess_portrait: true,
            for_merge: false,
            married_surnames: false,
            female_forms: true,
        }
    }
}

fn is_image(ext: &str) -> bool {
    matches!(
        ext,
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "tif" | "tiff" | "webp" | "heic"
    )
}

fn extension(path: &str, form: &str) -> String {
    let from_path = path
        .rsplit(['/', '\\'])
        .next()
        .and_then(|n| n.rsplit_once('.'))
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default();
    if !from_path.is_empty() && from_path.len() <= 5 {
        return from_path;
    }
    let f = form.trim().to_lowercase();
    match f.rsplit('/').next().unwrap_or("") {
        "jpeg" => "jpg".into(),
        "" => String::new(),
        other => other.to_string(),
    }
}

/// Rozebere jméno `Jan /Novák/ ml.` na křestní jméno, příjmení a dovětek.
fn split_name(value: &str) -> (String, String, String) {
    let v = value.trim();
    match v.find('/') {
        Some(a) => {
            let rest = &v[a + 1..];
            let (surname, after) = match rest.find('/') {
                Some(b) => (&rest[..b], &rest[b + 1..]),
                None => (rest, ""),
            };
            (
                v[..a].trim().to_string(),
                surname.trim().to_string(),
                after.trim().to_string(),
            )
        }
        None => (v.to_string(), String::new(), String::new()),
    }
}

/// Stálé číslo události nebo knihy.
fn uid_of(n: &Node) -> &str {
    match n.value_of("_UID") {
        "" => n.value_of("UID"),
        uid => uid,
    }
}

/// Záznamy `_REMOVE`: co má spojení zrušit.
fn removals(records: &[Node]) -> Vec<Removal> {
    let person = |n: &Node| {
        let (given, surname, _) = split_name(n.value_of("NAME"));
        Mentioned {
            ident: n.value.trim().to_string(),
            given,
            surname,
        }
    };
    let mut out = Vec::new();
    for rec in records.iter().filter(|r| r.tag == "_REMOVE") {
        // odebírá se jen snímek, ne událost (`image_removals`)
        if removes_image(rec) {
            continue;
        }
        for uid in ["_UID", "UID"].iter().flat_map(|t| rec.children_with(t)) {
            out.push(Removal::Event {
                uid: uid.value.trim().to_string(),
            });
        }
        let Some(who) = rec.child("_PERSON").map(person) else {
            continue;
        };
        for from in rec.children_with("_FROM").map(person) {
            let person = who.clone();
            out.push(Removal::Link { person, from });
        }
        for event in rec.children_with("_EVENT") {
            if let Some(kind) = person_event_kind(event.value.trim()) {
                let kind = kind.code().to_string();
                let person = who.clone();
                if crate::media::merge::SINGLE_EVENTS.contains(&kind.as_str()) {
                    out.push(Removal::Single { person, kind });
                }
            }
        }
    }
    out
}

/// Týká se záznam `_REMOVE` jen snímku? Rozumí se i zápisu s číslem na prvním místě
/// (`1 _UID` zápis, `2 _IMAGE` snímek); ani ten nesmí smazat událost.
fn removes_image(rec: &Node) -> bool {
    rec.child("_IMAGE").is_some() || rec.children.iter().any(|c| c.child("_IMAGE").is_some())
}

/// Snímky, které se mají odebrat od zápisů.
fn image_removals(records: &[Node]) -> Vec<ImageOrder> {
    let text = |n: &Node| n.value.trim().to_string();
    let mut out = Vec::new();
    for rec in records.iter().filter(|r| r.tag == "_REMOVE") {
        for image in rec.children_with("_IMAGE") {
            out.push(ImageOrder::Remove {
                image: text(image),
                from: image.children_with("_FROM").map(text).collect(),
            });
        }
        for record in ["_UID", "UID"].iter().flat_map(|t| rec.children_with(t)) {
            for image in record.children_with("_IMAGE") {
                out.push(ImageOrder::Remove {
                    image: text(image),
                    from: vec![text(record)],
                });
            }
        }
    }
    out
}

/// Událost čeká na ověření: vlastní značka (`2 _UNVERIFIED Y`), nebo má jen prameny,
/// které jiný program označil za nespolehlivé (`3 QUAY 0`).
fn marked_unverified(n: &Node) -> bool {
    let mut quality = n
        .children_with("SOUR")
        .map(|s| s.value_of("QUAY").trim())
        .peekable();
    !confirmed(n)
        && (n.value_of("_UNVERIFIED").trim().eq_ignore_ascii_case("Y")
            || (quality.peek().is_some() && quality.all(|q| q == "0")))
}

/// Údaj je ověřený (`2 _VERIFIED Y`); má přednost před `_UNVERIFIED`.
fn confirmed(n: &Node) -> bool {
    n.value_of("_VERIFIED").trim().eq_ignore_ascii_case("Y")
}

/// Ověření události pro spojení; `Only`, když o ní soubor nic jiného neříká.
fn verified_mark(n: &Node) -> Verified {
    let value = n.value.trim();
    let marks_only = (value.is_empty() || value.eq_ignore_ascii_case("Y"))
        && n.children.iter().all(|c| {
            matches!(c.tag.as_str(), "_VERIFIED" | "_UNVERIFIED" | "_UID" | "UID")
                || is_verify_note(c)
        });
    match (confirmed(n), marks_only) {
        (false, _) => Verified::No,
        (true, false) => Verified::Yes,
        (true, true) => Verified::Only,
    }
}

/// Co ověřit: text poznámky bez úvodu („K ověření: …“, podle jazyka exportu).
fn verify_note(n: &Node) -> String {
    n.children_with("NOTE")
        .find(|c| is_verify_note(c))
        .map(|c| match c.value.split_once(": ") {
            Some((_, text)) => text.trim().to_string(),
            None => c.value.trim().to_string(),
        })
        .unwrap_or_default()
}

/// Události osoby podle značky GEDCOM.
fn person_event_kind(tag: &str) -> Option<EventKind> {
    Some(match tag {
        "BIRT" => EventKind::Birth,
        "CHR" | "BAPM" => EventKind::Baptism,
        "DEAT" => EventKind::Death,
        "BURI" => EventKind::Burial,
        "RESI" => EventKind::Residence,
        "OCCU" => EventKind::Occupation,
        "EDUC" => EventKind::Education,
        _ => EventKind::Custom(
            match tag {
                "CREM" => "cremation",
                "ADOP" => "adoption",
                "BARM" => "bar_mitzvah",
                "BASM" => "bat_mitzvah",
                "BLES" => "blessing",
                "CHRA" => "adult_christening",
                "CONF" => "confirmation",
                "FCOM" => "first_communion",
                "ORDN" => "ordination",
                "NATU" => "naturalization",
                "EMIG" => "emigration",
                "IMMI" => "immigration",
                "CENS" => "census",
                "PROB" => "probate",
                "WILL" => "will",
                "GRAD" => "graduation",
                "RETI" => "retirement",
                "EVEN" => "event",
                "_MILT" | "_MILI" => "military",
                _ => return None,
            }
            .to_string(),
        ),
    })
}

fn family_event_kind(tag: &str) -> Option<EventKind> {
    Some(match tag {
        "MARR" => EventKind::Marriage,
        "DIV" => EventKind::Divorce,
        _ => EventKind::Custom(
            match tag {
                "ENGA" => "engagement",
                "MARB" => "marriage_banns",
                "MARC" => "marriage_contract",
                "MARL" => "marriage_license",
                "MARS" => "marriage_settlement",
                "ANUL" => "annulment",
                "DIVF" => "divorce_filed",
                "EVEN" => "event",
                _ => return None,
            }
            .to_string(),
        ),
    })
}

/// Značky, které importér zpracuje nebo vědomě přeskočí bez upozornění.
const QUIET: &[&str] = &[
    "HEAD", "TRLR", "SUBM", "SUBN", "CHAN", "CREA", "RIN", "_UID", "UID", "AFN", "_UPD", "SNOTE",
    "REPO", "SCHMA", "EXID", "_REMOVE", "_REPLACE",
];

struct Ctx<'a> {
    opts: &'a GedcomImportOptions,
    files: MediaFiles<'a>,
    /// GEDCOM 7 píše cesty k souborům jako adresy URL.
    v7: bool,
    notes: HashMap<&'a str, &'a Node>,
    objects: HashMap<&'a str, &'a Node>,
    sources: HashMap<&'a str, &'a Node>,
    repos: HashMap<&'a str, &'a Node>,
    /// Založené prameny podle značky záznamu SOUR (nebo textu u pramene bez záznamu).
    source_ids: HashMap<String, i64>,
    people: HashMap<String, PersonId>,
    /// Média podle záznamu OBJE nebo cesty, aby se stejný soubor nevložil dvakrát.
    media: HashMap<String, Vec<(i64, bool)>>,
    /// Zápisy z pramenů podle čísla `_UID`: stejné číslo = jeden zápis u víc údajů.
    records: BTreeMap<String, Vec<i64>>,
    /// Zápisy, u kterých už se hlavní událost (`EVEN`) našla, a jejich hlavní citace.
    main_records: HashSet<String>,
    main_citations: Vec<i64>,
    /// Obrázky, u kterých soubor neuvádí druh.
    guessed_photos: Vec<i64>,
    skipped: BTreeMap<String, usize>,
    missing_media: usize,
    /// Cesty prvních chybějících souborů do upozornění.
    missing_paths: Vec<String>,
    custom_types: Vec<String>,
    report: ImportReport,
}

impl<'a> Ctx<'a> {
    fn skip(&mut self, tag: &str) {
        if !QUIET.contains(&tag) {
            *self.skipped.entry(tag.to_string()).or_default() += 1;
        }
    }

    /// Text poznámky: přímo v hodnotě nebo odkazem na záznam NOTE.
    fn note_text(&self, n: &Node) -> String {
        match n.pointer().and_then(|p| self.notes.get(p)) {
            Some(rec) => rec.value.clone(),
            None => n.value.clone(),
        }
    }

    /// Odkaz na web u záznamu (různé programy ho píší různě).
    fn url_of(n: &Node) -> String {
        ["_URL", "WWW", "_LINK", "URL"]
            .iter()
            .map(|t| n.value_of(t).trim())
            .find(|v| !v.is_empty())
            .unwrap_or("")
            .to_string()
    }

    /// Pramen v rodokmenu pro citaci `n` (záznam SOUR, nebo text bez záznamu).
    fn source_id(&mut self, w: &Writer<'_>, n: &Node) -> Result<Option<i64>, StoreError> {
        let key = match n.pointer() {
            Some(p) => p.to_string(),
            None => format!("text:{}", n.value.trim()),
        };
        if let Some(&id) = self.source_ids.get(&key) {
            return Ok(Some(id));
        }
        let rec = n.pointer().and_then(|p| self.sources.get(p)).copied();
        if rec.is_some_and(|r| r.child("_UNSORTED").is_some()) {
            let id = crate::sources::unsorted_source(&w.tx)?;
            self.source_ids.insert(key, id);
            return Ok(Some(id));
        }
        let data = match rec {
            Some(rec) => {
                let mut title = rec.value_of("TITL").trim().to_string();
                if title.is_empty() {
                    title = rec.value_of("ABBR").trim().to_string();
                }
                if title.is_empty() {
                    title = rec.value.trim().to_string();
                }
                let (mut repository, mut call_number) = (String::new(), String::new());
                if let Some(r) = rec.child("REPO") {
                    call_number = r.value_of("CALN").trim().to_string();
                    repository = match r.pointer().and_then(|p| self.repos.get(p)) {
                        Some(rr) => rr.value_of("NAME").trim().to_string(),
                        None => r.value.trim().to_string(),
                    };
                }
                let mut notes: Vec<String> = Vec::new();
                let publ = rec.value_of("PUBL").trim();
                if !publ.is_empty() {
                    notes.push(publ.to_string());
                }
                for c in rec.children_with("NOTE").chain(rec.children_with("SNOTE")) {
                    notes.push(self.note_text(c));
                }
                let text = rec.value_of("TEXT").trim();
                if !text.is_empty() {
                    notes.push(text.to_string());
                }
                crate::sources::SourceData {
                    title,
                    author: rec.value_of("AUTH").trim().to_string(),
                    repository,
                    call_number,
                    url: Self::url_of(rec),
                    note: notes.join("\n"),
                    scope: source_scope(rec),
                    document: rec.value_of("_DOCUMENT").trim().to_string(),
                }
            }
            None => crate::sources::SourceData {
                title: n.value.trim().to_string(),
                ..Default::default()
            },
        };
        if data.title.trim().is_empty() {
            return Ok(None);
        }
        let id = crate::sources::insert_source(&w.tx, &data)?;
        if let (true, Some(rec)) = (self.opts.for_merge, rec) {
            uid::remember(&w.tx, UidKind::Source, id, uid_of(rec))?;
        }
        self.source_ids.insert(key, id);
        Ok(Some(id))
    }

    /// Zapíše citaci `n` (SOUR) k události (`event_id`) nebo osobě (`person_id`).
    fn cite(
        &mut self,
        w: &Writer<'_>,
        n: &Node,
        column: &str,
        owner: i64,
    ) -> Result<(), StoreError> {
        let Some(source) = self.source_id(w, n)? else {
            return Ok(());
        };
        let mut notes: Vec<String> = Vec::new();
        if let Some(d) = n.child("DATA") {
            let t = d.value_of("TEXT").trim();
            if !t.is_empty() {
                notes.push(t.to_string());
            }
        }
        for c in n.children_with("NOTE").chain(n.children_with("SNOTE")) {
            notes.push(self.note_text(c));
        }
        // obrázky u citace (výřezy z matriky …)
        let mut images = Vec::new();
        let mut frames = Vec::new();
        for o in n.children_with("OBJE") {
            for (m, _) in self.media(w, o)? {
                images.push(m);
                frames.extend(crop_of(&w.tx, o, m)?);
            }
        }
        let c = crate::sources::Citation {
            id: None,
            source,
            page: n.value_of("PAGE").trim().to_string(),
            url: Self::url_of(n),
            note: notes.join("\n"),
            images,
            frames,
            ..Default::default()
        };
        let (id, _) = crate::sources::add_citation(&w.tx, column, owner, &c)?;
        let uid = uid_of(n).trim();
        if !uid.is_empty() {
            self.records.entry(uid.to_string()).or_default().push(id);
            // `EVEN` říká, o jaké události zápis je; hlavní je ta, u které souhlasí
            let even = n.value_of("EVEN").trim().to_uppercase();
            if column == "event_id"
                && let Some(kind) = person_event_kind(&even).or_else(|| family_event_kind(&even))
            {
                let owner: String =
                    w.tx.query_row("SELECT kind FROM event WHERE id = ?1", [owner], |r| {
                        r.get(0)
                    })?;
                let same = kind.code() == owner || super::export::event_tag(&owner).0 == even;
                if same && self.main_records.insert(uid.to_string()) {
                    self.main_citations.push(id);
                }
            }
            if self.opts.for_merge {
                uid::remember(&w.tx, UidKind::SharedRecord, id, uid)?;
                uid::remember(&w.tx, UidKind::Record, id, uid)?;
            }
        }
        Ok(())
    }

    /// Popis pramene: název záznamu SOUR (nebo text) a stránka.
    fn source_text(&self, n: &Node) -> String {
        let base = match n.pointer().and_then(|p| self.sources.get(p)) {
            Some(rec) => {
                let title = rec.value_of("TITL").trim();
                let title = if title.is_empty() {
                    rec.value_of("ABBR").trim()
                } else {
                    title
                };
                let author = rec.value_of("AUTH").trim();
                match (author.is_empty(), title.is_empty()) {
                    (false, false) => format!("{author}: {title}"),
                    (true, false) => title.to_string(),
                    (false, true) => author.to_string(),
                    (true, true) => rec.value.trim().to_string(),
                }
            }
            None => n.value.trim().to_string(),
        };
        let page = n.value_of("PAGE").trim();
        let text = n
            .child("DATA")
            .map(|d| d.value_of("TEXT").trim().to_string())
            .unwrap_or_default();
        [base, page.to_string(), text]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn date_of(n: &Node) -> (Option<GenDate>, String) {
        let Some(d) = n.child("DATE") else {
            return (None, String::new());
        };
        let phrase = match d.value_of("PHRASE") {
            "" => d.value_of("_PHRASE"),
            p => p,
        };
        match from_gedcom(&d.value, phrase) {
            Some((date, text)) => {
                let date = (!matches!(date, GenDate::Text(_))).then_some(date);
                (date, text)
            }
            None => (None, String::new()),
        }
    }

    /// Místo události: PLAC, jinak adresa.
    fn place_of(n: &Node) -> String {
        let plac = n.value_of("PLAC").trim();
        if !plac.is_empty() {
            return plac.to_string();
        }
        match n.child("ADDR") {
            Some(a) => {
                let mut parts: Vec<String> = a
                    .value
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect();
                for tag in ["ADR1", "ADR2", "CITY", "STAE", "POST", "CTRY"] {
                    let v = a.value_of(tag).trim();
                    if !v.is_empty() && !parts.iter().any(|p| p.contains(v)) {
                        parts.push(v.to_string());
                    }
                }
                parts.join(", ")
            }
            None => String::new(),
        }
    }

    /// Vloží médium (záznam OBJE nebo vložený odkaz) a vrátí jeho číslo a zda jde o portrét.
    /// Jeden OBJE může mít víc souborů; portrétem může být jen první.
    fn media(&mut self, w: &Writer<'_>, n: &Node) -> Result<Vec<(i64, bool)>, StoreError> {
        let rec: &Node = match n.pointer().and_then(|p| self.objects.get(p)) {
            Some(r) => r,
            None => n,
        };
        let key = match n.pointer() {
            Some(p) => format!("@{p}"),
            None => {
                let files: Vec<&str> = rec.children_with("FILE").map(|f| f.value.trim()).collect();
                files.join("\n")
            }
        };
        let primary = matches!(
            n.value_of("_PRIM").trim().to_uppercase().as_str(),
            "Y" | "YES"
        ) || matches!(
            rec.value_of("_PRIM").trim().to_uppercase().as_str(),
            "Y" | "YES"
        );
        if !self.media.contains_key(&key) {
            let mut ids = Vec::new();
            for file in rec.children_with("FILE") {
                ids.extend(self.media_file(w, n, rec, file)?);
            }
            // prázdný odkaz se nepamatuje, další bez cesty s ním nemá nic společného
            if ids.is_empty() {
                return Ok(Vec::new());
            }
            self.media.insert(key.clone(), ids);
        }
        Ok(self.media[&key]
            .iter()
            .enumerate()
            .map(|(i, &(id, photo))| (id, primary && i == 0 && photo))
            .collect())
    }

    /// Vloží jeden soubor `file` záznamu `rec`, na který odkazuje `n`. Vrátí jeho číslo a zda
    /// je to fotka.
    fn media_file(
        &mut self,
        w: &Writer<'_>,
        n: &Node,
        rec: &Node,
        file: &Node,
    ) -> Result<Option<(i64, bool)>, StoreError> {
        let path = file.value.trim().to_string();
        if path.is_empty() {
            return Ok(None);
        }
        // Ahnenblatt píše vedle úplné cesty i cestu vůči souboru GEDCOM
        let paths = [
            path.as_str(),
            rec.value_of("_ALTPATH"),
            file.value_of("_ALTPATH"),
        ];
        let form = file.child("FORM").or_else(|| rec.child("FORM"));
        let form_value = form.map(|f| f.value.as_str()).unwrap_or("");
        let media_type = form
            .map(|f| {
                let t = f.value_of("TYPE");
                if t.is_empty() { f.value_of("MEDI") } else { t }
            })
            .unwrap_or("")
            .to_lowercase();
        let ext = extension(&path, form_value);
        let title = [
            file.value_of("TITL"),
            rec.value_of("TITL"),
            n.value_of("TITL"),
        ]
        .into_iter()
        .find(|t| !t.trim().is_empty())
        .unwrap_or("")
        .trim()
        .to_string();
        let kind = if matches!(
            media_type.as_str(),
            "document" | "certificate" | "book" | "manuscript" | "newspaper"
        ) || matches!(ext.as_str(), "pdf" | "doc" | "docx" | "odt" | "txt" | "rtf")
        {
            "document"
        } else if media_type == "photo" || (is_image(&ext) && media_type != "other") {
            "photo"
        } else {
            "file"
        };
        let year = [
            rec.value_of("_YEAR"),
            rec.value_of("_DATE"),
            rec.value_of("DATE"),
        ]
        .into_iter()
        .find(|t| !t.trim().is_empty())
        .unwrap_or("")
        .trim()
        .to_string();
        let comment = rec
            .children_with("NOTE")
            .map(|c| self.note_text(c))
            .collect::<Vec<_>>()
            .join("\n");
        // v balíčku GEDZIP soubory na disku nejsou, takže se vloží vždy
        let web = is_web(&path);
        let data = if web || (self.opts.media_as_links && !self.files.is_packed()) {
            None
        } else {
            self.files.read(&paths)
        };
        let linked = if data.is_some() {
            None
        } else if web {
            Some(path.clone())
        } else {
            let found = self.files.locate(&paths);
            let missing = found.is_none() && self.files.is_available();
            let link = found.unwrap_or_else(|| link_path(&path, self.v7));
            if missing {
                self.missing_media += 1;
                if self.missing_paths.len() < super::EXAMPLES {
                    self.missing_paths.push(link.clone());
                }
            }
            Some(link)
        };
        w.tx.execute(
            "INSERT INTO media (kind, title, year, comment, file_type, linked_path, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![kind, title, year, comment, crate::media::paths::safe_ext(&ext), linked, data],
        )?;
        let id = w.tx.last_insert_rowid();
        if kind == "photo" && media_type.is_empty() {
            self.guessed_photos.push(id);
        }
        if rec
            .children_with("FILE")
            .next()
            .is_some_and(|f| std::ptr::eq(f, file))
        {
            uid::keep_media(&w.tx, id, uid_of(rec))?;
        }
        self.report.media += 1;
        Ok(Some((id, kind == "photo")))
    }
}

/// Označená část obrázku `media` u odkazu OBJE: `CROP` z GEDCOM 7 nebo vlastní `_CROP`.
fn crop_of(
    conn: &rusqlite::Connection,
    n: &Node,
    media: i64,
) -> Result<Option<crate::sources::ImageFrame>, StoreError> {
    let Some(crop) = n.child("CROP").or_else(|| n.child("_CROP")) else {
        return Ok(None);
    };
    let px = |tag: &str| crop.value_of(tag).trim().parse::<u32>().ok();
    // body se bez rozměrů obrázku na jeho část převést nedají
    let Some(size) = crate::sources::frame::image_size(conn, media)? else {
        return Ok(None);
    };
    Ok(crate::sources::ImageFrame::from_pixels(
        media,
        (px("LEFT").unwrap_or(0), px("TOP").unwrap_or(0)),
        (px("WIDTH"), px("HEIGHT")),
        size,
    ))
}

fn current_year() -> i32 {
    crate::edit::now_iso()[..4].parse().unwrap_or(2026)
}

/// Čas změny `CHAN DATE 12 MAR 2020 / TIME 10:11:12` jako ISO 8601.
fn timestamp(n: Option<&Node>) -> Option<String> {
    let d = n?.child("DATE")?;
    let (date, _) = from_gedcom(&d.value, "")?;
    let GenDate::Single { date, .. } = date else {
        return None;
    };
    let time = d.value_of("TIME").trim();
    let utc = time.ends_with('Z');
    let time = time.trim_end_matches('Z');
    let time = if time.is_empty() { "00:00:00" } else { time };
    let mut parts = time.split(':').map(|p| {
        p.split('.')
            .next()
            .and_then(|x| x.parse::<u32>().ok())
            .unwrap_or(0)
    });
    let (h, m, s) = (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    );
    Some(format!(
        "{:04}-{:02}-{:02}T{h:02}:{m:02}:{s:02}{}",
        date.year,
        date.month.unwrap_or(1),
        date.day.unwrap_or(1),
        if utc { "Z" } else { "" }
    ))
}

/// Identifikátor osoby ze souboru: REFN, jinak značka (u souborů z Ancestry 1 bez „CL“).
fn person_ident(rec: &Node) -> String {
    let refn = rec.value_of("REFN").trim();
    if !refn.is_empty() {
        return refn.to_string();
    }
    let x = rec.xref.as_deref().unwrap_or("");
    match x.strip_prefix("CL") {
        Some(rest) if !rest.is_empty() => rest.to_string(),
        _ => x.to_string(),
    }
}

pub(crate) const REGISTRY_PREFIX: &str = "Informace o matrikách:";

impl Store {
    /// Převede GEDCOM do tohoto (prázdného) rodokmenu.
    pub fn import_gedcom(
        &mut self,
        file: &GedFile,
        name: &str,
        media_src: MediaSource<'_>,
        opts: &GedcomImportOptions,
    ) -> Result<ImportReport, StoreError> {
        let records = &file.records;
        let by_tag = |tag: &'static str| {
            records
                .iter()
                .filter(move |r| r.tag == tag)
                .filter_map(|r| r.xref.as_deref().map(|x| (x, r)))
                .collect::<HashMap<_, _>>()
        };
        let head = file.head();
        let version = file.version();
        let program = head
            .and_then(|h| h.child("SOUR"))
            .map(|s| {
                let n = s.value_of("NAME").trim();
                let n = if n.is_empty() { s.value.trim() } else { n };
                format!("{n} {}", s.value_of("VERS").trim())
                    .trim()
                    .to_string()
            })
            .unwrap_or_default();
        let mut ctx = Ctx {
            opts,
            files: MediaFiles::new(media_src),
            v7: version.starts_with('7'),
            notes: by_tag("NOTE").into_iter().chain(by_tag("SNOTE")).collect(),
            objects: by_tag("OBJE"),
            sources: by_tag("SOUR"),
            repos: by_tag("REPO"),
            source_ids: HashMap::new(),
            people: HashMap::new(),
            media: HashMap::new(),
            records: BTreeMap::new(),
            main_records: HashSet::new(),
            main_citations: Vec::new(),
            guessed_photos: Vec::new(),
            skipped: BTreeMap::new(),
            missing_media: 0,
            missing_paths: Vec::new(),
            custom_types: Vec::new(),
            report: ImportReport {
                format: format!("GEDCOM {version}").trim().to_string(),
                saved_by: program.clone(),
                warnings: file.warnings.clone(),
                ..Default::default()
            },
        };
        if !file.encoding.is_empty() && !file.encoding.starts_with("UTF") {
            ctx.report
                .warnings
                .push(tr!("gedcom.encoding", encoding = file.encoding));
        }
        if opts.for_merge {
            uid::prepare(&self.conn)?;
        }
        let mut w = Writer {
            tx: self.conn.transaction()?,
            places: HashMap::new(),
            events: 0,
            positions: HashMap::new(),
            warnings: Vec::new(),
        };
        let year_now = current_year();
        let from_atavia = head.and_then(|h| h.child("SOUR")).is_some_and(|s| {
            // dřívější název programu (Ancestry) i současný
            let sour = s.value.trim();
            sour.eq_ignore_ascii_case("ATAVIA") || sour.eq_ignore_ascii_case("ANCESTRY")
        });

        // Záznamy médií v pořadí souboru, aby zůstalo pořadí i nepřipojené soubory
        for rec in records.iter().filter(|r| r.tag == "OBJE") {
            if let Some(x) = rec.xref.as_deref() {
                let link = Node {
                    xref: None,
                    tag: "OBJE".into(),
                    value: format!("@{x}@"),
                    children: Vec::new(),
                };
                ctx.media(&w, &link)?;
            }
        }

        // Osoby
        let indis: Vec<&Node> = records.iter().filter(|r| r.tag == "INDI").collect();
        // jména osob podle značky (pro kmotry a svědky zadané odkazem)
        let mut display: HashMap<&str, String> = HashMap::new();
        for rec in &indis {
            if let Some(x) = rec.xref.as_deref() {
                let (g, s, _) = split_name(rec.value_of("NAME"));
                display.insert(x, format!("{g} {s}").trim().to_string());
            }
        }
        let assoc_name = |n: &Node| -> String {
            let phrase = match n.value_of("PHRASE").trim() {
                "" => n.value_of("_PHRASE").trim(),
                p => p,
            };
            if !phrase.is_empty() {
                return phrase.to_string();
            }
            n.pointer()
                .and_then(|p| display.get(p).cloned())
                .unwrap_or_else(|| n.value.trim().to_string())
        };
        // kmotři, svědci … zadaní odkazem na osobu: propojí se, až budou osoby založené
        let mut links: Vec<(i64, &str, String, String)> = Vec::new();
        // údaje, které soubor potvrzuje (`_VERIFIED`)
        let mut verified = VerifiedMarks::default();
        let assoc_role = |n: &Node| -> String {
            let r = n.value_of("ROLE");
            let r = if r.is_empty() { n.value_of("RELA") } else { r };
            let r = r.trim().to_lowercase();
            // GEDCOM 7: ROLE OTHER s upřesněním v PHRASE (porodní bába, zaopatření …)
            if r == "other"
                && let Some(phrase) = n
                    .children_with("ROLE")
                    .next()
                    .map(|x| x.value_of("PHRASE").trim().to_lowercase())
                    .filter(|p| !p.is_empty())
            {
                return phrase;
            }
            r
        };

        let mut maiden = MaidenNames::default();
        for rec in &indis {
            let Some(xref) = rec.xref.as_deref() else {
                continue;
            };
            if ctx.people.contains_key(xref) {
                ctx.report
                    .warnings
                    .push(tr!("gedcom.person_twice", xref = xref));
                continue;
            }
            // Jména
            let mut names: Vec<Name> = Vec::new();
            let mut married_surname: Option<String> = None;
            let mut nicknames: Vec<String> = Vec::new();
            for (i, n) in rec.children_with("NAME").enumerate() {
                let (mut given, mut surname, suffix_part) = split_name(&n.value);
                let givn = n.value_of("GIVN").trim();
                if !givn.is_empty() {
                    given = givn.to_string();
                }
                let surn = n.value_of("SURN").trim();
                if !surn.is_empty() {
                    surname = surn.to_string();
                }
                let spfx = n.value_of("SPFX").trim();
                if !spfx.is_empty() && !surname.starts_with(spfx) {
                    surname = format!("{spfx} {surname}");
                }
                let mut suffix = n.value_of("NSFX").trim().to_string();
                if suffix.is_empty() {
                    suffix = suffix_part;
                }
                let nick = n.value_of("NICK").trim();
                if !nick.is_empty() {
                    nicknames.push(nick.to_string());
                }
                for tag in ["_MARNM", "_MARN", "_MARRIED"] {
                    let m = n.value_of(tag).trim();
                    if !m.is_empty() {
                        married_surname = Some(split_name(m).1)
                            .filter(|s| !s.is_empty())
                            .or(Some(m.to_string()));
                    }
                }
                let ty = n.value_of("TYPE").trim().to_lowercase();
                let kind = match ty.as_str() {
                    "married" => NameKind::Married,
                    "birth" | "maiden" => NameKind::Birth,
                    "aka" | "nickname" => NameKind::Nickname,
                    _ if i == 0 => NameKind::Primary,
                    _ => NameKind::Nickname,
                };
                names.push(Name {
                    given,
                    surname,
                    prefix_title: n.value_of("NPFX").trim().to_string(),
                    suffix_title: suffix,
                    kind,
                });
            }
            for t in ["_MARNM", "_MARN"] {
                let m = rec.value_of(t).trim();
                if !m.is_empty() {
                    married_surname = Some(split_name(m).1)
                        .filter(|s| !s.is_empty())
                        .or(Some(m.to_string()));
                }
            }
            if names.is_empty() {
                names.push(Name::default());
            }
            let said_birth = names[0].kind == NameKind::Birth;
            // Hlavní jméno je příjmení po sňatku, rodné zůstane jako rodné.
            let married_idx = names.iter().position(|n| n.kind == NameKind::Married);
            let married_known = married_idx.is_some() || married_surname.is_some();
            if let Some(i) = married_idx {
                let m = names.remove(i);
                let base_idx = names
                    .iter()
                    .position(|n| matches!(n.kind, NameKind::Primary | NameKind::Birth));
                if let Some(b) = base_idx {
                    names[b].kind = NameKind::Birth;
                }
                let mut primary = m;
                primary.kind = NameKind::Primary;
                if let Some(b) = base_idx {
                    let base = names[b].clone();
                    if primary.given.is_empty() {
                        primary.given = base.given.clone();
                    }
                    if primary.prefix_title.is_empty() {
                        primary.prefix_title = base.prefix_title.clone();
                        names[b].prefix_title.clear();
                    }
                    if primary.suffix_title.is_empty() {
                        primary.suffix_title = base.suffix_title.clone();
                        names[b].suffix_title.clear();
                    }
                }
                names.insert(0, primary);
            } else if let Some(ms) = married_surname.filter(|m| *m != names[0].surname) {
                let mut birth = names[0].clone();
                birth.kind = NameKind::Birth;
                birth.prefix_title.clear();
                birth.suffix_title.clear();
                names[0].surname = ms;
                names[0].kind = NameKind::Primary;
                names.insert(1, birth);
            }
            if !names.iter().any(|n| n.kind == NameKind::Primary) {
                names[0].kind = NameKind::Primary;
            }
            // rodné jméno shodné s hlavním je zbytečné
            let primary = names[0].clone();
            names.retain(|n| {
                n.kind != NameKind::Birth
                    || !(n.surname == primary.surname && n.given == primary.given)
            });
            // rodné příjmení a příjmení po sňatku: jméno a tituly má osoba jen jedny
            for n in names.iter_mut().skip(1) {
                if matches!(n.kind, NameKind::Birth | NameKind::Married)
                    && n.given == primary.given
                    && n.prefix_title.is_empty()
                    && n.suffix_title.is_empty()
                {
                    n.given.clear();
                }
            }
            for nick in nicknames {
                names.push(Name {
                    given: nick,
                    kind: NameKind::Nickname,
                    ..Default::default()
                });
            }

            let sex = match rec.value_of("SEX").trim().to_uppercase().as_str() {
                "M" => "M",
                "F" | "Z" | "Ž" | "W" => "F",
                _ => "U",
            };
            let locked = rec.value_of("RESN").to_lowercase().contains("locked");
            // rozšíření Ancestry: otec neznámý (ne jen nevyplněný)
            let father_unknown = rec
                .value_of("_FATHER_UNKNOWN")
                .trim()
                .eq_ignore_ascii_case("Y");
            let dead = ["DEAT", "BURI", "CREM"]
                .iter()
                .any(|t| rec.child(t).is_some());
            let birth_year = rec
                .child("BIRT")
                .or_else(|| rec.child("CHR"))
                .or_else(|| rec.child("BAPM"))
                .and_then(|b| Ctx::date_of(b).0)
                .and_then(|d| d.sort_key())
                .map(|k| (k / 10_000) as i32);
            // Ancestry zapisuje u zemřelých vždy DEAT; jiné programy ne, proto odhad podle věku
            let max_age = crate::check::check_limits().max_age as i32;
            let living =
                !dead && (from_atavia || !birth_year.is_some_and(|y| year_now - y > max_age));
            let ident = opts.keep_ids.then(|| person_ident(rec));
            if !rec.value_of("REFN").trim().is_empty() {
                ctx.report.numbered += 1;
            }
            w.tx.execute(
                "INSERT INTO person (sex, living, locked, legacy_id, created_at, changed_at, father_unknown) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![sex, living, locked, ident, timestamp(rec.child("CREA").or_else(|| rec.child("_CREA"))), timestamp(rec.child("CHAN")), father_unknown],
            )?;
            let id = w.tx.last_insert_rowid();
            ctx.people.insert(xref.to_string(), id);
            insert_names(&w.tx, id, &names)?;
            maiden.person(id, sex, &names, married_known, said_birth);

            let mut notes: Vec<String> = Vec::new();
            let mut registry: Vec<String> = Vec::new();
            let mut contacts: Vec<(&str, String)> = Vec::new();
            let mut portrait: Option<i64> = None;
            // fotky přímo u osoby v pořadí souboru (portrét, když žádná není označená _PRIM)
            let mut own_media: Vec<i64> = Vec::new();
            let mut media_links: Vec<i64> = Vec::new();
            // vztahy k jiným osobám zapsané přímo u osoby (ASSO), zpracují se po událostech
            let mut person_assoc: Vec<&Node> = Vec::new();
            let mut baptism: Option<i64> = None;
            let mut person_sources: Vec<&Node> = Vec::new();
            // „Kde už jsem hledal“; poznámka s týmž seznamem pro jiné programy se nepřevezme
            let searched: Vec<(&Node, Search<'_>)> = rec
                .children_with("_SEARCH")
                .filter_map(|c| {
                    let book = c.pointer().and_then(|p| ctx.sources.get(p))?;
                    let state = SearchState::from_code(c.value_of("_RESULT"));
                    let extent = c.value_of("_EXTENT").trim();
                    Some((c, (book.value_of("TITL").trim(), extent, state)))
                })
                .collect();
            let books: Vec<Search<'_>> = searched.iter().map(|(_, s)| *s).collect();
            let searches_note = own_searches_note(rec, &books);

            for c in &rec.children {
                let tag = c.tag.as_str();
                match tag {
                    "NOTE" if searches_note.is_some_and(|n| std::ptr::eq(n, c)) => {}
                    "_SEARCH" if searched.iter().any(|(n, _)| std::ptr::eq(*n, c)) => {}
                    "NAME" | "SEX" | "RESN" | "FAMC" | "FAMS" | "REFN" | "CHAN" | "CREA"
                    | "_CREA" | "_MARNM" | "_MARN" | "_FATHER_UNKNOWN" => {}
                    "_GROUP" => w.group(id, &c.value)?,
                    "NOTE" | "SNOTE" => {
                        let t = ctx.note_text(c);
                        match t.strip_prefix(REGISTRY_PREFIX) {
                            Some(r) => registry.push(r.trim().to_string()),
                            None => notes.push(t),
                        }
                    }
                    "SOUR" => person_sources.push(c),
                    "ASSO" => person_assoc.push(c),
                    "OBJE" => {
                        for (m, prim) in ctx.media(&w, c)? {
                            own_media.push(m);
                            if prim && portrait.is_none() {
                                portrait = Some(m);
                            } else {
                                media_links.push(m);
                            }
                        }
                    }
                    "PHON" | "EMAIL" | "EMAI" | "_EMAIL" | "WWW" | "_WWW" | "_URL" => {
                        contacts.push((contact_kind(tag), c.value.trim().to_string()));
                    }
                    "RELI"
                        if c.children
                            .iter()
                            .all(|x| x.tag == "SOUR" || x.tag == "NOTE") =>
                    {
                        w.attribute(id, "religion", 0, &c.value)?;
                    }
                    "NATI" => {
                        w.attribute(id, "nationality", 0, &c.value)?;
                    }
                    "FACT" | "_FACT" => {
                        let ty = c.value_of("TYPE").trim().to_string();
                        let low = ty.to_lowercase();
                        let citizenship = crate::i18n::Lang::ALL.iter().any(|&l| {
                            low == crate::i18n::lookup_in(l, &["attr.citizenship"]).to_lowercase()
                        });
                        if citizenship
                            || low.contains("občanství")
                            || low.contains("citizenship")
                            || low.contains("příslušnost")
                        {
                            w.attribute(id, "citizenship", 0, &c.value)?;
                        } else if ty.is_empty() {
                            notes.push(c.value.trim().to_string());
                        } else {
                            let pos = match ctx.custom_types.iter().position(|t| *t == ty) {
                                Some(p) => Some(p),
                                None if ctx.custom_types.len() < 5 => {
                                    ctx.custom_types.push(ty.clone());
                                    Some(ctx.custom_types.len() - 1)
                                }
                                None => None,
                            };
                            match pos {
                                Some(p) => {
                                    w.attribute(id, &format!("custom{}", p + 1), 0, &c.value)?
                                }
                                None => notes.push(format!("{ty}: {}", c.value.trim())),
                            }
                        }
                    }
                    "TITL" | "CAST" | "DSCR" | "IDNO" | "NCHI" | "NMR" | "PROP" | "SSN" => {
                        let label = crate::i18n::text(match tag {
                            "TITL" => "gedcom.tag.titl",
                            "CAST" => "gedcom.tag.cast",
                            "DSCR" => "gedcom.tag.dscr",
                            "IDNO" => "gedcom.tag.idno",
                            "NCHI" => "gedcom.tag.nchi",
                            "NMR" => "gedcom.tag.nmr",
                            "PROP" => "gedcom.tag.prop",
                            _ => "gedcom.tag.ssn",
                        });
                        if !c.value.trim().is_empty() {
                            notes.push(format!("{label}: {}", c.value.trim()));
                        }
                    }
                    _ => {
                        let Some(kind) = person_event_kind(tag).or_else(|| {
                            // RELI jako událost s datem/místem
                            (tag == "RELI").then(|| EventKind::Custom("religion".into()))
                        }) else {
                            ctx.skip(tag);
                            continue;
                        };
                        // vyznání s datem nebo místem zapisuje export jako obecnou událost
                        let religion =
                            from_atavia && tag == "EVEN" && c.value_of("TYPE").trim() == "religion";
                        let kind = if religion {
                            EventKind::Custom("religion".into())
                        } else {
                            kind
                        };
                        // „1 DEAT Y“ bez údajů jen říká, že událost nastala
                        if c.value.trim().eq_ignore_ascii_case("Y") && c.children.is_empty() {
                            continue;
                        }
                        if tag == "RELI" && !c.value.trim().is_empty() {
                            w.attribute(id, "religion", 0, &c.value)?;
                        }
                        let (date, date_text) = Ctx::date_of(c);
                        let place = Ctx::place_of(c);
                        let mut desc: Vec<String> = Vec::new();
                        let value = c.value.trim();
                        let ty = c.value_of("TYPE").trim();
                        match kind {
                            EventKind::Occupation | EventKind::Education => {
                                if !value.is_empty() {
                                    desc.push(value.to_string());
                                }
                            }
                            // bydliště zadané jen hodnotou se použije jako místo (níže)
                            EventKind::Residence => {}
                            _ => {
                                if !value.is_empty() && !value.eq_ignore_ascii_case("Y") {
                                    desc.push(value.to_string());
                                }
                            }
                        }
                        if !ty.is_empty() && !religion {
                            desc.insert(0, ty.to_string());
                        }
                        for n in own_notes(c, kind.code()) {
                            desc.push(ctx.note_text(n));
                        }
                        let place = if place.is_empty() && kind == EventKind::Residence {
                            value.to_string()
                        } else {
                            place
                        };
                        // kontakty v bydlišti (Ancestry 1 je ukládala sem)
                        for cc in &c.children {
                            if matches!(
                                cc.tag.as_str(),
                                "PHON" | "EMAIL" | "EMAI" | "_EMAIL" | "WWW" | "_WWW"
                            ) {
                                contacts.push((contact_kind(&cc.tag), cc.value.trim().to_string()));
                            }
                        }
                        let only_contacts = kind == EventKind::Residence
                            && place.is_empty()
                            && date.is_none()
                            && date_text.is_empty()
                            && desc.is_empty();
                        // bydliště uvedené jen číslem a značkou „ověřeno“ má co říct
                        if only_contacts && !(opts.for_merge && confirmed(c)) {
                            continue;
                        }
                        let ev = w.event(
                            kind.clone(),
                            Some(id),
                            None,
                            date,
                            &date_text,
                            &place,
                            &desc.join("\n"),
                            marked_primary(c, kind.code()),
                        )?;
                        if marked_unverified(c) {
                            w.unverified(ev, &verify_note(c))?;
                        }
                        if opts.for_merge {
                            uid::remember(&w.tx, UidKind::Event, ev, uid_of(c))?;
                            if confirmed(c) {
                                verified.events.push((ev, verified_mark(c)));
                            }
                        }
                        if kind == EventKind::Baptism && baptism.is_none() {
                            baptism = Some(ev);
                        }
                        w.detail(ev, "cause", c.value_of("CAUS"))?;
                        for s in c.children_with("SOUR") {
                            ctx.cite(&w, s, "event_id", ev)?;
                        }
                        // role v pořadí ze souboru, textové i propojené s osobou
                        for a in &c.children {
                            let text_role = match a.tag.as_str() {
                                "_GODP" => "godparent",
                                "_OFFI" => "officiant",
                                "_MIDW" => "midwife",
                                "_LRIT" => "last_rites",
                                "_WITN" => witness_kind(a),
                                "ASSO" => "",
                                _ => continue,
                            };
                            if !text_role.is_empty() {
                                w.detail(ev, text_role, &a.value)?;
                                continue;
                            }
                            let role = assoc_role(a);
                            let kind = if role.contains("godp")
                                || role.contains("kmot")
                                || role.contains("pate")
                            {
                                "godparent"
                            } else if role.contains("witn") || role.contains("svěd") {
                                witness_kind(a)
                            } else if role.contains("midw")
                                || role.contains("porod")
                                || role.contains("hebamme")
                            {
                                "midwife"
                            } else if role.contains("rites")
                                || role.contains("zaopat")
                                || role.contains("unction")
                            {
                                "last_rites"
                            } else if role.contains("offic")
                                || role.contains("priest")
                                || role.contains("clergy")
                                || role.contains("odd")
                                || role.contains("křt")
                                || role.contains("pohřb")
                            {
                                "officiant"
                            } else {
                                continue;
                            };
                            let name = assoc_name(a);
                            w.detail(ev, kind, &name)?;
                            if let Some(p) = a.pointer() {
                                links.push((ev, kind, name, p.to_string()));
                            }
                        }
                        for o in c.children_with("OBJE") {
                            for (m, _) in ctx.media(&w, o)? {
                                media_links.push(m);
                            }
                        }
                    }
                }
            }
            // kmotr u osoby patří ke křtu, ostatní vztahy (poručník, přítel …) do poznámky
            for a in person_assoc {
                let role = assoc_role(a);
                let name = assoc_name(a);
                if name.is_empty() {
                    continue;
                }
                let godparent =
                    role.contains("godp") || role.contains("kmot") || role.contains("pate");
                match baptism {
                    Some(ev) if godparent => {
                        w.detail(ev, "godparent", &name)?;
                        if let Some(p) = a.pointer() {
                            links.push((ev, "godparent", name, p.to_string()));
                        }
                    }
                    _ => {
                        let phrase = a.value_of("PHRASE").trim();
                        let label = if !phrase.is_empty() {
                            phrase.to_string()
                        } else if godparent {
                            tr!("gedcom.assoc.godparent")
                        } else if role.is_empty() || role == "other" {
                            tr!("gedcom.assoc.other")
                        } else {
                            let mut r = role.replace('_', " ");
                            if let Some(f) = r.get(..1) {
                                r = f.to_uppercase() + &r[1..];
                            }
                            r
                        };
                        notes.push(format!("{label}: {name}"));
                    }
                }
            }
            for (i, (kind, value)) in contacts.iter().enumerate() {
                let pos = contacts[..i].iter().filter(|(k, _)| k == kind).count();
                w.attribute(id, kind, pos, value)?;
            }
            let parts = if opts.for_merge {
                1
            } else {
                notes.len().max(1)
            };
            for part in notes.chunks(parts) {
                w.note(id, "note", part)?;
            }
            w.note(id, "registry", &registry)?;
            for s in person_sources {
                ctx.cite(&w, s, "person_id", id)?;
            }
            let mut searches = Vec::new();
            for (n, (_, extent, state)) in &searched {
                if let Some(source) = ctx.source_id(&w, n)? {
                    searches.push(crate::sources::SourceSearch {
                        source,
                        extent: extent.to_string(),
                        state: *state,
                    });
                }
            }
            crate::sources::searches::add_searches(&w.tx, id, &searches)?;
            // Jiné programy (Gramps …) hlavní fotku neoznačují: portrétem je první fotka osoby.
            // Soubor z Atavie ji označí vždy, takže osoba bez _PRIM tam portrét nemá.
            if portrait.is_none() && !from_atavia && opts.guess_portrait {
                for &m in &own_media {
                    let kind: String =
                        w.tx.query_row("SELECT kind FROM media WHERE id = ?1", [m], |r| r.get(0))?;
                    if kind == "photo" || kind == "portrait" {
                        portrait = Some(m);
                        media_links.retain(|&x| x != m);
                        break;
                    }
                }
            }
            if let Some(p) = portrait {
                w.tx.execute(
                    "UPDATE person SET portrait_media_id = ?1 WHERE id = ?2",
                    params![p, id],
                )?;
            }
            for (pos, m) in media_links.iter().enumerate() {
                w.tx.execute(
                    "INSERT OR IGNORE INTO media_link (media_id, person_id, position) VALUES (?1, ?2, ?3)",
                    params![m, id, pos as i64],
                )?;
            }
        }
        ctx.report.people = ctx.people.len();

        // Pořadí svazků u každého partnera podle FAMS
        let mut fams_order: HashMap<(&str, &str), i64> = HashMap::new();
        // Vztah dítěte k rodině podle FAMC/PEDI
        let mut pedigree: HashMap<(&str, &str), ChildRelation> = HashMap::new();
        let mut famc_extra: Vec<(&str, &str)> = Vec::new();
        // Neověření rodiče: (rodina, dítě, otec, matka)
        let mut suspect: Vec<(&str, &str, bool, bool)> = Vec::new();
        // Ověření rodiče (`_VERIFIED`), stejně
        let mut sure_parents: Vec<(&str, &str, bool, bool)> = Vec::new();
        for rec in &indis {
            let Some(x) = rec.xref.as_deref() else {
                continue;
            };
            for (i, f) in rec.children_with("FAMS").enumerate() {
                if let Some(p) = f.pointer() {
                    fams_order.insert((x, p), i as i64);
                }
            }
            for f in rec.children_with("FAMC") {
                if let Some(p) = f.pointer() {
                    famc_extra.push((p, x));
                    let sure = parents_marked(f, "_VERIFIED");
                    if sure != (false, false) {
                        sure_parents.push((p, x, sure.0, sure.1));
                    }
                    match suspect_parents(f) {
                        (father, mother) if father && !sure.0 || mother && !sure.1 => {
                            suspect.push((p, x, father && !sure.0, mother && !sure.1));
                        }
                        _ => {}
                    }
                    let rel = f
                        .children_with("PEDI")
                        .next()
                        .map_or(ChildRelation::Birth, |p| {
                            // GEDCOM 7 má nevlastní rodiče jako OTHER s upřesněním
                            let phrase = p.value_of("PHRASE");
                            if p.value.trim().eq_ignore_ascii_case("other") && is_step(phrase) {
                                ChildRelation::Step
                            } else {
                                relation(&p.value)
                            }
                        });
                    if rel != ChildRelation::Birth {
                        pedigree.insert((p, x), rel);
                    }
                }
            }
        }

        // Rodiny
        let mut fam_ids: HashMap<&str, i64> = HashMap::new();
        let mut children_of: HashMap<i64, HashSet<PersonId>> = HashMap::new();
        let mut parents_in: HashMap<&str, (Option<PersonId>, Option<PersonId>)> = HashMap::new();
        for rec in records.iter().filter(|r| r.tag == "FAM") {
            let Some(fx) = rec.xref.as_deref() else {
                continue;
            };
            let person = |tag: &str| -> Option<(&str, PersonId)> {
                let p = rec.child(tag)?.pointer()?;
                ctx.people.get(p).map(|id| (p, *id))
            };
            let (h, wf) = (person("HUSB"), person("WIFE"));
            parents_in.insert(fx, (h.map(|p| p.1), wf.map(|p| p.1)));
            for tag in ["HUSB", "WIFE"] {
                if let Some(p) = rec.child(tag).and_then(Node::pointer)
                    && !ctx.people.contains_key(p)
                {
                    ctx.report.warnings.push(tr!(
                        "gedcom.missing_partner",
                        family = fx,
                        person = p
                    ));
                }
            }
            let not_married = rec.value_of("_STAT").to_uppercase().contains("NOT MARRIED")
                || rec.value_of("_STAT").to_uppercase().contains("UNMARRIED")
                || rec.child("MARR").is_some_and(|m| {
                    let t = m.value_of("TYPE").to_lowercase();
                    t.contains("partner") || t.contains("unmarried") || t.contains("nesezdan")
                })
                || rec
                    .children
                    .iter()
                    .any(|c| c.tag == "NO" && c.value.trim() == "MARR");
            let has = |t: &str| rec.child(t).is_some();
            let kind = if has("DIV") || has("DIVF") || has("ANUL") {
                UnionKind::Divorced
            } else if has("MARR") && !not_married {
                UnionKind::Married
            } else {
                UnionKind::Partners
            };
            let pos = |p: Option<(&str, PersonId)>| {
                p.and_then(|(x, _)| fams_order.get(&(x, fx)).copied())
                    .unwrap_or(0)
            };
            w.tx.execute(
                "INSERT INTO family (kind, partner1, partner2, position1, position2) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![kind.code(), h.map(|p| p.1), wf.map(|p| p.1), pos(h), pos(wf)],
            )?;
            let fam = w.tx.last_insert_rowid();
            fam_ids.insert(fx, fam);
            if let (Some(husband), Some(wife), false) = (h, wf, not_married)
                && let Some(marr) = rec.child("MARR")
            {
                let date = Ctx::date_of(marr).0.and_then(|d| d.sort_key());
                maiden.wedding(wife.1, husband.1, date, pos(wf));
            }
            let mut partner_notes: Vec<String> = Vec::new();
            // fotky u rodiny a jejích událostí dostanou oba partneři
            let mut family_media: Vec<i64> = Vec::new();
            for c in &rec.children {
                let tag = c.tag.as_str();
                match tag {
                    "HUSB" | "WIFE" | "CHIL" | "NCHI" | "_STAT" | "CHAN" | "CREA" | "REFN"
                    | "NO" => {}
                    "NOTE" | "SNOTE" => partner_notes.push(ctx.note_text(c)),
                    "SOUR" => {
                        let s = ctx.source_text(c);
                        if !s.is_empty() {
                            partner_notes.push(format!("Pramen ke svazku: {s}"));
                        }
                    }
                    "OBJE" => {
                        for (m, _) in ctx.media(&w, c)? {
                            family_media.push(m);
                        }
                    }
                    "FACT" => {
                        let ty = c.value_of("TYPE").trim();
                        let value = c.value.trim();
                        if !value.is_empty() {
                            partner_notes.push(if ty.is_empty() {
                                value.to_string()
                            } else {
                                format!("{ty}: {value}")
                            });
                        }
                    }
                    // bydliště a sčítání celé rodiny: událost každého z partnerů
                    "RESI" | "CENS" => {
                        let ekind = if tag == "RESI" {
                            EventKind::Residence
                        } else {
                            EventKind::Custom("census".into())
                        };
                        let (date, date_text) = Ctx::date_of(c);
                        let value = c.value.trim();
                        let value = if value.eq_ignore_ascii_case("Y") {
                            ""
                        } else {
                            value
                        };
                        let mut place = Ctx::place_of(c);
                        let mut desc: Vec<String> = Vec::new();
                        if place.is_empty() && tag == "RESI" {
                            place = value.to_string();
                        } else if !value.is_empty() {
                            desc.push(value.to_string());
                        }
                        let ty = c.value_of("TYPE").trim();
                        if !ty.is_empty() {
                            desc.insert(0, ty.to_string());
                        }
                        for n in c.children_with("NOTE") {
                            desc.push(ctx.note_text(n));
                        }
                        for o in c.children_with("OBJE") {
                            for (m, _) in ctx.media(&w, o)? {
                                family_media.push(m);
                            }
                        }
                        if place.is_empty()
                            && date.is_none()
                            && date_text.is_empty()
                            && desc.is_empty()
                        {
                            continue;
                        }
                        for p in [h, wf].into_iter().flatten() {
                            let ev = w.event(
                                ekind.clone(),
                                Some(p.1),
                                None,
                                date.clone(),
                                &date_text,
                                &place,
                                &desc.join("\n"),
                                false,
                            )?;
                            for s in c.children_with("SOUR") {
                                ctx.cite(&w, s, "event_id", ev)?;
                            }
                        }
                    }
                    _ => {
                        let Some(ekind) = family_event_kind(tag) else {
                            ctx.skip(tag);
                            continue;
                        };
                        if (ekind == EventKind::Marriage && not_married)
                            || (c.value.trim().eq_ignore_ascii_case("Y") && c.children.is_empty())
                        {
                            continue;
                        }
                        let (date, date_text) = Ctx::date_of(c);
                        let mut desc: Vec<String> = Vec::new();
                        let ty = c.value_of("TYPE").trim();
                        if !ty.is_empty() && ekind != EventKind::Marriage {
                            desc.push(ty.to_string());
                        }
                        let value = c.value.trim();
                        if !value.is_empty() && !value.eq_ignore_ascii_case("Y") {
                            desc.push(value.to_string());
                        }
                        for n in own_notes(c, ekind.code()) {
                            desc.push(ctx.note_text(n));
                        }
                        let ev = w.event(
                            ekind.clone(),
                            None,
                            Some(fam),
                            date,
                            &date_text,
                            &Ctx::place_of(c),
                            &desc.join("\n"),
                            marked_primary(c, ekind.code()),
                        )?;
                        if marked_unverified(c) {
                            w.unverified(ev, &verify_note(c))?;
                        }
                        if opts.for_merge {
                            uid::remember(&w.tx, UidKind::Event, ev, uid_of(c))?;
                            if confirmed(c) {
                                verified.events.push((ev, verified_mark(c)));
                            }
                        }
                        for o in c.children_with("_OFFI") {
                            w.detail(ev, "officiant", &o.value)?;
                        }
                        for x in c.children_with("_WITN") {
                            w.detail(ev, witness_kind(x), &x.value)?;
                        }
                        for a in c.children_with("ASSO") {
                            let role = assoc_role(a);
                            let kind = if role.contains("witn") || role.contains("svěd") {
                                // svědek zapsaný odkazem nebo jménem jako samostatná osoba
                                witness_kind(a)
                            } else if role.contains("offic")
                                || role.contains("priest")
                                || role.contains("clergy")
                                || role.contains("odd")
                            {
                                "officiant"
                            } else {
                                continue;
                            };
                            let name = assoc_name(a);
                            w.detail(ev, kind, &name)?;
                            if let Some(p) = a.pointer() {
                                links.push((ev, kind, name, p.to_string()));
                            }
                        }
                        for s in c.children_with("SOUR") {
                            ctx.cite(&w, s, "event_id", ev)?;
                        }
                        for o in c.children_with("OBJE") {
                            for (m, _) in ctx.media(&w, o)? {
                                family_media.push(m);
                            }
                        }
                    }
                }
            }
            for p in [h, wf].into_iter().flatten() {
                for m in &family_media {
                    w.tx.execute(
                        "INSERT OR IGNORE INTO media_link (media_id, person_id, position)
                         VALUES (?1, ?2, (SELECT COALESCE(MAX(position) + 1, 0) FROM media_link WHERE person_id = ?2))",
                        params![m, p.1],
                    )?;
                }
            }
            // Poznámky ke svazku dostanou oba partneři
            if !partner_notes.is_empty() {
                for p in [h, wf].into_iter().flatten() {
                    w.note(p.1, "note", &partner_notes)?;
                }
            }
            // Děti v pořadí podle souboru
            let mut pos = 0i64;
            for c in rec.children_with("CHIL") {
                let Some(cx) = c.pointer() else { continue };
                let Some(&child) = ctx.people.get(cx) else {
                    ctx.report
                        .warnings
                        .push(tr!("gedcom.missing_child", family = fx, child = cx));
                    continue;
                };
                // vztah k otci a k matce zvlášť; bez něj platí PEDI pro oba
                let to_parent = |tag: &str| c.children_with(tag).next().map(|x| relation(&x.value));
                let both = pedigree.get(&(fx, cx)).copied();
                let main = both.unwrap_or(ChildRelation::Birth);
                let father = to_parent("_FREL").unwrap_or(main);
                let mother = to_parent("_MREL").unwrap_or(main);
                // rodina s vlastním rodičem je ta vlastní, neříká-li PEDI něco jiného
                let (rel, other) = match (h, wf) {
                    (Some(_), None) => (father, None),
                    (None, Some(_)) => (mother, None),
                    (Some(f), Some(_)) if father != mother && mother == main => {
                        (mother, Some((f.1, father)))
                    }
                    (Some(_), Some(m)) if father != mother && father == main => {
                        (father, Some((m.1, mother)))
                    }
                    (Some(_), Some(m)) if father != mother => (father, Some((m.1, mother))),
                    _ => (father, None),
                };
                if children_of.entry(fam).or_default().insert(child) {
                    w.tx.execute(
                        "INSERT OR IGNORE INTO family_child (family_id, person_id, relation, position) VALUES (?1, ?2, ?3, ?4)",
                        params![fam, child, rel.code(), pos],
                    )?;
                    if let Some((parent, relation)) = other {
                        w.tx.execute(
                            "UPDATE family_child SET other_parent = ?3, other_relation = ?4
                             WHERE family_id = ?1 AND person_id = ?2",
                            params![fam, child, parent, relation.code()],
                        )?;
                    }
                    pos += 1;
                }
            }
        }
        // Děti uvedené jen u sebe (FAMC) a ne v rodině
        for (fx, cx) in famc_extra {
            let (Some(&fam), Some(&child)) = (fam_ids.get(fx), ctx.people.get(cx)) else {
                continue;
            };
            if children_of.entry(fam).or_default().insert(child) {
                let rel = pedigree
                    .get(&(fx, cx))
                    .copied()
                    .unwrap_or(ChildRelation::Birth);
                let pos = children_of[&fam].len() as i64 - 1;
                w.tx.execute(
                    "INSERT OR IGNORE INTO family_child (family_id, person_id, relation, position) VALUES (?1, ?2, ?3, ?4)",
                    params![fam, child, rel.code(), pos],
                )?;
            }
        }
        let links_of = |list: Vec<(&str, &str, bool, bool)>| {
            let mut out: Vec<(PersonId, PersonId)> = Vec::new();
            for (fx, cx, father, mother) in list {
                if let (Some(&(h, wf)), Some(&child)) = (parents_in.get(fx), ctx.people.get(cx)) {
                    let parents = [h.filter(|_| father), wf.filter(|_| mother)];
                    out.extend(parents.into_iter().flatten().map(|p| (child, p)));
                }
            }
            out
        };
        for (child, parent) in links_of(suspect) {
            crate::relation::unverified::mark(&w.tx, child, parent)?;
        }
        verified.parents = links_of(sure_parents);
        ctx.report.families = fam_ids.len();
        if opts.married_surnames && !from_atavia {
            let filled = maiden.apply(&w.tx, opts.female_forms)?;
            if filled > 0 {
                let text = trn!("gedcom.married_surnames", filled);
                ctx.report.warnings.insert(0, text);
            }
        }

        for (ev, kind, value, xref) in links {
            if let Some(&p) = ctx.people.get(&xref) {
                w.tx.execute(
                    "UPDATE event_detail SET person_id = ?4 WHERE id = (
                         SELECT id FROM event_detail WHERE event_id = ?1 AND kind = ?2
                           AND value = ?3 AND person_id IS NULL ORDER BY id LIMIT 1)",
                    rusqlite::params![ev, kind, value.trim(), p],
                )?;
            }
        }

        for ids in std::mem::take(&mut ctx.records).into_values() {
            crate::sources::record::join(&w.tx, &ids, &[], None)?;
        }
        for id in std::mem::take(&mut ctx.main_citations) {
            crate::sources::main_event::set_main_citation(&w.tx, id)?;
            if opts.for_merge {
                uid::remember(&w.tx, UidKind::MainRecord, id, "main")?;
            }
        }

        // Obrázek jen u zápisu z pramene je snímek listiny, ne fotka, neříká-li soubor jinak
        for id in std::mem::take(&mut ctx.guessed_photos) {
            w.tx.execute(
                "UPDATE media SET kind = 'document' WHERE id = ?1
                     AND EXISTS (SELECT 1 FROM citation_image WHERE media_id = ?1)
                     AND NOT EXISTS (SELECT 1 FROM media_link WHERE media_id = ?1)
                     AND NOT EXISTS (SELECT 1 FROM person WHERE portrait_media_id = ?1)",
                [id],
            )?;
        }

        crate::sources::uploads::mark_imported(&w.tx)?;

        // Záznamy nejvyšší úrovně, které se nepřevádějí
        for r in records {
            if !matches!(
                r.tag.as_str(),
                "INDI" | "FAM" | "NOTE" | "OBJE" | "SOUR" | "REPO"
            ) {
                ctx.skip(&r.tag);
            }
        }

        if opts.for_merge {
            remember_removals(&w.tx, &removals(records))?;
            merge_verified::remember(&w.tx, &verified)?;
            let mut orders = image_removals(records);
            for rec in records.iter().filter(|r| r.tag == "_REPLACE") {
                for image in rec.children_with("_IMAGE") {
                    let media = match image.child("FILE") {
                        Some(file) => ctx.media_file(&w, image, image, file)?.map(|m| m.0),
                        None => None,
                    };
                    orders.push(ImageOrder::Replace {
                        image: image.value.trim().to_string(),
                        media,
                    });
                }
            }
            remember_orders(&w.tx, &orders)?;
            let tree = head.map_or("", |h| h.value_of("_TREE")).trim();
            if !tree.is_empty() {
                w.tx.execute(
                    "INSERT INTO meta (key, value) VALUES (?1, ?2)",
                    [crate::media::merge::FROM_TREE, tree],
                )?;
            }
        }

        // Údaje o rodokmenu
        let author = head
            .and_then(|h| h.child("SUBM"))
            .and_then(|s| s.pointer())
            .and_then(|p| records.iter().find(|r| r.xref.as_deref() == Some(p)))
            .map(|s| s.value_of("NAME").trim().to_string())
            .unwrap_or_default();
        let head_note = head
            .map(|h| h.value_of("NOTE").to_string())
            .unwrap_or_default();
        let created = head
            .and_then(|h| h.child("DATE"))
            .and_then(|d| from_gedcom(&d.value, ""))
            .map(|(_, t)| t)
            .unwrap_or_default();
        let mut meta: Vec<(String, String)> = vec![
            ("name".into(), name.to_string()),
            ("author".into(), author),
            ("created".into(), created),
            ("note".into(), head_note),
            (
                "imported_from".into(),
                format!("{} {}", ctx.report.format, program)
                    .trim()
                    .to_string(),
            ),
        ];
        for (i, t) in ctx.custom_types.iter().enumerate() {
            meta.push((format!("custom{}_label", i + 1), t.clone()));
        }
        for (k, v) in meta {
            if !v.trim().is_empty() {
                w.tx.execute(
                    "INSERT INTO meta (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![k, v.trim()],
                )?;
            }
        }

        if ctx.missing_media > 0 {
            let head = trn!(
                "gedcom.missing_media",
                ctx.missing_media,
                where = tr!("gedcom.missing_media_where")
            );
            ctx.report.warnings.push(super::with_examples(
                head,
                &ctx.missing_paths,
                ctx.missing_media,
            ));
        }
        if !ctx.skipped.is_empty() {
            let list = ctx
                .skipped
                .iter()
                .map(|(t, n)| format!("{t} ({n}×)"))
                .collect::<Vec<_>>()
                .join(", ");
            ctx.report.warnings.push(tr!("gedcom.skipped", list = list));
        }
        // hlavní je událost označená _PRIM, jinak první svého druhu (jako při úpravách)
        w.tx.execute_batch(
            "UPDATE event SET is_primary = 0 WHERE is_primary AND id NOT IN
                 (SELECT min(id) FROM event WHERE is_primary GROUP BY person_id, family_id, kind);
             UPDATE event SET is_primary = 1 WHERE id IN
                 (SELECT min(id) FROM event GROUP BY person_id, family_id, kind HAVING max(is_primary) = 0);",
        )?;
        // souřadnice, poznámky a jiné názvy míst (PLAC › MAP, NOTE, TRAN)
        let details = crate::places::gedcom::collect(records, &|n| ctx.note_text(n));
        crate::places::gedcom::apply(&w.tx, &w.places, &details)?;
        ctx.report.events = w.events;
        let report = ctx.report;
        w.tx.commit()?;
        Ok(report)
    }
}

fn contact_kind(tag: &str) -> &'static str {
    match tag {
        "PHON" => "phone",
        "WWW" | "_WWW" | "_URL" => "web",
        _ => "email",
    }
}

/// Upřesnění vztahu znamená nevlastní rodiče (v kterémkoli jazyce, do kterého program vyváží)?
fn is_step(phrase: &str) -> bool {
    let phrase = phrase.trim().to_lowercase();
    crate::i18n::Lang::ALL
        .iter()
        .any(|&l| crate::i18n::lookup_in(l, &["gedcom.step_phrase"]).to_lowercase() == phrase)
}

/// Je u vazby na rodinu (`FAMC`) neověřený otec a matka? Vlastní značka rodiče rozliší;
/// samotný stav „zpochybněno“ z jiného programu platí pro oba.
fn suspect_parents(famc: &Node) -> (bool, bool) {
    match parents_marked(famc, "_UNVERIFIED") {
        (false, false) => {
            let both = famc
                .value_of("STAT")
                .trim()
                .eq_ignore_ascii_case("challenged");
            (both, both)
        }
        marked => marked,
    }
}

/// Otec a matka, kterých se u vazby na rodinu týká značka `tag`.
fn parents_marked(famc: &Node, tag: &str) -> (bool, bool) {
    match famc.value_of(tag).trim().to_uppercase().as_str() {
        "HUSB" => (true, false),
        "WIFE" => (false, true),
        "BOTH" => (true, true),
        _ => (false, false),
    }
}

fn relation(pedi: &str) -> ChildRelation {
    match pedi.trim().to_lowercase().as_str() {
        "adopted" => ChildRelation::Adopted,
        "foster" => ChildRelation::Foster,
        "step" | "stepchild" => ChildRelation::Step,
        _ => ChildRelation::Birth,
    }
}

/// Co pramen zaznamenává (`SOUR.DATA.EVEN`): druhy událostí, období `FROM … TO …`
/// a obce z `PLAC` (u každého `EVEN` může být jiná).
fn source_scope(rec: &Node) -> crate::sources::SourceScope {
    let mut scope = crate::sources::SourceScope {
        volume: rec.value_of("_VOLUME").trim().to_string(),
        ..Default::default()
    };
    let Some(data) = rec.child("DATA") else {
        return scope;
    };
    for even in data.children_with("EVEN") {
        for tag in even.value.split(',').map(|t| t.trim().to_uppercase()) {
            let kind = match tag.as_str() {
                "BIRT" | "CHR" | "BAPM" => "birth",
                "MARR" | "MARB" | "MARL" | "MARC" => "marriage",
                "DEAT" | "BURI" | "CREM" => "death",
                _ => continue,
            };
            if !scope.kinds.iter().any(|k| k == kind) {
                scope.kinds.push(kind.to_string());
            }
        }
        let date = even.value_of("DATE").to_uppercase();
        let year_after = |word: &str| -> Option<i32> {
            let mut it = date.split_whitespace().skip_while(|w| *w != word).skip(1);
            // „FROM 12 MAR 1784“: rok je poslední číslo před dalším klíčovým slovem
            let mut year = None;
            for w in it.by_ref() {
                if matches!(w, "TO" | "AND") {
                    break;
                }
                if let Ok(y) = w.parse::<i32>() {
                    year = Some(y);
                }
            }
            year
        };
        if let Some(y) = year_after("FROM") {
            scope.from = Some(scope.from.map_or(y, |f| f.min(y)));
        }
        if let Some(y) = year_after("TO") {
            scope.to = Some(scope.to.map_or(y, |t| t.max(y)));
        }
        let place = even.value_of("PLAC");
        let place = place.split(',').next().unwrap_or("").trim();
        if !place.is_empty() {
            scope.places.push(place.to_string());
        }
    }
    scope.cleaned()
}
