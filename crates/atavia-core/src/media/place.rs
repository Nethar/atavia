//! Kde jsou fotky a soubory uložené: přesun z rodokmenu do složky na disku, návrat zpět
//! a hledání složky, která se přesunula.
//!
//! Do složky se soubory srovnají po pramenech a osobách jako v záloze do složky, každý jen
//! jednou. Z rodokmenu se odeberou, až když jsou všechny na disku a přečtou se zpět stejné.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf, Prefix};
use std::sync::OnceLock;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use super::paths::{components, file_name};
use super::shrink::MAX_STEP;
use super::{MAX_EMBEDDED_SIZE, extension, read_file};
use crate::card::MediaId;
use crate::folder_export::{Shared, clean_name, inside};
use crate::gedcom::files::has_drive;
use crate::safety::write_bytes_atomic;
use crate::store::{Store, StoreError};

/// Soubory, které si do složek ukládá systém; složka jen s nimi je pro uživatele prázdná.
const SYSTEM_FILES: &[&str] = &[".ds_store", "desktop.ini", "thumbs.db", ".localized"];

/// Přehled pro okno: velikost souboru rodokmenu a kde leží odkazované soubory.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct MediaPlaces {
    /// Velikost rodokmenu a prázdné místo v něm (bajty).
    pub total: u64,
    pub free: u64,
    pub encrypted: bool,
    /// Společná složka odkazovaných souborů, které na disku jsou, a těch, které chybí.
    pub folder: Option<String>,
    pub missing_folder: Option<String>,
}

/// Kolik souborů přijde do které složky.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct FolderCounts {
    pub sources: usize,
    pub people: usize,
    pub shared: usize,
    pub other: usize,
}

/// Jde do složky soubory uložit?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderState {
    /// Neexistuje nebo je prázdná.
    Empty,
    /// Už v ní jsou soubory tohoto rodokmenu z dřívějšího přesunu, další se přidají.
    Ours,
    /// Jsou v ní cizí soubory.
    Used,
}

fn folder_names() -> [String; 4] {
    [
        tr!("folder_export.dir_sources"),
        tr!("folder_export.dir_people"),
        tr!("folder_export.dir_shared"),
        tr!("folder_export.dir_other"),
    ]
    .map(|n| clean_name(&n))
}

/// Odkazovaná média a jejich cesty.
fn linked(conn: &Connection) -> Result<Vec<(MediaId, String)>, StoreError> {
    Ok(conn
        .prepare(
            "SELECT id, linked_path FROM media
             WHERE data IS NULL AND linked_path IS NOT NULL AND linked_path <> '' ORDER BY id",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?)
}

/// Společná složka cest; když v ní jsou složky z přesunu (Osoby, Prameny …), pak ta nad nimi.
fn common_folder<'a>(paths: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut paths = paths.into_iter();
    let first = paths.next()?;
    let parts = components(first);
    let mut same = parts.len().checked_sub(1)?;
    for path in paths {
        let other = components(path);
        let limit = same.min(other.len().saturating_sub(1));
        same = (0..limit).take_while(|&i| parts[i].1 == other[i].1).count();
    }
    let names = folder_names();
    if let Some(at) = parts[..same]
        .iter()
        .rposition(|(_, p)| names.iter().any(|n| n == p))
        .filter(|&at| at > 0)
    {
        same = at;
    }
    let (start, last) = *parts[..same].last()?;
    // samotný disk (`C:`) není složka
    (!last.ends_with(':')).then(|| first[..start + last.len()].to_string())
}

/// Najde pod složkou `base` soubor podle konce jeho dřívější cesty, nejdelší shoda napřed.
/// Musí souhlasit aspoň `min` posledních částí (název souboru a složky nad ním).
fn find_under(
    base: &Path,
    path: &str,
    min: usize,
    dirs: &mut HashMap<String, bool>,
) -> Option<PathBuf> {
    let parts: Vec<&str> = components(path).into_iter().map(|(_, p)| p).collect();
    for start in 0..=parts.len().checked_sub(min)? {
        let rest = &parts[start..];
        // část cesty z Windows (`C:`) ani `..` nesmí vést mimo složku
        if rest
            .iter()
            .any(|p| p.contains(':') || *p == ".." || *p == ".")
        {
            continue;
        }
        if rest.len() > 1
            && !*dirs
                .entry(rest[0].to_string())
                .or_insert_with(|| base.join(rest[0]).is_dir())
        {
            continue;
        }
        let mut found = base.to_path_buf();
        found.extend(rest);
        if found.is_file() {
            return Some(found);
        }
    }
    None
}

/// Disk s písmenem (Windows). Flash disk dostane v každém počítači jiné.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Disk {
    /// S dvojtečkou, např. `E:`.
    letter: String,
    root: PathBuf,
}

