//! Záloha do složky: celý rodokmen jako obyčejné soubory, které jdou číst i bez Atavie.
//!
//! Do vybrané složky se uloží kopie rodokmenu (`.atavia`), GEDCOM 5.5.1 s odkazy na
//! soubory, tabulky CSV (osoby, citace pramenů, soubory) a všechny fotky a dokumenty:
//! výřezy z matrik po pramenech (`Prameny/<pramen>/<osoba – událost – strana>`), fotky
//! po osobách (`Osoby/<Příjmení Jméno (roky)>/`) a soubory bez osoby zvlášť.
//!
//! Opakovaný export do stejné složky přepíše jen změněné soubory a smaže jen ty, které
//! sám dřív vytvořil (seznam v souboru [`MANIFEST`]); cizí soubory ve složce nechá být.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

use rusqlite::OptionalExtension;
use serde::Serialize;

use crate::card::PersonRef;
use crate::gedcom::{GedcomExportOptions, GedcomVersion};
use crate::media::paths::safe_ext;
use crate::safety::{write_atomic, write_bytes_atomic};
use crate::sources::SourceUse;
use crate::sources::main_event::main_of;
use crate::store::{Store, StoreError};
use crate::web::{Delimiter, Table, TableOptions};

/// Seznam souborů, které export vytvořil (aby příště smazal jen své staré soubory).
pub const MANIFEST: &str = ".atavia-zaloha";

/// Nejdelší název složky nebo souboru (bez přípony), aby cesty prošly i ve Windows.
const MAX_NAME: usize = 90;

/// Výsledek zálohy pro hlášku v okně.
#[derive(Debug, Clone, Default, Serialize)]
pub struct FolderExportReport {
    /// Složka, do které se záloha uložila.
    pub dir: String,
    pub people: usize,
    pub families: usize,
    /// Fotky, dokumenty a výřezy (každá kopie zvlášť).
    pub media_files: usize,
    /// Kolik souborů se zapsalo znovu (ostatní se nezměnily).
    pub written: usize,
    /// Kolik starých souborů zálohy se smazalo (přejmenované osoby, smazané fotky).
    pub removed: usize,
    /// Odkazované soubory, které na disku chybí (v GEDCOM zůstane původní cesta).
    pub missing: Vec<String>,
}

/// Odkud vezme soubor obsah.
enum Content {
    Bytes(Vec<u8>),
    /// Soubor uložený v rodokmenu (čte se až při zápisu, aby nebyl celý v paměti).
    Blob(i64),
    /// Soubor na disku, na který rodokmen odkazuje.
    Linked(PathBuf),
    /// GEDCOM; datum vytvoření v hlavičce samo o sobě není změna.
    Gedcom(Vec<u8>),
    /// Kopie celého rodokmenu.
    Tree,
}

struct MediaRow {
    id: i64,
    kind: String,
    title: String,
    year: String,
    comment: String,
    ext: String,
    linked: Option<String>,
    has_data: bool,
}

/// Složka, kam záloha půjde: zvolená složka, je-li prázdná, nová, nebo už obsahuje
/// dřívější zálohu; jinak podsložka „<rodokmen> – záloha“, aby se nepřepsaly cizí soubory.
pub fn target_dir(chosen: &Path, tree_name: &str) -> PathBuf {
    let reusable =
        has_backup(chosen) || std::fs::read_dir(chosen).map_or(true, |mut d| d.next().is_none());
    if reusable {
        chosen.to_path_buf()
    } else {
        chosen.join(clean_name(&tr!(
            "folder_export.subfolder",
            name = tree_name_or_default(tree_name)
        )))
    }
}

/// Je ve složce dřívější záloha? (Zálohovat bez ptaní jde jen do takové; chybí třeba, když
/// není připojený externí disk.)
pub fn has_backup(dir: &Path) -> bool {
    dir.join(MANIFEST).is_file()
}

fn tree_name_or_default(name: &str) -> String {
    match clean_name(name) {
        n if n == "_" => tr!("folder_export.tree"),
        n => n,
    }
}

