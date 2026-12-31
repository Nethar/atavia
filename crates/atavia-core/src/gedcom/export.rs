//! Export rodokmenu do GEDCOM 5.5.1 nebo 7.0 (volitelně jako balíček GEDZIP s fotkami).

use std::collections::{BTreeMap, HashMap};
use std::io::Write;

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use super::dates::{date_text, to_gedcom};
use super::files::to_url;
use super::uid::{self, UidKind};
use crate::card::EVENT_ORDER;
use crate::date::GenDate;
use crate::store::{Store, StoreError};
use crate::web::Selection;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GedcomVersion {
    /// GEDCOM 5.5.1: nejrozšířenější, umí ho skoro každý program.
    #[default]
    V551,
    /// GEDCOM 7.0: nejnovější verze.
    V70,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GedcomExportOptions {
    pub version: GedcomVersion,
    /// Které osoby exportovat podle skupin (výchozí = všechny).
    pub selection: Selection,
    /// Exportovat fotky a soubory uložené přímo v rodokmenu (zapíšou se jako soubory).
    pub embedded_media: bool,
    /// Exportovat odkazy na soubory, které jsou v rodokmenu jen odkazem.
    pub linked_media: bool,
    /// U žijících osob uvést jen jméno, pohlaví a vazby (ochrana soukromí).
    pub private_living: bool,
    /// Vynechat pracovní údaje pátrání: „Kde už jsem hledal“ (i knihy, které jsou jen v něm)
    /// a text „Co ověřit“. Značka neověřeného údaje zůstane.
    pub without_research: bool,
    /// Složka (relativní k souboru GEDCOM), kam se uloží soubory z rodokmenu.
    pub media_dir: String,
}

impl Default for GedcomExportOptions {
    fn default() -> Self {
        Self {
            version: GedcomVersion::V551,
            selection: Selection::default(),
            embedded_media: true,
            linked_media: true,
            private_living: false,
            without_research: false,
            media_dir: "soubory".into(),
        }
    }
}

/// Výsledek exportu: text GEDCOM a soubory médií (relativní cesta → obsah).
#[derive(Debug, Clone, Default)]
pub struct GedcomExport {
    pub text: String,
    pub files: Vec<(String, Vec<u8>)>,
    pub people: usize,
    pub families: usize,
    /// GEDCOM 7.0: soubor začne značkou BOM (viz `bytes`).
    pub v7: bool,
}

impl GedcomExport {
    /// Obsah souboru GEDCOM. GEDCOM 7 je vždy v UTF-8 a nemá řádek CHAR, takže ho některé
    /// programy (např. Gramps) bez značky BOM čtou v jiném kódování a rozbijí diakritiku;
    /// norma BOM na začátku souboru dovoluje.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.text.len() + 3);
        if self.v7 {
            out.extend_from_slice("\u{feff}".as_bytes());
        }
        out.extend_from_slice(self.text.as_bytes());
        out
    }

    /// Balíček GEDZIP (GEDCOM 7): `gedcom.ged` a soubory médií v jednom ZIPu.
    pub fn to_gedzip(&self) -> Result<Vec<u8>, StoreError> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            let io = |e: zip::result::ZipError| StoreError::Io(std::io::Error::other(e));
            zip.start_file("gedcom.ged", opts).map_err(io)?;
            zip.write_all(&self.bytes())?;
            for (path, data) in &self.files {
                zip.start_file(path, opts).map_err(io)?;
                zip.write_all(data)?;
            }
            zip.finish().map_err(io)?;
        }
        Ok(buf.into_inner())
    }
}

struct Out {
    v7: bool,
    text: String,
}

impl Out {
    /// Zapíše řádek; víceřádkový text rozdělí do CONT, dlouhé řádky v 5.5.1 do CONC.
    fn line(&mut self, level: usize, tag: &str, value: &str) {
        let mut first = true;
        for part in value.split('\n') {
            let part = part.trim_end_matches('\r');
            let escaped = if self.v7 {
                match part.strip_prefix('@') {
                    Some(rest) if !is_pointer(part) => format!("@@{rest}"),
                    _ => part.to_string(),
                }
            } else if is_pointer(part) {
                part.to_string()
            } else {
                part.replace('@', "@@")
            };
            let (lvl, t) = if first {
                (level, tag)
            } else {
                (level + 1, "CONT")
            };
            first = false;
            if self.v7 {
                self.raw(lvl, t, &escaped);
            } else {
                // 5.5.1: řádek nejvýše 255 znaků, delší pokračuje v CONC
                let chars: Vec<char> = escaped.chars().collect();
                let mut chunks = chars.chunks(200).map(|c| c.iter().collect::<String>());
                self.raw(lvl, t, &chunks.next().unwrap_or_default());
                for c in chunks {
                    self.raw(level + 1, "CONC", &c);
                }
            }
        }
    }

    /// Jiné názvy, souřadnice a poznámka místa pod řádkem PLAC.
    fn place_details(&mut self, level: usize, d: &crate::places::gedcom::PlaceDetails) {
        use crate::places::gedcom::format_coord;
        for (name, lang) in &d.names {
            self.line(level, if self.v7 { "TRAN" } else { "_TRAN" }, name);
            if !lang.is_empty() {
                self.raw(level + 1, "LANG", lang);
            }
        }
        if let Some((lat, lon)) = d.coords {
            self.raw(level, "MAP", "");
            self.raw(level + 1, "LATI", &format_coord(lat, 'N', 'S'));
            self.raw(level + 1, "LONG", &format_coord(lon, 'E', 'W'));
        }
        if !d.note.is_empty() {
            self.line(level, "NOTE", &d.note);
        }
    }

    fn raw(&mut self, level: usize, tag: &str, value: &str) {
        self.text.push_str(&level.to_string());
        self.text.push(' ');
        self.text.push_str(tag);
        if !value.is_empty() {
            self.text.push(' ');
            self.text.push_str(value);
        }
        self.text.push_str("\r\n");
    }

    fn uid(&mut self, level: usize, uid: &str) {
        self.raw(level, if self.v7 { "UID" } else { "_UID" }, uid);
    }