impl Disk {
    /// Disk, na kterém cesta leží; `None` mimo Windows a u síťových cest.
    fn of(path: &Path) -> Option<Self> {
        let path = std::path::absolute(path).ok()?;
        let Component::Prefix(prefix) = path.components().next()? else {
            return None;
        };
        let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
            return None;
        };
        let letter = format!("{}:", char::from(letter));
        Some(Self {
            root: PathBuf::from(format!("{letter}\\")),
            letter,
        })
    }

    /// Zbytek cesty za písmenem, když je psaná s jiným písmenem než tento disk.
    fn rest<'a>(&self, path: &'a str) -> Option<Vec<&'a str>> {
        let parts = components(path);
        let ((_, letter), rest) = parts.split_first()?;
        (has_drive(path)
            && letter.len() == 2
            && !letter.eq_ignore_ascii_case(&self.letter)
            && !rest.is_empty()
            && rest.iter().all(|(_, p)| *p != ".." && !p.contains(':')))
        .then(|| rest.iter().map(|(_, p)| *p).collect())
    }

    /// Soubor na stejném místě tohoto disku. `dirs`: které složky v kořenu disku jsou.
    fn find(&self, path: &str, dirs: &mut HashMap<String, bool>) -> Option<PathBuf> {
        let rest = self.rest(path)?;
        if rest.len() > 1
            && !*dirs
                .entry(rest[0].to_string())
                .or_insert_with(|| self.root.join(rest[0]).is_dir())
        {
            return None;
        }
        Some(self.place(&rest)).filter(|p| p.is_file())
    }

    fn place(&self, rest: &[&str]) -> PathBuf {
        let mut path = self.root.clone();
        path.extend(rest);
        path
    }

    /// Soubor nebo složka na stejném místě tohoto disku, když na původním místě není.
    fn instead_of(&self, path: &str) -> Option<PathBuf> {
        let here = self.place(&self.rest(path)?);
        (here.exists() && !Path::new(path).exists()).then_some(here)
    }

    /// Kopie souboru na stejném místě tohoto disku, i když je soubor i na původním místě.
    fn copy_of(&self, path: &str) -> Option<PathBuf> {
        Some(self.place(&self.rest(path)?)).filter(|p| p.is_file())
    }
}

/// Disk, ze kterého běží přenosná verze.
static PROGRAM_DISK: OnceLock<Option<Disk>> = OnceLock::new();

/// Přenosná verze řekne, odkud běží: soubory na jejím disku se najdou i pod jiným písmenem.
pub fn set_portable_root(root: &Path) {
    PROGRAM_DISK.get_or_init(|| Disk::of(root));
}

/// Rodokmen nebo složka zapamatovaná s jiným písmenem, která na svém místě není, ale je na
/// stejném místě disku s přenosnou verzí (`C:\cesta` zkopírovaná na flash disk).
pub fn on_program_disk(path: &str) -> Option<PathBuf> {
    PROGRAM_DISK.get()?.as_ref()?.instead_of(path)
}

/// Kopie rodokmenu na stejném místě disku s přenosnou verzí; původní soubor může být také.
pub fn copy_on_program_disk(path: &str) -> Option<PathBuf> {
    PROGRAM_DISK.get()?.as_ref()?.copy_of(path)
}