/// Název bezpečný pro Windows, macOS i Linux: bez zakázaných znaků, mezer na konci
/// a teček na konci, nejvýš [`MAX_NAME`] znaků.
pub fn clean_name(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let c = if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
            ' '
        } else {
            c
        };
        if c == ' ' && (out.is_empty() || out.ends_with(' ')) {
            continue;
        }
        out.push(c);
    }
    let mut out: String = out.chars().take(MAX_NAME).collect();
    while out.ends_with([' ', '.']) {
        out.pop();
    }
    while out.starts_with('.') {
        out.remove(0);
    }
    let upper = out.to_ascii_uppercase();
    let stem = upper.split('.').next().unwrap_or("");
    let reserved = matches!(stem, "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    if out.is_empty() {
        "_".into()
    } else if reserved {
        format!("_{out}")
    } else {
        out
    }
}

/// První rok v textu data („12.3.1850“ → 1850, „asi 1850“ → 1850).
fn year_of(date: &str) -> Option<String> {
    // „18??“ → „18xx“, otazník v názvu souboru být nesmí
    if let Some(year) = crate::date::unclear::year_text(date) {
        return Some(year.replace('?', "x"));
    }
    date.split(|c: char| !c.is_ascii_digit())
        .find(|d| d.len() == 4 || d.len() == 3)
        .map(str::to_string)
}

/// „Příjmení Jméno“ (u ženy s jiným rodným příjmením „… roz. Rodné“).
fn person_name(r: &PersonRef) -> String {
    let base = match (r.surname.trim(), r.given.trim()) {
        ("", "") => r.name.trim().to_string(),
        (s, "") => s.to_string(),
        ("", g) => g.to_string(),
        (s, g) => format!("{s} {g}"),
    };
    let base = if base.is_empty() {
        tr!("folder_export.no_name", id = r.id)
    } else {
        base
    };
    let born = r.birth_surname.trim();
    if !born.is_empty() && born != r.surname.trim() {
        format!("{base} {}", tr!("folder_export.born", surname = born))
    } else {
        base
    }
}

/// Název složky osoby: „Novák Jan (1850–1920)“.
fn person_folder(r: &PersonRef) -> String {
    let b = r.birth.as_deref().and_then(year_of);
    let d = r.death.as_deref().and_then(year_of);
    let years = match (b, d) {
        (Some(b), Some(d)) => format!(" ({b}–{d})"),
        (Some(b), None) => format!(" ({b}–)"),
        (None, Some(d)) => format!(" (–{d})"),
        (None, None) => String::new(),
    };
    clean_name(&format!("{}{years}", person_name(r)))
}

/// Přidělování jedinečných cest; Windows a macOS nerozlišují velká a malá písmena.
#[derive(Default)]
struct Names {
    used: HashSet<String>,
}

impl Names {
    fn take(&mut self, dir: &str, stem: &str, ext: &str) -> String {
        let stem = clean_name(stem);
        let ext = if ext.is_empty() {
            String::new()
        } else {
            format!(".{ext}")
        };
        let mut n = 1;
        loop {
            let name = if n == 1 {
                format!("{stem}{ext}")
            } else {
                format!("{stem} ({n}){ext}")
            };
            let rel = if dir.is_empty() {
                name
            } else {
                format!("{dir}/{name}")
            };
            if self.used.insert(rel.to_lowercase()) {
                return rel;
            }
            n += 1;
        }
    }
}

/// Rozmístění souborů do složek `Prameny/`, `Osoby/` a `Ostatní/` (záloha i GEDCOM).
pub(crate) struct Layout {
    /// Relativní cesta → médium, v pořadí zápisu.
    pub files: Vec<(String, i64)>,
    /// První cesta každého média (odkaz v GEDCOM).
    pub primary: HashMap<i64, String>,
    /// Řádky tabulky citací (pramen, osoby, událost, datum, strana, přepis, soubory).
    cite_rows: Vec<Vec<String>>,
    /// Jména osob u média (tabulka souborů).
    people_of: HashMap<i64, Vec<String>>,
    media: BTreeMap<i64, MediaRow>,
    dirs: [String; 3],
}

/// Kam přijde fotka, kterou má víc osob.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shared {
    /// Kopie do složky každé osoby; i jinak se médium uloží všude, kde se používá.
    Copies,
    /// Každé médium jen jednou, společná fotka k první osobě.
    FirstPerson,
    /// Každé médium jen jednou, společné fotky do vlastní složky.
    OwnFolder,
}