    fn date(&mut self, level: usize, json: Option<&str>, text: &str) {
        let date = json.and_then(|j| serde_json::from_str::<GenDate>(j).ok());
        let (value, phrase) = match &date {
            Some(d) => to_gedcom(d),
            None if !text.trim().is_empty() => (String::new(), Some(text.trim().to_string())),
            None => return,
        };
        // text zadaný uživatelem, pokud se liší od běžného zápisu data
        let own = text.trim();
        let own = (date.is_some()
            && !own.is_empty()
            && date.as_ref().map(date_text).as_deref() != Some(own))
        .then_some(own);
        match (value.is_empty(), phrase) {
            (false, _) => {
                self.raw(level, "DATE", &value);
                if let Some(own) = own {
                    self.line(level + 1, if self.v7 { "PHRASE" } else { "_PHRASE" }, own);
                }
            }
            (true, Some(p)) if self.v7 => {
                self.raw(level, "DATE", "");
                self.line(level + 1, "PHRASE", &p);
            }
            (true, Some(p)) => self.line(level, "DATE", &format!("({p})")),
            (true, None) => {}
        }
    }

    /// Osoba zmíněná jen jménem (kmotr, svědek …).
    fn assoc(&mut self, level: usize, name: &str, role: &str, legacy_tag: &str) {
        if self.v7 {
            self.raw(level, "ASSO", "@VOID@");
            self.line(level + 1, "PHRASE", name);
            self.role(level + 1, role);
        } else {
            self.line(level, legacy_tag, name);
        }
    }

    /// Role ve verzi 7: `ROLE GODP`, nebo `ROLE OTHER` s upřesněním (`OTHER:midwife`).
    fn role(&mut self, level: usize, role: &str) {
        match role.strip_prefix("OTHER:") {
            Some(phrase) => {
                self.raw(level, "ROLE", "OTHER");
                self.line(level + 1, "PHRASE", phrase);
            }
            None => self.raw(level, "ROLE", role),
        }
    }
}

/// HUSB je muž; u dvou žen nebo neznámého pohlaví podle pořadí.
fn husband_wife<'a>(
    p1: &'a Option<i64>,
    p2: &'a Option<i64>,
    sex_of: &HashMap<i64, String>,
) -> (&'a Option<i64>, &'a Option<i64>) {
    let female = |p: &Option<i64>| p.and_then(|x| sex_of.get(&x)).is_some_and(|s| s == "F");
    if female(p1) && !female(p2) {
        (p2, p1)
    } else {
        (p1, p2)
    }
}

/// Citace pramene (`SOUR @SR…@` se stranou, odkazem na snímek, poznámkou
/// a obrázkem `OBJE`, pokud se obrázek exportuje: `media_ok`). U údaje k ověření má
/// spolehlivost `QUAY 1` (sporný), aby to poznaly i jiné programy. Označená část snímku je
/// v GEDCOM 7 standardní `CROP`, ve starší verzi totéž pod vlastní značkou `_CROP`.
fn write_citation(
    out: &mut Out,
    conn: &rusqlite::Connection,
    level: usize,
    c: &crate::sources::Citation,
    media_ok: &dyn Fn(i64) -> bool,
    event: Option<(&str, bool)>,
    tree: Option<u64>,
) -> Result<(), StoreError> {
    out.raw(level, "SOUR", &format!("@SR{}@", c.source));
    if !c.page.is_empty() {
        out.line(level + 1, "PAGE", &c.page);
    }
    // stejné číslo u víc údajů = tentýž zápis; GEDCOM tu žádnou standardní značku nemá
    if let Some(uid) = tree.and_then(|t| uid::record_text(t, c)) {
        out.raw(level + 1, "_UID", &uid);
    }
    // o čem zápis je; u ostatních údajů téhož zápisu značka není
    if let Some((tag, _)) = event
        && c.share.is_some()
        && c.main
    {
        out.raw(level + 1, "EVEN", tag);
    }
    if event.is_some_and(|(_, unverified)| unverified) {
        out.raw(level + 1, "QUAY", "1");
    }
    if !c.url.is_empty() {
        out.line(level + 1, "_URL", &c.url);
    }
    if !c.note.is_empty() {
        out.line(level + 1, "NOTE", &c.note);
    }
    for &m in &c.images {
        if media_ok(m) {
            out.raw(level + 1, "OBJE", &format!("@M{m}@"));
            let Some(frame) = c.frames.iter().find(|f| f.media == m) else {
                continue;
            };
            if let Some(size) = crate::sources::frame::image_size(conn, m)? {
                let (left, top, width, height) = frame.to_pixels(size);
                out.raw(level + 2, if out.v7 { "CROP" } else { "_CROP" }, "");
                out.raw(level + 3, "TOP", &top.to_string());
                out.raw(level + 3, "LEFT", &left.to_string());
                out.raw(level + 3, "HEIGHT", &height.to_string());
                out.raw(level + 3, "WIDTH", &width.to_string());
            }
        }
    }
    Ok(())
}

fn is_pointer(s: &str) -> bool {
    s.len() > 2 && s.starts_with('@') && s.ends_with('@') && !s[1..s.len() - 1].contains(' ')
}

const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

/// ISO čas `2020-03-12T10:11:12` jako GEDCOM datum a čas.
fn gedcom_time(iso: &str) -> Option<(String, String)> {
    let (d, t) = iso.split_once('T').unwrap_or((iso, ""));
    let mut p = d.split('-');
    let (y, m, day): (i32, usize, u32) = (
        p.next()?.parse().ok()?,
        p.next()?.parse().ok()?,
        p.next()?.parse().ok()?,
    );
    let month = MONTHS.get(m.checked_sub(1)?)?;
    let mut time: String = t.chars().take(8).collect();
    if t.ends_with('Z') && !time.is_empty() {
        time.push('Z');
    }
    Some((format!("{day} {month} {y}"), time))
}

/// Značka GEDCOM pro druh události osoby nebo rodiny.
pub(super) fn event_tag(kind: &str) -> (&'static str, Option<&str>) {
    let tag = match kind {
        "birth" => "BIRT",
        "baptism" => "CHR",
        "death" => "DEAT",
        "burial" => "BURI",
        "residence" => "RESI",
        "occupation" => "OCCU",
        "education" => "EDUC",
        "marriage" => "MARR",
        "divorce" => "DIV",
        "cremation" => "CREM",
        "adoption" => "ADOP",
        "bar_mitzvah" => "BARM",
        "bat_mitzvah" => "BASM",
        "blessing" => "BLES",
        "adult_christening" => "CHRA",
        "confirmation" => "CONF",
        "first_communion" => "FCOM",
        "ordination" => "ORDN",
        "naturalization" => "NATU",
        "emigration" => "EMIG",
        "immigration" => "IMMI",
        "census" => "CENS",
        "probate" => "PROB",
        "will" => "WILL",
        "graduation" => "GRAD",
        "retirement" => "RETI",
        "engagement" => "ENGA",
        "marriage_banns" => "MARB",
        "marriage_contract" => "MARC",
        "marriage_license" => "MARL",
        "marriage_settlement" => "MARS",
        "annulment" => "ANUL",
        "divorce_filed" => "DIVF",
        "event" => "EVEN",
        other => return ("EVEN", Some(other)),
    };
    (tag, None)
}