/// Odkazované soubory, které na svém místě nejsou, ale leží ve složce vedle rodokmenu, nebo
/// na stejném místě disku s rodokmenem či s přenosnou verzí (disk má jen jiné písmeno).
pub(crate) fn moved_with_tree(
    conn: &Connection,
    tree: &Path,
) -> Result<Vec<(MediaId, String)>, StoreError> {
    let base = std::path::absolute(tree)
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let mut disks: Vec<Disk> = Disk::of(tree).into_iter().collect();
    if let Some(Some(disk)) = PROGRAM_DISK.get()
        && !disks.contains(disk)
    {
        disks.push(disk.clone());
    }
    find_moved(conn, base.as_deref(), &disks)
}

fn find_moved(
    conn: &Connection,
    base: Option<&Path>,
    disks: &[Disk],
) -> Result<Vec<(MediaId, String)>, StoreError> {
    let mut beside = HashMap::new();
    let mut on_disk = vec![HashMap::new(); disks.len()];
    Ok(linked(conn)?
        .into_iter()
        .filter_map(|(id, path)| {
            // Původní místo se ověřuje, až když se soubor najde jinde: dotaz na odpojený
            // síťový disk může trvat i několik sekund.
            let found = base
                .and_then(|base| find_under(base, &path, 2, &mut beside))
                .or_else(|| {
                    disks
                        .iter()
                        .zip(&mut on_disk)
                        .find_map(|(disk, dirs)| disk.find(&path, dirs))
                })?;
            (!Path::new(&path).exists()).then(|| (id, found.to_string_lossy().into_owned()))
        })
        .collect())
}

/// Při otevření opraví cesty k souborům, které se přesunuly spolu s rodokmenem nebo jsou na
/// disku, který dostal jiné písmeno. Na dalším počítači se stejně najdou znovu. Není to krok
/// historie. `stamp`: poznamenat si zápis (viz `outside.rs`).
pub(crate) fn follow_tree(conn: &Connection, tree: &Path, stamp: bool) -> Result<(), StoreError> {
    let moved = moved_with_tree(conn, tree)?;
    if moved.is_empty() {
        return Ok(());
    }
    let tx = conn.unchecked_transaction()?;
    for (id, path) in &moved {
        tx.execute(
            "UPDATE media SET linked_path = ?2 WHERE id = ?1",
            params![id, path],
        )?;
    }
    if stamp {
        crate::outside::stamp(&tx);
    }
    tx.commit()?;
    Ok(())
}

/// Názvy v existující složce bez systémových souborů.
fn entries(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            !SYSTEM_FILES.contains(&name.as_str())
        })
        .map(|e| e.path())
        .collect()
}