impl Store {
    /// Rozmístí média do složek pod `prefix` (prázdný = kořen). `shared` určuje místo
    /// společných fotek. `include` vybere média, která se
    /// ukládají; ostatní se přeskočí. `reserved` jsou názvy, které už jsou obsazené.
    pub(crate) fn media_layout(
        &self,
        prefix: &str,
        shared: Shared,
        include: impl Fn(i64, bool, Option<&str>) -> bool,
        reserved: &[String],
    ) -> Result<Layout, StoreError> {
        let copies = shared == Shared::Copies;
        let mut names = Names::default();
        for r in reserved {
            names.used.insert(r.to_lowercase());
        }
        let media = self.folder_media()?;
        let ok = |m: &MediaRow| include(m.id, m.has_data, m.linked.as_deref());
        let sub = |key: String| -> String {
            let d = clean_name(&key);
            if prefix.is_empty() {
                d
            } else {
                format!("{prefix}/{d}")
            }
        };
        let sources_dir = sub(tr!("folder_export.dir_sources"));
        let people_dir = sub(tr!("folder_export.dir_people"));
        let other_dir = sub(tr!("folder_export.dir_other"));
        let shared_dir = sub(tr!("folder_export.dir_shared"));
        let mut people_cache: HashMap<i64, Option<PersonRef>> = HashMap::new();
        let mut person = |id: i64| -> Result<Option<PersonRef>, StoreError> {
            if let Some(r) = people_cache.get(&id) {
                return Ok(r.clone());
            }
            let r = self.person_ref(id)?;
            people_cache.insert(id, r.clone());
            Ok(r)
        };
        let mut files: Vec<(String, i64)> = Vec::new();
        let mut primary: HashMap<i64, String> = HashMap::new();

        // Výřezy z matrik a jiné obrázky u citací, po pramenech
        let mut cite_rows: Vec<Vec<String>> = Vec::new();
        for src in self.sources()? {
            let title = match src.data.title.trim() {
                "" => tr!("folder_export.no_title", id = src.id),
                t => t.to_string(),
            };
            let mut folder: Option<String> = None;
            let uses = self.source_uses(src.id)?;
            // zápis u víc údajů: snímky se uloží jen jednou, u jeho hlavní události
            let mut mains: HashMap<i64, i64> = HashMap::new();
            for share in uses.iter().filter_map(|u| u.share) {
                if !mains.contains_key(&share)
                    && let Some(main) = main_of(&self.conn, share)?
                {
                    mains.insert(share, main);
                }
            }
            let again = |u: &SourceUse| {
                u.share
                    .filter(|s| mains.get(s).is_some_and(|&main| main != u.citation))
            };
            let mut order: Vec<usize> = (0..uses.len()).collect();
            order.sort_by_key(|&i| again(&uses[i]).is_some());
            let mut saved: HashMap<i64, Vec<String>> = HashMap::new();
            let mut rows: Vec<Vec<String>> = vec![Vec::new(); uses.len()];
            for at in order {
                let u = &uses[at];
                let mut names_here = Vec::new();
                for p in &u.people {
                    names_here.push(match person(p.id)? {
                        Some(r) => person_name(&r),
                        None => person_name(p),
                    });
                }
                let who = crate::i18n::join_and(names_here);
                let event = u.event_kind.as_deref().map(crate::i18n::event_label);
                let mut stem = who.clone();
                if let Some(ev) = &event {
                    let year = year_of(&u.date)
                        .map(|y| format!(" {y}"))
                        .unwrap_or_default();
                    stem = format!("{stem} – {}{year}", ev.to_lowercase());
                }
                if !u.page.trim().is_empty() {
                    stem = format!("{stem} – {}", u.page.trim());
                }
                let mut paths = Vec::new();
                let n = u.images.len();
                let copy = again(u).and_then(|s| saved.get(&s));
                paths.extend(copy.into_iter().flatten().cloned());
                let images = if copy.is_some() { &[][..] } else { &u.images };
                for (i, img) in images.iter().enumerate() {
                    let Some(m) = media.get(img) else { continue };
                    if !ok(m) || (!copies && primary.contains_key(&m.id)) {
                        if let Some(p) = primary.get(&m.id) {
                            paths.push(p.clone());
                        }
                        continue;
                    }
                    let dir = folder
                        .get_or_insert_with(|| names.take(&sources_dir, &title, ""))
                        .clone();
                    let stem = if n > 1 {
                        format!("{stem} – {}", i + 1)
                    } else {
                        stem.clone()
                    };
                    let rel = names.take(&dir, &stem, &m.ext);
                    files.push((rel.clone(), m.id));
                    primary.entry(m.id).or_insert_with(|| rel.clone());
                    paths.push(rel);
                }
                if let Some(share) = u.share
                    && copy.is_none()
                {
                    saved.insert(share, paths.clone());
                }
                rows[at] = vec![
                    title.clone(),
                    who,
                    event.unwrap_or_default(),
                    u.date.clone(),
                    u.page.trim().to_string(),
                    u.note.trim().to_string(),
                    paths.join(" | "),
                ];
            }
            cite_rows.extend(rows);
        }

        // Fotky a dokumenty po osobách
        let mut folders: HashMap<i64, String> = HashMap::new();
        let mut people_of: HashMap<i64, Vec<String>> = HashMap::new();
        let owners = self.media_owners()?;
        let mut owner_count: HashMap<i64, usize> = HashMap::new();
        for (media_id, _) in &owners {
            *owner_count.entry(*media_id).or_default() += 1;
        }
        for (media_id, person_id) in owners {
            let Some(m) = media.get(&media_id) else {
                continue;
            };
            let Some(r) = person(person_id)? else {
                continue;
            };
            people_of.entry(m.id).or_default().push(person_name(&r));
            if !ok(m) || (!copies && primary.contains_key(&m.id)) {
                continue;
            }
            let folder = if shared == Shared::OwnFolder && owner_count[&media_id] > 1 {
                shared_dir.clone()
            } else {
                folders
                    .entry(person_id)
                    .or_insert_with(|| names.take(&people_dir, &person_folder(&r), ""))
                    .clone()
            };
            let rel = names.take(&folder, &media_stem(m), &m.ext);
            files.push((rel.clone(), m.id));
            primary.entry(m.id).or_insert(rel);
        }

        // Ostatní soubory (bez osoby i bez citace), aby se nic neztratilo
        for m in media.values() {
            if primary.contains_key(&m.id) || !ok(m) {
                continue;
            }
            let rel = names.take(&other_dir, &media_stem(m), &m.ext);
            files.push((rel.clone(), m.id));
            primary.insert(m.id, rel);
        }
        Ok(Layout {
            files,
            primary,
            cite_rows,
            people_of,
            media,
            dirs: [people_dir, sources_dir, other_dir],
        })
    }