fn media_form(ext: &str, v7: bool) -> String {
    let e = ext.to_lowercase();
    if !v7 {
        return if e == "jpeg" { "jpg".into() } else { e };
    }
    match e.as_str() {
        "jpg" | "jpeg" => "image/jpeg".into(),
        "png" => "image/png".into(),
        "gif" => "image/gif".into(),
        "bmp" => "image/bmp".into(),
        "tif" | "tiff" => "image/tiff".into(),
        "webp" => "image/webp".into(),
        "pdf" => "application/pdf".into(),
        "txt" => "text/plain".into(),
        "htm" | "html" => "text/html".into(),
        _ => "application/octet-stream".into(),
    }
}

/// Bezpečný název souboru z titulku.
fn file_name(title: &str) -> String {
    let s: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let s = s.trim_matches('_');
    s.chars().take(40).collect()
}

/// Osoba: id, pohlaví, žije, zamčená, identifikátor, portrét, vložena, změněna.
type PersonRow = (
    i64,
    String,
    bool,
    bool,
    Option<String>,
    Option<i64>,
    Option<String>,
    Option<String>,
);

struct MediaRow {
    kind: String,
    title: String,
    year: String,
    comment: String,
    file_type: String,
    linked_path: Option<String>,
    has_data: bool,
}

impl Store {
    /// Vytvoří GEDCOM z celého rodokmenu, nebo jen z osob vybraných podle skupin.
    pub fn export_gedcom(&self, opts: &GedcomExportOptions) -> Result<GedcomExport, StoreError> {
        if opts.selection == Selection::default() {
            return self.export_gedcom_with_paths(opts, &HashMap::new());
        }
        self.selected_part(&opts.selection)?
            .export_gedcom_with_paths(opts, &HashMap::new())
    }

    /// Kopie rodokmenu jen s vybranými osobami. Soubor je pro někoho dalšího, proto v něm nejsou
    /// ani soubory a knihy, které se k žádné z nich nevztahují. Čísla osob, událostí a pramenů
    /// zůstávají, takže se soubor pozná při spojení s původním rodokmenem.
    fn selected_part(&self, selection: &Selection) -> Result<Store, StoreError> {
        let part = self.extract(&selection.people(self)?)?;
        part.conn.execute_batch(
            "DELETE FROM source WHERE id NOT IN (SELECT source_id FROM citation)
                 AND id NOT IN (SELECT source_id FROM source_search);
             DELETE FROM media WHERE id NOT IN (SELECT media_id FROM media_link)
                 AND id NOT IN (SELECT portrait_media_id FROM person WHERE portrait_media_id IS NOT NULL)
                 AND id NOT IN (SELECT media_id FROM citation_image)
                 AND id NOT IN (SELECT media_id FROM citation WHERE media_id IS NOT NULL);",
        )?;
        Ok(part)
    }