/// Relativní cesty všech souborů ve složce (s `/`), aby se žádný nepřepsal.
fn existing_files(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut queue = vec![(dir.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = queue.pop() {
        for path in entries(&dir) {
            let Some(name) = path.file_name() else {
                continue;
            };
            let rel = format!("{prefix}{}", name.to_string_lossy());
            if path.is_dir() {
                queue.push((path, format!("{rel}/")));
            } else {
                out.push(rel);
            }
        }
    }
    out
}

/// Soubory zapsané do složky; dokud se přesun nedokončí, při chybě se zase uklidí.
struct Written {
    dir: PathBuf,
    files: Vec<PathBuf>,
    keep: bool,
}

impl Drop for Written {
    fn drop(&mut self) {
        if self.keep {
            return;
        }
        for file in &self.files {
            std::fs::remove_file(file).ok();
            let mut parent = file.parent();
            while let Some(p) = parent.filter(|p| p.starts_with(&self.dir)) {
                // složku, ve které něco je, systém smazat nedovolí
                if std::fs::remove_dir(p).is_err() || p == self.dir {
                    break;
                }
                parent = p.parent();
            }
        }
    }
}

/// Nová složka pro soubory vedle rodokmenu; je-li obsazená, s číslem.
pub fn suggested_folder(store: &Store, parent: &Path, tree_name: &str) -> PathBuf {
    let name = clean_name(&tr!("media.folder_name", name = tree_name));
    (1..100)
        .map(|n| match n {
            1 => parent.join(&name),
            n => parent.join(format!("{name} {n}")),
        })
        .find(|dir| {
            store
                .media_folder_state(dir)
                .is_ok_and(|s| s != FolderState::Used)
        })
        .unwrap_or_else(|| parent.join(&name))
}

impl Store {
    pub fn media_places(&self) -> Result<MediaPlaces, StoreError> {
        let (found, missing): (Vec<_>, Vec<_>) = linked(&self.conn)?
            .into_iter()
            .map(|(_, path)| path)
            .partition(|path| Path::new(path).exists());
        Ok(MediaPlaces {
            total: self.pages("page_count")?,
            free: self.pages("freelist_count")?,
            encrypted: self.has_password(),
            folder: common_folder(found.iter().map(String::as_str)),
            missing_folder: common_folder(missing.iter().map(String::as_str)),
        })
    }

    pub fn media_folder_state(&self, dir: &Path) -> Result<FolderState, StoreError> {
        // místo složky je tam soubor
        if dir.exists() && !dir.is_dir() {
            return Ok(FolderState::Used);
        }
        if entries(dir).is_empty() {
            return Ok(FolderState::Empty);
        }
        let own = folder_names().map(|n| dir.join(n));
        let ours = linked(&self.conn)?.iter().any(|(_, path)| {
            let path = Path::new(path);
            own.iter().any(|o| path.starts_with(o)) && path.exists()
        });
        Ok(if ours {
            FolderState::Ours
        } else {
            FolderState::Used
        })
    }

    /// Média sloužící jako portrét.
    fn portrait_media(&self) -> Result<std::collections::HashSet<MediaId>, StoreError> {
        Ok(self
            .conn
            .prepare(
                "SELECT portrait_media_id FROM person WHERE portrait_media_id IS NOT NULL
                 UNION SELECT id FROM media WHERE kind = 'portrait'",
            )?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?)
    }

    /// Kam který soubor uložený v rodokmenu přijde (relativní cesta s `/`).
    fn media_out_plan(
        &self,
        keep_portraits: bool,
        reserved: &[String],
    ) -> Result<Vec<(String, MediaId)>, StoreError> {
        let portraits = if keep_portraits {
            self.portrait_media()?
        } else {
            Default::default()
        };
        Ok(self
            .media_layout(
                "",
                Shared::OwnFolder,
                |id, has_data, _| has_data && !portraits.contains(&id),
                reserved,
            )?
            .files)
    }

    pub fn media_out_counts(&self, keep_portraits: bool) -> Result<FolderCounts, StoreError> {
        let [sources, people, shared, _] = folder_names();
        let mut counts = FolderCounts::default();
        for (rel, _) in self.media_out_plan(keep_portraits, &[])? {
            let folder = rel.split('/').next().unwrap_or_default();
            *if folder == sources {
                &mut counts.sources
            } else if folder == people {
                &mut counts.people
            } else if folder == shared {
                &mut counts.shared
            } else {
                &mut counts.other
            } += 1;
        }
        Ok(counts)
    }

    /// Přesune soubory z rodokmenu do složky a nechá na ně odkazy; jeden krok, který jde
    /// vrátit Zpět (soubory ve složce pak zůstanou). Vrátí počet přesunutých; nad
    /// [`MAX_STEP`] zbytek zůstane na další krok. Soubor rodokmenu se zmenší až po
    /// [`Self::compact`].
    pub fn move_media_out(
        &mut self,
        dir: &Path,
        keep_portraits: bool,
    ) -> Result<usize, StoreError> {
        self.ensure_writable()?;
        if self.media_folder_state(dir)? == FolderState::Used {
            return Err(StoreError::Invalid(tr!(
                "media.folder_used",
                path = dir.display()
            )));
        }
        let plan = self.media_out_plan(keep_portraits, &existing_files(dir))?;
        if plan.is_empty() {
            return Ok(0);
        }
        std::fs::create_dir_all(dir)?;
        let dir = std::path::absolute(dir)?;
        let mut written = Written {
            dir: dir.clone(),
            files: Vec::new(),
            keep: false,
        };
        let mut moved: Vec<(MediaId, String)> = Vec::new();
        let mut bytes = 0;
        {
            let mut blob = self.conn.prepare("SELECT data FROM media WHERE id = ?1")?;
            for (rel, id) in plan {
                if bytes >= MAX_STEP {
                    break;
                }
                let data: Option<Vec<u8>> =
                    blob.query_row([id], |r| r.get(0)).optional()?.flatten();
                // cesta po částech, ať má na Windows všude zpětná lomítka
                let rel: PathBuf = rel.split('/').collect();
                let (Some(data), Some(target)) = (data, inside(&dir, &rel.to_string_lossy()))
                else {
                    continue;
                };
                let bad = || {
                    StoreError::Invalid(tr!("media.bad_copy", path = target.display().to_string()))
                };
                if target.exists() {
                    return Err(bad());
                }
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                written.files.push(target.clone());
                write_bytes_atomic(&target, &data)?;
                if std::fs::read(&target)? != data {
                    return Err(bad());
                }
                bytes += data.len() as u64;
                moved.push((id, target.to_string_lossy().into_owned()));
            }
        }
        self.edit(&trn!("history.media_out", moved.len()), |c| {
            for (id, path) in &moved {
                c.execute(
                    "UPDATE media SET data = NULL, linked_path = ?2,
                        file_type = CASE WHEN file_type = '' THEN ?3 ELSE file_type END
                     WHERE id = ?1",
                    params![id, path, extension(path)],
                )?;
            }
            Ok(())
        })?;
        written.keep = true;
        Ok(moved.len())
    }

    /// Uloží do rodokmenu všechny odkazované soubory, které na disku jsou; soubory na disku
    /// zůstanou. Jeden krok historie, nad [`MAX_STEP`] zbytek zůstane na další. Příliš velké
    /// soubory zůstanou odkazem.
    pub fn move_media_in(&mut self) -> Result<usize, StoreError> {
        let mut bytes = 0;
        let mut found = Vec::new();
        for (id, path) in linked(&self.conn)? {
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            if !meta.is_file() || meta.len() > MAX_EMBEDDED_SIZE {
                continue;
            }
            if bytes >= MAX_STEP {
                break;
            }
            bytes += meta.len();
            found.push((id, path));
        }
        if found.is_empty() {
            return Ok(0);
        }
        self.edit(&trn!("history.media_embed_n", found.len()), |c| {
            for (id, path) in &found {
                c.execute(
                    "UPDATE media SET data = ?2, linked_path = NULL,
                        file_type = CASE WHEN file_type = '' THEN ?3 ELSE file_type END
                     WHERE id = ?1",
                    params![id, read_file(path)?, extension(path)],
                )?;
            }
            Ok(found.len())
        })
    }

    /// Najde chybějící soubory ve složce `dir` (podle konce dřívější cesty) a opraví cesty.
    /// Vrátí, kolik jich našla.
    pub fn locate_media(&mut self, dir: &Path) -> Result<usize, StoreError> {
        let mut dirs = HashMap::new();
        let found: Vec<(MediaId, String)> = linked(&self.conn)?
            .into_iter()
            .filter(|(_, path)| !Path::new(path).exists())
            .filter_map(|(id, path)| {
                let file = find_under(dir, &path, 1, &mut dirs)?;
                Some((id, file.to_string_lossy().into_owned()))
            })
            .collect();
        if found.is_empty() {
            return Ok(0);
        }
        self.edit(&trn!("history.media_paths", found.len()), |c| {
            for (id, path) in &found {
                c.execute(
                    "UPDATE media SET linked_path = ?2 WHERE id = ?1",
                    params![id, path],
                )?;
            }
            Ok(found.len())
        })
    }

    /// Názvy odkazovaných souborů, které na disku chybí.
    pub fn missing_media(&self) -> Result<Vec<String>, StoreError> {
        Ok(linked(&self.conn)?
            .into_iter()
            .filter(|(_, path)| !Path::new(path).exists())
            .map(|(_, path)| file_name(&path).to_string())
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_files_on_disk_with_another_letter() {
        let root = std::env::temp_dir().join(format!("atavia-pismeno-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        std::fs::create_dir_all(root.join("Fotky")).unwrap();
        for file in ["Fotky/a.jpg", "b.jpg"] {
            std::fs::write(root.join(file), "x").unwrap();
        }
        let conn = crate::sqlite::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE media (id INTEGER, linked_path TEXT, data BLOB)")
            .unwrap();
        for (id, path) in [
            (1, r"E:\Fotky\a.jpg"),
            (2, "e:/b.jpg"),
            (3, r"E:\Jinde\a.jpg"),
            // jiná složka, i když konec cesty souhlasí
            (4, r"E:\Zaloha\Fotky\a.jpg"),
            (5, r"\\server\Fotky\a.jpg"),
            (6, "/Fotky/a.jpg"),
            (7, r"E:\Fotky\..\b.jpg"),
            // stejné písmeno: soubor je tam, kde má být, nebo opravdu chybí
            (8, r"F:\Fotky\a.jpg"),
        ] {
            conn.execute("INSERT INTO media VALUES (?1, ?2, NULL)", params![id, path])
                .unwrap();
        }
        let disk = Disk {
            letter: "F:".into(),
            root: root.clone(),
        };
        let path = |p: &str| root.join(p).to_string_lossy().into_owned();
        assert_eq!(
            find_moved(&conn, None, std::slice::from_ref(&disk)).unwrap(),
            [
                (1, path(&format!("Fotky{}a.jpg", std::path::MAIN_SEPARATOR))),
                (2, path("b.jpg"))
            ]
        );
        assert!(find_moved(&conn, None, &[]).unwrap().is_empty());
        // zapamatovaný rodokmen i složka
        assert_eq!(disk.instead_of(r"C:\b.jpg"), Some(root.join("b.jpg")));
        assert_eq!(disk.instead_of(r"C:\Fotky"), Some(root.join("Fotky")));
        assert_eq!(disk.instead_of(r"C:\Jinde\b.jpg"), None);
        assert_eq!(disk.instead_of("C:\\"), None);
        assert_eq!(disk.copy_of(r"C:\b.jpg"), Some(root.join("b.jpg")));
        assert_eq!(disk.copy_of(r"C:\Fotky"), None);
        assert_eq!(disk.copy_of(r"F:\b.jpg"), None);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn network_and_relative_places_have_no_letter() {
        assert_eq!(Disk::of(Path::new(r"\\server\fotky\strom.atavia")), None);
        #[cfg(not(windows))]
        assert_eq!(Disk::of(Path::new("strom.atavia")), None);
    }

    /// Skutečné písmeno disku: odkaz vede na nepřipojený disk Q:, soubor je na stejném místě
    /// disku s rodokmenem, ale ne ve složce vedle něj.
    #[cfg(windows)]
    #[test]
    fn opening_finds_files_after_letter_changes() {
        use crate::media::NewMedia;
        let root = std::env::temp_dir().join(format!("atavia-disk-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        for dir in ["Fotky", "Rodokmeny"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        let photo = root.join("Fotky").join("a.jpg");
        std::fs::write(&photo, "x").unwrap();
        let photo = photo.to_string_lossy().into_owned();
        let tree = root.join("Rodokmeny").join("strom.atavia");
        let mut s = Store::open(&tree).unwrap();
        let new = NewMedia {
            path: photo.clone(),
            link: true,
            ..Default::default()
        };
        s.add_media(None, &[new]).unwrap();
        s.conn
            .execute(
                "UPDATE media SET linked_path = ?1",
                [format!("Q:{}", &photo[2..])],
            )
            .unwrap();
        assert_eq!(s.missing_media().unwrap(), ["a.jpg"]);
        drop(s);
        let s = Store::open(&tree).unwrap();
        assert!(s.missing_media().unwrap().is_empty());
        assert_eq!(linked(&s.conn).unwrap()[0].1, photo);
        drop(s);
        std::fs::remove_dir_all(&root).ok();
    }
}