    /// Uloží celý rodokmen do složky `dir` (vytvoří ji). `tree_name` je název souboru
    /// rodokmenu bez přípony (pojmenuje kopii a GEDCOM).
    pub fn export_folder(
        &self,
        dir: &Path,
        tree_name: &str,
    ) -> Result<FolderExportReport, StoreError> {
        let tree_name = tree_name_or_default(tree_name);
        let mut report = FolderExportReport {
            dir: dir.to_string_lossy().into_owned(),
            ..Default::default()
        };
        let csv_people = clean_name(&tr!("folder_export.csv_people"));
        let csv_citations = clean_name(&tr!("folder_export.csv_citations"));
        let csv_files = clean_name(&tr!("folder_export.csv_files"));
        let readme = clean_name(&tr!("folder_export.readme_name"));
        // pevné soubory, aby je nepřebralo jméno osoby nebo pramene
        let tree_file = format!("{tree_name}.atavia");
        let ged_file = format!("{tree_name}.ged");
        let people_file = format!("{csv_people}.csv");
        let citations_file = format!("{csv_citations}.csv");
        let files_file = format!("{csv_files}.csv");
        let readme_file = format!("{readme}.txt");
        let reserved = [
            &tree_file,
            &ged_file,
            &people_file,
            &citations_file,
            &files_file,
            &readme_file,
        ]
        .map(|s| s.to_string())
        .to_vec();
        let mut reserved = reserved;
        reserved.push(MANIFEST.to_string());

        // odkazovaný soubor, který na disku chybí, se jen zapíše do hlášky
        let missing = std::cell::RefCell::new(Vec::<String>::new());
        let layout = self.media_layout(
            "",
            Shared::Copies,
            |_, has_data, linked| {
                if has_data {
                    return true;
                }
                let path = linked.unwrap_or("").trim();
                if path.is_empty() {
                    return false;
                }
                let exists = Path::new(path).is_file();
                let mut miss = missing.borrow_mut();
                if !exists && !miss.iter().any(|p| p == path) {
                    miss.push(path.to_string());
                }
                exists
            },
            &reserved,
        )?;
        report.missing = missing.into_inner();
        report.media_files = layout.files.len();

        let gedcom = self.export_gedcom_with_paths(
            &GedcomExportOptions {
                selection: Default::default(),
                version: GedcomVersion::V551,
                embedded_media: true,
                linked_media: true,
                private_living: false,
                without_research: false,
                media_dir: String::new(),
            },
            &layout.primary,
        )?;
        report.people = gedcom.people;
        report.families = gedcom.families;

        let mut plan: Vec<(String, Content)> = vec![
            (tree_file, Content::Tree),
            (ged_file, Content::Gedcom(gedcom.bytes())),
        ];
        for (rel, id) in &layout.files {
            let m = &layout.media[id];
            let content = if m.has_data {
                Content::Blob(*id)
            } else {
                Content::Linked(PathBuf::from(m.linked.as_deref().unwrap_or("").trim()))
            };
            plan.push((rel.clone(), content));
        }

        // Tabulky
        let columns = crate::web::columns(self)?
            .into_iter()
            .map(|c| c.column)
            .collect();
        let people_table = crate::web::build_table(
            self,
            &TableOptions {
                columns,
                header: true,
                ..Default::default()
            },
            None,
        )?;
        plan.push((
            people_file,
            Content::Bytes(people_table.to_csv(Delimiter::Semicolon, true)),
        ));
        let header = |keys: &[&str]| -> Vec<String> {
            keys.iter()
                .map(|k| crate::i18n::text(k).to_string())
                .collect()
        };
        let citations_table = Table {
            header: header(&[
                "folder_export.col_source",
                "folder_export.col_people",
                "folder_export.col_event",
                "folder_export.col_date",
                "folder_export.col_page",
                "folder_export.col_note",
                "folder_export.col_files",
            ]),
            rows: layout.cite_rows.clone(),
        };
        plan.push((
            citations_file,
            Content::Bytes(citations_table.to_csv(Delimiter::Semicolon, true)),
        ));
        let mut file_rows: Vec<Vec<String>> = layout
            .media
            .values()
            .map(|m| {
                vec![
                    layout
                        .primary
                        .get(&m.id)
                        .cloned()
                        .unwrap_or_else(|| m.linked.clone().unwrap_or_default()),
                    m.title.trim().to_string(),
                    m.year.trim().to_string(),
                    kind_label(&m.kind),
                    layout
                        .people_of
                        .get(&m.id)
                        .map(|p| p.join(", "))
                        .unwrap_or_default(),
                    m.comment.trim().to_string(),
                ]
            })
            .collect();
        file_rows.sort();
        let files_table = Table {
            header: header(&[
                "folder_export.col_file",
                "folder_export.col_title",
                "folder_export.col_year",
                "folder_export.col_kind",
                "folder_export.col_people",
                "folder_export.col_note",
            ]),
            rows: file_rows,
        };
        plan.push((
            files_file,
            Content::Bytes(files_table.to_csv(Delimiter::Semicolon, true)),
        ));
        let [people_dir, sources_dir, other_dir] = &layout.dirs;
        let text = tr!(
            "folder_export.readme",
            tree = tree_name,
            people = people_dir,
            sources = sources_dir,
            other = other_dir,
            csv_people = csv_people,
            csv_citations = csv_citations,
            csv_files = csv_files
        );
        plan.push((
            readme_file,
            Content::Bytes(text.replace('\n', "\r\n").into_bytes()),
        ));

        self.write_plan(dir, plan, &mut report)?;
        Ok(report)
    }