    /// Jako [`Store::export_gedcom`], ale vždy s celým rodokmenem a média z `paths` (id → relativní cesta) se jen
    /// odkážou na zadanou cestu; soubory na ni zapíše volající (záloha do složky).
    pub fn export_gedcom_with_paths(
        &self,
        opts: &GedcomExportOptions,
        paths: &HashMap<i64, String>,
    ) -> Result<GedcomExport, StoreError> {
        let v7 = opts.version == GedcomVersion::V70;
        let mut out = Out {
            v7,
            text: String::new(),
        };
        let conn = &self.conn;
        let place_details = crate::places::gedcom::load(conn)?;
        let meta = |k: &str| self.meta(k).map(|v| v.unwrap_or_default());

        // Hlavička
        out.raw(0, "HEAD", "");
        out.raw(1, "GEDC", "");
        out.raw(2, "VERS", if v7 { "7.0" } else { "5.5.1" });
        if !v7 {
            out.raw(2, "FORM", "LINEAGE-LINKED");
            out.raw(1, "CHAR", "UTF-8");
        } else {
            out.raw(1, "SCHMA", "");
            for tag in [
                "_PRIM",
                "_YEAR",
                "_URL",
                "_UNVERIFIED",
                "_UNSORTED",
                "_DOCUMENT",
                "_VOLUME",
                "_GROUP",
                "_TREE",
                "_SEARCH",
                "_EXTENT",
                "_RESULT",
            ] {
                out.raw(
                    2,
                    "TAG",
                    &format!("{tag} https://atavia.nethar.cz/gedcom/{tag}"),
                );
            }
        }
        out.raw(1, "SOUR", "ATAVIA");
        out.raw(2, "NAME", "Atavia");
        out.raw(2, "VERS", crate::VERSION);
        out.line(2, "CORP", "Martin \"Nethar\" Doležal");
        let (today, _) = gedcom_time(&crate::edit::now_iso()).unwrap_or_default();
        out.raw(1, "DATE", &today);
        // z kterého rodokmenu soubor je: podle něj spojení ví, že ID osob patří jemu
        if let Some(tree) = uid::tree_text(conn)? {
            out.raw(1, "_TREE", &tree);
        }
        let author = meta("author")?;
        if !v7 || !author.trim().is_empty() {
            out.raw(1, "SUBM", "@U1@");
        }
        if v7 {
            out.raw(1, "LANG", "cs");
        }
        let note = [meta("name")?, meta("note")?]
            .into_iter()
            .filter(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        if !note.is_empty() {
            out.line(1, "NOTE", &note);
        }

        let custom_labels: Vec<String> = self
            .custom_labels()?
            .into_iter()
            .enumerate()
            .map(|(i, l)| {
                if l.trim().is_empty() {
                    tr!("attr.custom", n = i + 1)
                } else {
                    l
                }
            })
            .collect();

        // Média: která se dají exportovat a pod jakou cestou
        let mut media: BTreeMap<i64, MediaRow> = BTreeMap::new();
        {
            let mut stmt = conn.prepare(
                "SELECT id, kind, title, year, comment, file_type, linked_path, data IS NOT NULL FROM media",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    MediaRow {
                        kind: r.get(1)?,
                        title: r.get(2)?,
                        year: r.get(3)?,
                        comment: r.get(4)?,
                        file_type: r.get(5)?,
                        linked_path: r.get(6)?,
                        has_data: r.get(7)?,
                    },
                ))
            })?;
            for row in rows {
                let (id, m) = row?;
                let usable = (m.has_data && opts.embedded_media)
                    || (!m.has_data && m.linked_path.is_some() && opts.linked_media);
                if usable {
                    media.insert(id, m);
                }
            }
        }

        // Rodiny osob (pro FAMS/FAMC)
        let mut fams_of: HashMap<i64, Vec<(i64, i64)>> = HashMap::new();
        let mut famc_of: HashMap<i64, Vec<(i64, String)>> = HashMap::new();
        {
            let mut stmt = conn.prepare(
                "SELECT id, partner1, partner2, position1, position2 FROM family ORDER BY id",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<i64>>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            })?;
            for row in rows {
                let (f, p1, p2, o1, o2) = row?;
                if let Some(p) = p1 {
                    fams_of.entry(p).or_default().push((o1, f));
                }
                if let Some(p) = p2 {
                    fams_of.entry(p).or_default().push((o2, f));
                }
            }
            let mut stmt = conn.prepare(
                "SELECT person_id, family_id, relation FROM family_child
                 ORDER BY person_id, relation <> 'birth', family_id",
            )?;
            for row in stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })? {
                let (p, f, rel) = row?;
                famc_of.entry(p).or_default().push((f, rel));
            }
        }

        // Prameny (GEDCOM 7 je chce jako záznamy)
        let mut sources: Vec<String> = Vec::new();
        let mut source_ref = |text: &str| -> String {
            let i = match sources.iter().position(|s| s == text) {
                Some(i) => i,
                None => {
                    sources.push(text.to_string());
                    sources.len() - 1
                }
            };
            format!("@S{}@", i + 1)
        };

        let mut used_media: Vec<i64> = Vec::new();
        let mut export = GedcomExport::default();

        // Neověření rodiče; u skrytých žijících osob se nezapisují
        let partners_of: HashMap<i64, (Option<i64>, Option<i64>)> = conn
            .prepare("SELECT id, partner1, partner2 FROM family")?
            .query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
            .collect::<Result<_, _>>()?;
        let unverified_parents = crate::relation::unverified::all(conn)?;

        // Osoby s neznámým otcem (rozšíření _FATHER_UNKNOWN)
        let father_unknown: std::collections::HashSet<i64> = conn
            .prepare("SELECT id FROM person WHERE father_unknown = 1")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;

        // Osoby
        let people: Vec<PersonRow> = {
            let mut stmt = conn.prepare(
                "SELECT id, sex, living, locked, legacy_id, portrait_media_id, created_at, changed_at FROM person ORDER BY id",
            )?;
            stmt.query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            })?
            .collect::<Result<_, _>>()?
        };
        let private_ids: std::collections::HashSet<i64> = people
            .iter()
            .filter(|p| opts.private_living && p.2)
            .map(|p| p.0)
            .collect();
        let sex_of: HashMap<i64, String> = people.iter().map(|p| (p.0, p.1.clone())).collect();
        let mut names_stmt = conn.prepare(
            "SELECT kind, given, surname, prefix_title, suffix_title FROM person_name WHERE person_id = ?1 ORDER BY position",
        )?;
        let mut events_stmt = conn.prepare(&format!(
            "SELECT e.id, e.kind, e.date_text, e.date_json, coalesce(pl.name, ''), e.description,
                    e.is_primary AND (SELECT count(*) FROM event x WHERE x.person_id = e.person_id AND x.kind = e.kind) > 1,
                    e.unverified, e.verify_note
             FROM event e LEFT JOIN place pl ON pl.id = e.place_id
             WHERE e.person_id = ?1
             ORDER BY {EVENT_ORDER},
                      e.position IS NULL, e.position, e.sort_key IS NULL, e.sort_key, e.id"
        ))?;
        let mut details_stmt = conn.prepare(
            "SELECT kind, value, person_id FROM event_detail WHERE event_id = ?1 ORDER BY id",
        )?;
        let mut attrs_stmt = conn.prepare(
            "SELECT kind, value FROM person_attribute WHERE person_id = ?1 ORDER BY kind, position",
        )?;
        let mut notes_stmt =
            conn.prepare("SELECT kind, text FROM note WHERE person_id = ?1 ORDER BY id")?;
        let titles: HashMap<i64, String> = conn
            .prepare("SELECT id, title FROM source")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let mut links_stmt =
            conn.prepare("SELECT media_id FROM media_link WHERE person_id = ?1 ORDER BY position")?;

        let mut groups_stmt = conn.prepare(
            "SELECT g.name FROM group_member m JOIN person_group g ON g.id = m.group_id
             WHERE m.person_id = ?1 AND trim(g.name) <> '' ORDER BY g.id",
        )?;
        let tree = uid::tree_number(conn)?;

        type Ev = (
            i64,
            String,
            String,
            Option<String>,
            String,
            String,
            bool,
            bool,
            String,
        );
        let write_event = |out: &mut Out,
                           details_stmt: &mut rusqlite::Statement<'_>,
                           source_ref: &mut dyn FnMut(&str) -> String,
                           ev: &Ev,
                           first_of_kind: bool|
         -> Result<(), StoreError> {
            let (
                id,
                kind,
                date_text,
                date_json,
                place,
                desc,
                marked_primary,
                unverified,
                verify_note,
            ) = ev;
            let (tag, custom) = event_tag(kind);
            let details: Vec<(String, String, Option<i64>)> = details_stmt
                .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<Result<_, _>>()?;
            let citations = crate::sources::read_citations(conn, "event_id", *id)?;
            let desc = desc.trim();
            let has_date = date_json.is_some() || !date_text.trim().is_empty();
            let value_in_line = matches!(tag, "OCCU" | "EDUC");
            let empty = !has_date
                && place.is_empty()
                && details.is_empty()
                && citations.is_empty()
                && (desc.is_empty() || value_in_line);
            match tag {
                "OCCU" | "EDUC" => {
                    let first = desc.lines().next().unwrap_or("");
                    out.line(1, tag, first);
                }
                // prázdná událost se zapíše bez „Y“, aby po načtení zůstala (Y = jen „nastala“)
                _ if empty && desc.is_empty() && tag != "EVEN" => out.raw(1, tag, ""),
                _ => out.raw(1, tag, ""),
            }
            if tag == "EVEN" {
                let ty = match custom {
                    Some(c) => c.to_string(),
                    None => desc
                        .lines()
                        .next()
                        .map(str::to_string)
                        .unwrap_or_else(|| tr!("gedcom.event")),
                };
                let ty = if ty.is_empty() {
                    tr!("gedcom.event")
                } else {
                    ty
                };
                out.line(2, "TYPE", &ty);
            }
            // číslo události, kterých může být víc: podle něj ji opraví soubor se změnami; titíž
            // partneři mohli mít svateb víc
            if let Some(tree) = tree
                && (matches!(kind.as_str(), "marriage" | "divorce")
                    || !crate::media::merge::SINGLE_EVENTS.contains(&kind.as_str()))
            {
                out.uid(2, &uid::uid_text(tree, UidKind::Event, *id));
            }
            // hlavní položka druhu, který má víc záznamů (např. hlavní bydliště)
            // GEDCOM 5.5.1 pro ni značku nemá a za hlavní bere první záznam; pořadí určuje uživatel,
            // proto se nemění a hlavní položka, která první není, se označí poznámkou
            if *marked_primary && out.v7 {
                out.raw(2, "_PRIM", "Y");
            } else if *marked_primary && !first_of_kind {
                out.line(2, "NOTE", super::notes::primary_note(kind));
            }
            // údaj čeká na ověření v prameni
            if *unverified {
                out.raw(2, "_UNVERIFIED", "Y");
                // co ověřit: běžná poznámka, kterou přečte každý program; značka pod ní
                // říká, že při načtení nepatří do popisu
                if !verify_note.is_empty() && !opts.without_research {
                    let note = tr!("gedcom.verify_note", text = verify_note);
                    out.line(2, "NOTE", &note);
                    out.raw(3, "_UNVERIFIED", "Y");
                }
            }
            out.date(2, date_json.as_deref(), date_text);
            if !place.is_empty() {
                out.line(2, "PLAC", place);
                if let Some(d) = place_details.get(place.as_str()) {
                    out.place_details(3, d);
                }
            }
            let rest: String = match tag {
                "OCCU" | "EDUC" => desc.lines().skip(1).collect::<Vec<_>>().join("\n"),
                "EVEN" if custom.is_none() => desc.lines().skip(1).collect::<Vec<_>>().join("\n"),
                _ => desc.to_string(),
            };
            // role navíc jako poznámka, vlastní značky jiné programy přeskočí
            if !out.v7
                && let Some(note) = super::notes::roles_note(
                    kind,
                    details
                        .iter()
                        .map(|(k, v, p)| (k.as_str(), v.as_str(), p.is_some())),
                )
            {
                out.line(2, "NOTE", &note);
            }
            let mut witnesses: Vec<(String, bool)> = Vec::new();
            for (k, v, person) in &details {
                // osoba z rodokmenu v roli: odkaz na její záznam
                if let Some(p) = person {
                    let role = match k.as_str() {
                        "godparent" => Some(("GODP", "godparent")),
                        "officiant" => Some(("OFFICIATOR", "officiant")),
                        "witness" | "witnesses" => Some(("WITN", "witness")),
                        "midwife" => Some(("OTHER:midwife", "midwife")),
                        "last_rites" => Some(("OTHER:last rites", "last rites")),
                        _ => None,
                    };
                    if let Some((role7, rela)) = role {
                        out.raw(2, "ASSO", &format!("@I{p}@"));
                        if out.v7 {
                            out.line(3, "PHRASE", v);
                            out.role(3, role7);
                        } else {
                            out.line(3, "RELA", rela);
                            // jméno tak, jak je zapsané v matrice (může se lišit od záznamu osoby)
                            out.line(3, "_PHRASE", v);
                        }
                        continue;
                    }
                }
                match k.as_str() {
                    "cause" => out.line(2, "CAUS", v),
                    "godparent" => out.assoc(2, v, "GODP", "_GODP"),
                    "officiant" => out.assoc(2, v, "OFFICIATOR", "_OFFI"),
                    "midwife" => out.assoc(2, v, "OTHER:midwife", "_MIDW"),
                    "last_rites" => out.assoc(2, v, "OTHER:last rites", "_LRIT"),
                    "witnesses" | "witness" => {
                        witnesses.push((v.clone(), super::notes::is_joint(k, v)));
                    }
                    "source" => {
                        if out.v7 {
                            let r = source_ref(v);
                            out.raw(2, "SOUR", &r);
                        } else {
                            out.line(2, "SOUR", v);
                        }
                    }
                    other => out.line(2, "NOTE", &format!("{other}: {v}")),
                }
            }
            for (w, joint) in witnesses {
                out.assoc(2, &w, "WITN", "_WITN");
                if joint {
                    out.raw(3, super::notes::JOINT, "Y");
                }
            }
            for c in &citations {
                write_citation(
                    out,
                    conn,
                    2,
                    c,
                    &|m| media.contains_key(&m),
                    Some((tag, *unverified)),
                    tree,
                )?;
            }
            if !rest.trim().is_empty() {
                out.line(2, "NOTE", rest.trim());
            }
            Ok(())
        };

        for (id, sex, living, locked, legacy_id, portrait, created, changed) in &people {
            let private = opts.private_living && *living;
            out.raw(0, &format!("@I{id}@"), "INDI");
            if *locked {
                out.raw(1, "RESN", if v7 { "LOCKED" } else { "locked" });
            }
            if private && v7 {
                out.raw(1, "RESN", "PRIVACY");
            }
            let names: Vec<(String, String, String, String, String)> = names_stmt
                .query_map([id], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
                })?
                .collect::<Result<_, _>>()?;
            let has_birth = names.iter().any(|n| n.0 == "birth");
            let nicks: Vec<&str> = names
                .iter()
                .filter(|n| n.0 == "nickname" && n.2.is_empty())
                .map(|n| n.1.as_str())
                .collect();
            let primary_given = names
                .iter()
                .find(|n| n.0 == "primary")
                .map(|n| n.1.clone())
                .unwrap_or_default();
            let mut wrote_name = false;
            for (kind, given, surname, prefix, suffix) in &names {
                if kind == "nickname" && surname.is_empty() {
                    continue;
                }
                // rodné příjmení a příjmení po sňatku se ukládají bez jména, GEDCOM chce celé jméno
                let given = if given.is_empty() && (kind == "birth" || kind == "married") {
                    &primary_given
                } else {
                    given
                };
                let value = format!("{given} /{surname}/").trim().to_string();
                out.line(1, "NAME", &value);
                let ty = match (kind.as_str(), has_birth) {
                    ("primary", true) => Some("married"),
                    ("birth", _) => Some("birth"),
                    ("married", _) => Some("married"),
                    ("nickname", _) => Some("aka"),
                    _ => None,
                };
                if let Some(t) = ty {
                    out.raw(
                        2,
                        "TYPE",
                        &if v7 { t.to_uppercase() } else { t.to_string() },
                    );
                }
                if !prefix.is_empty() {
                    out.line(2, "NPFX", prefix);
                }
                if !given.is_empty() {
                    out.line(2, "GIVN", given);
                }
                if !surname.is_empty() {
                    out.line(2, "SURN", surname);
                }
                if !suffix.is_empty() {
                    out.line(2, "NSFX", suffix);
                }
                if kind == "primary" {
                    for n in &nicks {
                        out.line(2, "NICK", n);
                    }
                }
                wrote_name = true;
            }
            if !wrote_name {
                out.raw(1, "NAME", "//");
            }
            out.raw(1, "SEX", if sex == "M" || sex == "F" { sex } else { "U" });
            if !private {
                let events: Vec<Ev> = events_stmt
                    .query_map([id], |r| {
                        Ok((
                            r.get(0)?,
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            r.get(4)?,
                            r.get(5)?,
                            r.get(6)?,
                            r.get(7)?,
                            r.get(8)?,
                        ))
                    })?
                    .collect::<Result<_, _>>()?;
                for (i, ev) in events.iter().enumerate() {
                    let first = events[..i].iter().all(|e| e.1 != ev.1);
                    write_event(&mut out, &mut details_stmt, &mut source_ref, ev, first)?;
                }
                if !living && !events.iter().any(|e| e.1 == "death") {
                    out.raw(1, "DEAT", "Y");
                }
                let attrs: Vec<(String, String)> = attrs_stmt
                    .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<Result<_, _>>()?;
                let mut contacts: Vec<(&str, &str)> = Vec::new();
                for (k, v) in &attrs {
                    match k.as_str() {
                        "religion" => out.line(1, "RELI", v),
                        "nationality" => out.line(1, "NATI", v),
                        "citizenship" => {
                            out.line(1, "FACT", v);
                            out.line(2, "TYPE", crate::i18n::text("attr.citizenship"));
                        }
                        "email" => contacts.push(("EMAIL", v)),
                        "phone" => contacts.push(("PHON", v)),
                        "web" => contacts.push(("WWW", v)),
                        c if c.starts_with("custom") => {
                            let i: usize = c[6..].parse().unwrap_or(1);
                            out.line(1, "FACT", v);
                            out.line(2, "TYPE", &custom_labels[(i.clamp(1, 5)) - 1]);
                        }
                        other => {
                            out.line(1, "FACT", v);
                            out.line(2, "TYPE", other);
                        }
                    }
                }
                if !contacts.is_empty() {
                    out.raw(1, "RESI", "");
                    for (t, v) in contacts {
                        out.line(2, t, v);
                    }
                }
                let notes: Vec<(String, String)> = notes_stmt
                    .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<Result<_, _>>()?;
                for (k, t) in &notes {
                    if k == "registry" {
                        out.line(
                            1,
                            "NOTE",
                            &format!("{}\n{t}", super::import::REGISTRY_PREFIX),
                        );
                    } else {
                        out.line(1, "NOTE", t);
                    }
                }
                // „Kde už jsem hledal“: seznam jako poznámka a pro Atavii vlastní značky
                let searches = if opts.without_research {
                    Vec::new()
                } else {
                    crate::sources::searches::read_searches(conn, *id)?
                };
                if !searches.is_empty() {
                    let books: Vec<super::notes::Search<'_>> = searches
                        .iter()
                        .map(|s| {
                            let title = titles.get(&s.source).map_or("", |t| t.trim());
                            (title, s.extent.as_str(), s.state)
                        })
                        .collect();
                    out.line(1, "NOTE", &super::notes::searches_note(&books));
                    for s in &searches {
                        out.raw(1, "_SEARCH", &format!("@SR{}@", s.source));
                        if !s.extent.is_empty() {
                            out.line(2, "_EXTENT", &s.extent);
                        }
                        out.raw(2, "_RESULT", s.state.code());
                    }
                }
                for c in crate::sources::read_citations(conn, "person_id", *id)? {
                    write_citation(
                        &mut out,
                        conn,
                        1,
                        &c,
                        &|m| media.contains_key(&m),
                        None,
                        tree,
                    )?;
                }
                if let Some(p) = portrait
                    && media.contains_key(p)
                {
                    out.raw(1, "OBJE", &format!("@M{p}@"));
                    out.raw(2, "_PRIM", "Y");
                    used_media.push(*p);
                }
                let links: Vec<i64> = links_stmt
                    .query_map([id], |r| r.get(0))?
                    .collect::<Result<_, _>>()?;
                for m in links {
                    if media.contains_key(&m) && Some(m) != *portrait {
                        out.raw(1, "OBJE", &format!("@M{m}@"));
                        used_media.push(m);
                    }
                }
            }
            if let Some(list) = famc_of.get(id) {
                for (f, rel) in list {
                    out.raw(1, "FAMC", &format!("@F{f}@"));
                    let pedi = match (rel.as_str(), v7) {
                        ("adopted", false) => Some("adopted".to_string()),
                        ("foster", false) => Some("foster".to_string()),
                        // 5.5.1 nevlastní rodiče nezná; bez údaje by se z nich stali vlastní
                        ("step", false) => Some("step".to_string()),
                        ("adopted", true) => Some("ADOPTED".to_string()),
                        ("foster", true) => Some("FOSTER".to_string()),
                        ("step", true) => Some("OTHER".to_string()),
                        _ => None,
                    };
                    if let Some(p) = pedi {
                        out.raw(2, "PEDI", &p);
                        if rel == "step" && v7 {
                            out.raw(3, "PHRASE", crate::i18n::text("gedcom.step_phrase"));
                        }
                    }
                    // GEDCOM umí zpochybnit jen vazbu na celou rodinu; kterého rodiče se to
                    // týká, říká vlastní značka (HUSB, WIFE nebo BOTH jako u ADOP)
                    let (p1, p2) = partners_of.get(f).copied().unwrap_or_default();
                    let (h, w) = husband_wife(&p1, &p2, &sex_of);
                    let suspect = |p: &Option<i64>| {
                        p.is_some_and(|p| {
                            unverified_parents.contains(&(*id, p))
                                && !private
                                && !private_ids.contains(&p)
                        })
                    };
                    let which = match (suspect(h), suspect(w)) {
                        (true, true) => "BOTH",
                        (true, false) => "HUSB",
                        (false, true) => "WIFE",
                        (false, false) => continue,
                    };
                    out.raw(2, "STAT", if v7 { "CHALLENGED" } else { "challenged" });
                    out.raw(2, "_UNVERIFIED", which);
                }
            }
            if let Some(list) = fams_of.get_mut(id) {
                list.sort();
                for (_, f) in list.iter() {
                    out.raw(1, "FAMS", &format!("@F{f}@"));
                }
            }
            if !private {
                for g in groups_stmt.query_map([id], |r| r.get::<_, String>(0))? {
                    out.line(1, "_GROUP", g?.trim());
                }
            }
            // ID osoby zobrazené v programu; podle něj se pozná při spojení se souborem GEDCOM
            match legacy_id.as_deref().filter(|s| !s.trim().is_empty()) {
                Some(ident) => out.line(1, "REFN", ident),
                None => out.raw(1, "REFN", &id.to_string()),
            }
            if father_unknown.contains(id) {
                out.raw(1, "_FATHER_UNKNOWN", "Y");
            }
            if let Some((d, t)) = created.as_deref().and_then(gedcom_time) {
                // GEDCOM 5.5.1 datum vložení nezná, ukládá se jako rozšíření _CREA
                out.raw(1, if v7 { "CREA" } else { "_CREA" }, "");
                out.raw(2, "DATE", &d);
                if !t.is_empty() {
                    out.raw(3, "TIME", if v7 { &t } else { t.trim_end_matches('Z') });
                }
            }
            if let Some((d, t)) = changed.as_deref().and_then(gedcom_time) {
                out.raw(1, "CHAN", "");
                out.raw(2, "DATE", &d);
                if !t.is_empty() {
                    out.raw(3, "TIME", if v7 { &t } else { t.trim_end_matches('Z') });
                }
            }
            export.people += 1;
        }

        // Rodiny
        let families: Vec<(i64, String, Option<i64>, Option<i64>)> = {
            let mut stmt =
                conn.prepare("SELECT id, kind, partner1, partner2 FROM family ORDER BY id")?;
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<Result<_, _>>()?
        };
        let mut fam_events = conn.prepare(
            "SELECT e.id, e.kind, e.date_text, e.date_json, coalesce(pl.name, ''), e.description,
                    e.is_primary AND (SELECT count(*) FROM event x WHERE x.family_id = e.family_id AND x.kind = e.kind) > 1,
                    e.unverified, e.verify_note
             FROM event e LEFT JOIN place pl ON pl.id = e.place_id
             WHERE e.family_id = ?1 ORDER BY e.position IS NULL, e.position, e.sort_key IS NULL, e.sort_key, e.id",
        )?;
        let mut children_stmt = conn.prepare(
            "SELECT person_id, relation, other_parent, other_relation FROM family_child
             WHERE family_id = ?1 ORDER BY position, person_id",
        )?;
        for (id, kind, p1, p2) in &families {
            out.raw(0, &format!("@F{id}@"), "FAM");
            let (h, w) = husband_wife(p1, p2, &sex_of);
            if let Some(h) = h {
                out.raw(1, "HUSB", &format!("@I{h}@"));
            }
            if let Some(w) = w {
                out.raw(1, "WIFE", &format!("@I{w}@"));
            }
            for c in children_stmt.query_map([id], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            })? {
                let (c, relation, other, other_relation) = c?;
                out.raw(1, "CHIL", &format!("@I{c}@"));
                // Vztah k otci a k matce zvlášť GEDCOM nezná; tyto značky používá víc programů.
                if let (Some(other), Some(other_relation)) = (other, other_relation)
                    && let (Some(h), Some(w)) = (h, w)
                    && other_relation != relation
                    && (*h == other || *w == other)
                {
                    let to = |p: &i64| {
                        if *p == other {
                            &other_relation
                        } else {
                            &relation
                        }
                    };
                    out.raw(2, "_FREL", to(h));
                    out.raw(2, "_MREL", to(w));
                }
            }
            let private = [p1, p2]
                .iter()
                .any(|p| p.is_some_and(|x| private_ids.contains(&x)));
            let events: Vec<Ev> = fam_events
                .query_map([id], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                    ))
                })?
                .collect::<Result<_, _>>()?;
            let has = |k: &str| events.iter().any(|e| e.1 == k);
            match kind.as_str() {
                "partners" if !has("marriage") => {
                    if v7 {
                        out.raw(1, "NO", "MARR");
                    } else {
                        out.raw(1, "_STAT", "NOT MARRIED");
                    }
                }
                "married" | "divorced" if !has("marriage") || private => out.raw(1, "MARR", "Y"),
                _ => {}
            }
            if kind == "divorced" && (!has("divorce") || private) {
                out.raw(1, "DIV", "Y");
            }
            if !private {
                for (i, ev) in events.iter().enumerate() {
                    let first = events[..i].iter().all(|e| e.1 != ev.1);
                    write_event(&mut out, &mut details_stmt, &mut source_ref, ev, first)?;
                }
            }
            export.families += 1;
        }

        // Média; i soubory nepřipojené k žádné osobě, aby se exportem neztratily,
        // a obrázky u citací (záznam OBJE musí existovat, i když osoba exportovaná není)
        {
            let mut stmt = conn.prepare(
                "SELECT id FROM media WHERE id NOT IN (SELECT media_id FROM media_link)
                 AND id NOT IN (SELECT portrait_media_id FROM person WHERE portrait_media_id IS NOT NULL)
                 UNION SELECT media_id FROM citation WHERE media_id IS NOT NULL
                 UNION SELECT media_id FROM citation_image",
            )?;
            for id in stmt.query_map([], |r| r.get::<_, i64>(0))? {
                let id = id?;
                if media.contains_key(&id) {
                    used_media.push(id);
                }
            }
        }
        used_media.sort();
        used_media.dedup();
        let mut data_stmt = conn.prepare("SELECT data FROM media WHERE id = ?1")?;
        let dir = opts.media_dir.trim().trim_end_matches(['/', '\\']);
        // soubory z rodokmenu srovnané do složek Prameny/, Osoby/ a Ostatní/
        // (u ochrany soukromí ne: názvy složek a souborů by prozradily jména žijících)
        let layout = if paths.is_empty() && opts.embedded_media && !opts.private_living {
            let exported: std::collections::HashSet<i64> = used_media.iter().copied().collect();
            self.media_layout(
                dir,
                crate::folder_export::Shared::FirstPerson,
                |id, has_data, _| has_data && exported.contains(&id),
                &[],
            )?
            .primary
        } else {
            HashMap::new()
        };
        for id in used_media {
            let m = &media[&id];
            let path = if let Some(p) = paths.get(&id) {
                p.clone()
            } else if let (true, Some(rel)) = (m.has_data, layout.get(&id)) {
                let data: Option<Vec<u8>> = data_stmt
                    .query_row([id], |r| r.get(0))
                    .optional()?
                    .flatten();
                let Some(data) = data else { continue };
                export.files.push((rel.clone(), data));
                rel.clone()
            } else if m.has_data {
                let data: Option<Vec<u8>> = data_stmt
                    .query_row([id], |r| r.get(0))
                    .optional()?
                    .flatten();
                let Some(data) = data else { continue };
                let ext = match crate::media::paths::safe_ext(&m.file_type) {
                    e if e.is_empty() => "jpg".to_string(),
                    e => e,
                };
                let base = file_name(&m.title);
                let name = if base.is_empty() {
                    format!("{id}.{ext}")
                } else {
                    format!("{id}-{base}.{ext}")
                };
                let rel = if dir.is_empty() {
                    name
                } else {
                    format!("{dir}/{name}")
                };
                export.files.push((rel.clone(), data));
                rel
            } else {
                m.linked_path.clone().unwrap_or_default()
            };
            let ext = if m.file_type.is_empty() {
                path.rsplit_once('.')
                    .map(|(_, e)| e.to_lowercase())
                    .unwrap_or_default()
            } else {
                m.file_type.clone()
            };
            out.raw(0, &format!("@M{id}@"), "OBJE");
            let url = if v7 { to_url(&path) } else { path };
            out.line(1, "FILE", &url);
            out.raw(2, "FORM", &media_form(&ext, v7));
            let medi = match m.kind.as_str() {
                "photo" | "portrait" => "photo",
                "document" => "document",
                _ => "other",
            };
            out.raw(
                3,
                if v7 { "MEDI" } else { "TYPE" },
                &if v7 {
                    medi.to_uppercase()
                } else {
                    medi.to_string()
                },
            );
            if !m.title.trim().is_empty() {
                out.line(2, "TITL", m.title.trim());
            }
            if !m.year.trim().is_empty() {
                out.line(1, "_YEAR", m.year.trim());
            }
            if !m.comment.trim().is_empty() {
                out.line(1, "NOTE", m.comment.trim());
            }
            if let Some(uid) = uid::media_text(conn, id)? {
                out.uid(1, &uid);
            }
        }

        for (i, s) in sources.iter().enumerate() {
            out.raw(0, &format!("@S{}@", i + 1), "SOUR");
            out.line(1, "TITL", s);
        }
        // Prameny rodokmenu a archivy, kde jsou uložené
        let mut repos: Vec<String> = Vec::new();
        let searched: std::collections::HashSet<i64> = if opts.without_research {
            conn.prepare("SELECT DISTINCT source_id FROM source_search")?
                .query_map([], |r| r.get(0))?
                .collect::<Result<_, _>>()?
        } else {
            Default::default()
        };
        for src in self.sources()? {
            if src.citations == 0 && (src.unsorted || searched.contains(&src.id)) {
                continue;
            }
            let d = &src.data;
            out.raw(0, &format!("@SR{}@", src.id), "SOUR");
            out.line(1, "TITL", &d.title);
            if src.unsorted {
                out.raw(1, "_UNSORTED", "Y");
            } else if let Some(tree) = tree {
                out.uid(1, &uid::uid_text(tree, UidKind::Source, src.id));
            }
            if !d.document.is_empty() {
                out.line(1, "_DOCUMENT", &d.document);
            }
            if !d.scope.volume.is_empty() {
                out.line(1, "_VOLUME", &d.scope.volume);
            }
            if !d.author.is_empty() {
                out.line(1, "AUTH", &d.author);
            }
            if !d.repository.is_empty() || !d.call_number.is_empty() {
                let i = match repos.iter().position(|r| *r == d.repository) {
                    Some(i) => i,
                    None => {
                        repos.push(d.repository.clone());
                        repos.len() - 1
                    }
                };
                out.raw(1, "REPO", &format!("@R{}@", i + 1));
                if !d.call_number.is_empty() {
                    out.line(2, "CALN", &d.call_number);
                }
            }
            if !d.url.is_empty() {
                out.line(1, "_URL", &d.url);
            }
            if !d.note.is_empty() {
                out.line(1, "NOTE", &d.note);
            }
            write_source_scope(&mut out, &d.scope);
        }
        for (i, r) in repos.iter().enumerate() {
            out.raw(0, &format!("@R{}@", i + 1), "REPO");
            out.line(1, "NAME", r);
        }
        if !v7 || !author.trim().is_empty() {
            out.raw(0, "@U1@", "SUBM");
            let a = if author.trim().is_empty() {
                "Neuvedeno"
            } else {
                author.trim()
            };
            out.line(1, "NAME", a);
        }
        out.raw(0, "TRLR", "");
        export.text = out.text;
        export.v7 = v7;
        Ok(export)
    }
}