    /// Všechna média (id → údaje), seřazená podle id.
    fn folder_media(&self) -> Result<BTreeMap<i64, MediaRow>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, kind, title, year, comment, file_type, linked_path, data IS NOT NULL
             FROM media ORDER BY id",
        )?;
        let rows = stmt.query_map([], |r| {
            let file_type: String = r.get(5)?;
            let linked: Option<String> = r.get(6)?;
            let has_data: bool = r.get(7)?;
            let ext = match safe_ext(&file_type) {
                e if !e.is_empty() => e,
                _ => match linked.as_deref() {
                    Some(p) if !has_data => safe_ext(&crate::media::extension(p)),
                    _ => String::new(),
                },
            };
            let ext = if ext.is_empty() && has_data {
                "jpg".into()
            } else {
                ext
            };
            Ok(MediaRow {
                id: r.get(0)?,
                kind: r.get(1)?,
                title: r.get(2)?,
                year: r.get(3)?,
                comment: r.get(4)?,
                ext,
                linked,
                has_data,
            })
        })?;
        let mut out = BTreeMap::new();
        for m in rows {
            let m = m?;
            out.insert(m.id, m);
        }
        Ok(out)
    }

    /// Dvojice (médium, osoba): přiřazené fotky v pořadí na kartě a portréty.
    fn media_owners(&self) -> Result<Vec<(i64, i64)>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT media_id, person_id FROM (
                 SELECT media_id, person_id, position FROM media_link
                 UNION
                 SELECT portrait_media_id, id, -1 FROM person WHERE portrait_media_id IS NOT NULL
             ) GROUP BY media_id, person_id ORDER BY person_id, min(position), media_id",
        )?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// Zapíše plán do složky: změněné soubory přepíše, stejné nechá, staré soubory
    /// z minulé zálohy smaže a nový seznam uloží do [`MANIFEST`].
    fn write_plan(
        &self,
        dir: &Path,
        files: Vec<(String, Content)>,
        report: &mut FolderExportReport,
    ) -> Result<(), StoreError> {
        std::fs::create_dir_all(dir)?;
        let old: Vec<String> = std::fs::read_to_string(dir.join(MANIFEST))
            .map(|t| {
                t.lines()
                    .filter(|l| !l.is_empty() && !l.starts_with('#'))
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let mut blob = self.conn.prepare("SELECT data FROM media WHERE id = ?1")?;
        let mut done: Vec<String> = Vec::new();
        for (rel, content) in files {
            let Some(target) = inside(dir, &rel) else {
                continue;
            };
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let changed = match content {
                Content::Tree => {
                    // nejdřív mimo zálohu, mezi dočasné soubory: stejná kopie se do zálohy
                    // nezapisuje, ať ji cloudové úložiště nenahrává znovu (zaheslovaná je
                    // pokaždé jinak zašifrovaná, takže se zapíše vždy)
                    let fresh = TempFile::new()?;
                    self.save_as(&fresh.0)?;
                    let changed = !same_file(&fresh.0, &target);
                    if changed {
                        write_atomic(&target, |tmp| {
                            std::fs::copy(&fresh.0, tmp)?;
                            Ok(())
                        })?;
                    }
                    changed
                }
                Content::Bytes(data) => write_if_changed(&target, &data)?,
                Content::Gedcom(data) => {
                    let same = std::fs::read(&target)
                        .is_ok_and(|old| without_date(&old) == without_date(&data));
                    !same && write_if_changed(&target, &data)?
                }
                Content::Blob(id) => {
                    let data: Option<Vec<u8>> =
                        blob.query_row([id], |r| r.get(0)).optional()?.flatten();
                    match data {
                        Some(data) => write_if_changed(&target, &data)?,
                        None => continue,
                    }
                }
                Content::Linked(source) => {
                    if same_file(&source, &target) {
                        false
                    } else {
                        write_atomic(&target, |tmp| {
                            std::fs::copy(&source, tmp)?;
                            Ok(())
                        })?;
                        true
                    }
                }
            };
            if changed {
                report.written += 1;
            }
            done.push(rel);
        }
        // staré soubory zálohy, které už do ní nepatří (přejmenovaná osoba, smazaná fotka)
        let keep: HashSet<String> = done.iter().map(|r| r.to_lowercase()).collect();
        for rel in old {
            if keep.contains(&rel.to_lowercase()) {
                continue;
            }
            let Some(path) = inside(dir, &rel) else {
                continue;
            };
            if path.is_file() && std::fs::remove_file(&path).is_ok() {
                report.removed += 1;
                // prázdné složky po něm (jen uvnitř zálohy)
                let mut parent = path.parent();
                while let Some(p) = parent {
                    if p == dir || std::fs::remove_dir(p).is_err() {
                        break;
                    }
                    parent = p.parent();
                }
            }
        }
        let mut manifest = format!("# {}\n", tr!("folder_export.manifest_note"));
        for rel in &done {
            manifest.push_str(rel);
            manifest.push('\n');
        }
        write_if_changed(&dir.join(MANIFEST), manifest.as_bytes())?;
        Ok(())
    }
}

/// Cesta uvnitř složky zálohy (žádné `..` ani absolutní cesty ze seznamu souborů).
pub(crate) fn inside(dir: &Path, rel: &str) -> Option<PathBuf> {
    let rel = Path::new(rel);
    rel.components()
        .all(|c| matches!(c, Component::Normal(_)))
        .then(|| dir.join(rel))
}

/// Zapíše soubor, jen když se obsah liší (záloha na iCloudu nebo Dropboxu se pak
/// nenahrává celá znovu). Vrací, zda zapsal.
fn write_if_changed(target: &Path, data: &[u8]) -> Result<bool, StoreError> {
    let same = std::fs::metadata(target).is_ok_and(|m| m.len() == data.len() as u64)
        && std::fs::read(target).is_ok_and(|old| old == data);
    if !same {
        write_bytes_atomic(target, data)?;
    }
    Ok(!same)
}

/// GEDCOM před řádkem s datem vytvoření (první `1 DATE`, je v hlavičce) a za ním.
fn without_date(gedcom: &[u8]) -> (&[u8], &[u8]) {
    const DATE: &[u8] = b"\n1 DATE ";
    let Some(start) = gedcom.windows(DATE.len()).position(|w| w == DATE) else {
        return (gedcom, &[]);
    };
    let rest = &gedcom[start + 1..];
    let end = rest.iter().position(|&b| b == b'\n').unwrap_or(rest.len());
    (&gedcom[..start], &rest[end..])
}

/// Mají soubory stejný obsah? Čte po částech, kopie rodokmenu může být velká.
fn same_file(a: &Path, b: &Path) -> bool {
    use std::io::Read;
    let compare = || -> std::io::Result<bool> {
        let (a, b) = (std::fs::File::open(a)?, std::fs::File::open(b)?);
        let mut left = a.metadata()?.len();
        if left != b.metadata()?.len() {
            return Ok(false);
        }
        let (mut a, mut b) = (a, b);
        let (mut x, mut y) = (vec![0; 1 << 20], vec![0; 1 << 20]);
        while left > 0 {
            let n = left.min(1 << 20) as usize;
            a.read_exact(&mut x[..n])?;
            b.read_exact(&mut y[..n])?;
            if x[..n] != y[..n] {
                return Ok(false);
            }
            left -= n as u64;
        }
        Ok(true)
    };
    compare().unwrap_or(false)
}

/// Dočasný soubor ve vlastní složce (jiní uživatelé počítače do ní nevidí), uklidí se sám.
struct TempFile(PathBuf);

impl TempFile {
    fn new() -> std::io::Result<Self> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let name = format!("atavia-zaloha-{}-{nanos}-{n}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&dir)?;
        Ok(Self(dir.join("rodokmen.atavia")))
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// Název souboru média: „1925 Svatba“, bez názvu „Soubor 12“.
fn media_stem(m: &MediaRow) -> String {
    let title = m.title.trim();
    let year = m.year.trim();
    let title = if title.is_empty() {
        tr!("folder_export.no_title", id = m.id)
    } else {
        title.to_string()
    };
    if year.is_empty() || title.contains(year) {
        title
    } else {
        format!("{year} {title}")
    }
}

fn kind_label(kind: &str) -> String {
    match kind {
        "photo" => tr!("folder_export.kind_photo"),
        "portrait" => tr!("folder_export.kind_portrait"),
        "document" => tr!("folder_export.kind_document"),
        _ => tr!("folder_export.kind_file"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe() {
        assert_eq!(clean_name("Novák: Jan / \"Honza\"?"), "Novák Jan Honza");
        assert_eq!(clean_name("  ..skryté.  "), "skryté");
        assert_eq!(clean_name("CON"), "_CON");
        assert_eq!(clean_name("com1.txt"), "_com1.txt");
        assert_eq!(clean_name(""), "_");
        assert_eq!(clean_name(&"a".repeat(200)).chars().count(), MAX_NAME);
    }

    #[test]
    fn years() {
        assert_eq!(year_of("12.3.1850").as_deref(), Some("1850"));
        assert_eq!(year_of("asi 1850").as_deref(), Some("1850"));
        assert_eq!(year_of("3.3.").as_deref(), None);
        assert_eq!(year_of("3.3.189?").as_deref(), Some("189x"));
    }

    #[test]
    fn unique_names_ignore_case() {
        let mut n = Names::default();
        assert_eq!(n.take("Osoby", "Novák Jan", ""), "Osoby/Novák Jan");
        assert_eq!(n.take("Osoby", "novák jan", ""), "Osoby/novák jan (2)");
        assert_eq!(n.take("", "a", "jpg"), "a.jpg");
        assert_eq!(n.take("", "a", "jpg"), "a (2).jpg");
    }
}