/// Co pramen zaznamenává (`DATA.EVEN` s obdobím a obcí, stejně v GEDCOM 5.5.1 i 7).
/// Každá obec má vlastní `EVEN`, protože `PLAC` je u něj jen jedno.
fn write_source_scope(out: &mut Out, scope: &crate::sources::SourceScope) {
    if !scope.has_records() {
        return;
    }
    let tags: Vec<&str> = scope
        .kinds
        .iter()
        .flat_map(|k| match k.as_str() {
            "birth" => ["BIRT", "CHR"].as_slice(),
            "marriage" => ["MARR"].as_slice(),
            "death" => ["DEAT", "BURI"].as_slice(),
            _ => [].as_slice(),
        })
        .copied()
        .collect();
    let date = match (scope.from, scope.to) {
        (Some(a), Some(b)) => format!("FROM {a} TO {b}"),
        (Some(a), None) => format!("FROM {a}"),
        (None, Some(b)) => format!("TO {b}"),
        (None, None) => String::new(),
    };
    out.raw(1, "DATA", "");
    let places: Vec<Option<&String>> = if scope.places.is_empty() {
        vec![None]
    } else {
        scope.places.iter().map(Some).collect()
    };
    for place in places {
        // bez určených druhů obecná událost (`EVEN` je v seznamu druhů GEDCOM 7 i 5.5.1)
        out.raw(
            2,
            "EVEN",
            &if tags.is_empty() {
                "EVEN".to_string()
            } else {
                tags.join(", ")
            },
        );
        if !date.is_empty() {
            out.raw(3, "DATE", &date);
        }
        if let Some(p) = place {
            out.line(3, "PLAC", p);
        }
    }
}
