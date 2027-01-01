//! Přehled záloh všech rodokmenů a párování po přejmenování nebo přesunu souboru.
//!
//! Složka záloh má z cesty k rodokmenu jen otisk, takže přejmenovaný soubor začne zálohy nové.
//! Patří k sobě podle náhodného čísla rodokmenu v `meta` (viz `gedcom::uid`): záloha ze složky,
//! jejíž původní soubor už neexistuje, se ukáže u souboru se stejným číslem. Dokud původní soubor
//! existuje, jde o dva rodokmeny (kopie, Uložit jako) a zálohy zůstanou zvlášť. Soubory záloh
//! se nikam nepřesouvají, spojuje se jen přehled.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};

use super::{BackupInfo, Backups, TreeBackups, apply_key, is_encrypted, write_bytes_atomic};

/// Soubor ve složce záloh: čí zálohy to jsou.
const PLACE_FILE: &str = "rodokmen.json";

#[derive(Serialize, Deserialize, PartialEq)]
struct Place {
    path: PathBuf,
    /// Číslo rodokmenu; u zaheslovaného se jinak bez hesla nezjistí.
    id: Option<String>,
}

/// Složka záloh jednoho místa na disku.
struct Folder {
    backups: Backups,
    path: Option<PathBuf>,
    id: Option<String>,
    list: Vec<BackupInfo>,
}

impl Folder {
    fn exists(&self) -> bool {
        self.path.as_deref().is_some_and(Path::is_file)
    }

    /// Složka, kde soubor byl, je dostupná; když není, může být jen odpojený disk.
    fn place_reachable(&self) -> bool {
        self.path
            .as_deref()
            .and_then(Path::parent)
            .is_some_and(Path::is_dir)
    }

    /// Jsou to zálohy rodokmenu `now` z doby, než se přejmenoval nebo přesunul?
    fn was(&self, now: &Folder) -> bool {
        let (Some(old), Some(new)) = (&self.path, &now.path) else {
            return false;
        };
        self.backups.dir != now.backups.dir
            && self.id.is_some()
            && self.id == now.id
            && now.exists()
            && (!self.exists() || same_file(old, new))
    }
}

/// Týž soubor pod jinak zapsanou cestou (na Macu a Windows třeba jen jiná velikost písmen).
fn same_file(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

fn read_id(conn: &Connection) -> Option<String> {
    crate::gedcom::uid::tree_text(conn).ok().flatten()
}

/// Číslo rodokmenu v souboru; ze zaheslovaného bez hesla `None`.
fn file_id(path: &Path) -> Option<String> {
    read_id(&crate::sqlite::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?)
}

impl Backups {
    /// Poznamená do složky záloh, který rodokmen v ní je. Číslo se čte z právě pořízené zálohy.
    /// Je to jen pomůcka přehledu, záloha platí i bez ní.
    pub(super) fn remember_tree(&self, tree_path: &Path, backup: &Path, password: Option<&str>) {
        let old = self.place();
        let same_place = old.as_ref().filter(|p| p.path == tree_path);
        let id = match password.filter(|_| is_encrypted(backup)) {
            // odvození klíče je drahé; známé číslo se neověřuje znovu
            Some(_) if same_place.is_some_and(|p| p.id.is_some()) => {
                same_place.and_then(|p| p.id.clone())
            }
            Some(pw) => crate::sqlite::open_with_flags(backup, OpenFlags::SQLITE_OPEN_READ_ONLY)
                .ok()
                .and_then(|conn| {
                    apply_key(&conn, pw).ok()?;
                    read_id(&conn)
                }),
            None => file_id(backup),
        };
        let place = Place {
            path: tree_path.to_path_buf(),
            id,
        };
        if old.as_ref() != Some(&place)
            && let Ok(data) = serde_json::to_vec(&place)
        {
            write_bytes_atomic(&self.dir.join(PLACE_FILE), &data).ok();
        }
    }

    fn place(&self) -> Option<Place> {
        serde_json::from_slice(&std::fs::read(self.dir.join(PLACE_FILE)).ok()?).ok()
    }

    /// Všechny složky záloh a k nim rodokmeny z `known`, které zatím žádnou zálohu nemají.
    fn folders(root: &Path, known: &[PathBuf]) -> Vec<Folder> {
        let places: Vec<(PathBuf, &PathBuf)> = known
            .iter()
            .map(|p| (Backups::new(root, p).dir, p))
            .collect();
        let mut out: Vec<Folder> = std::fs::read_dir(root)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let backups = Backups::from_dir(&e.path())?;
                let list = backups.list();
                if list.is_empty() {
                    return None;
                }
                let place = backups
                    .place()
                    .filter(|p| Backups::new(root, &p.path).dir == backups.dir);
                let path = places
                    .iter()
                    .find(|(dir, _)| *dir == backups.dir)
                    .map(|(_, p)| (*p).clone())
                    .or_else(|| place.as_ref().map(|p| p.path.clone()));
                // starší složky poznámku nemají, číslo je ale i v samotných zálohách
                let id = place
                    .and_then(|p| p.id)
                    .or_else(|| file_id(Path::new(&list[0].path)));
                Some(Folder {
                    backups,
                    path,
                    id,
                    list,
                })
            })
            .collect();
        for (dir, path) in places {
            if path.is_file() && !out.iter().any(|f| f.backups.dir == dir) {
                out.push(Folder {
                    backups: Backups::new(root, path),
                    path: Some(path.clone()),
                    id: file_id(path),
                    list: Vec::new(),
                });
            }
        }
        out
    }

    /// Zálohy všech rodokmenů ve složce záloh programu, od naposledy zálohovaného.
    /// Patří sem i rodokmeny, které už na svém místě nejsou (smazané, přejmenované, přesunuté);
    /// zálohy z doby před přejmenováním jsou u dnešního souboru, když ho program najde.
    /// `known` jsou cesty, které si program pamatuje.
    pub fn all(root: &Path, known: &[PathBuf]) -> Vec<TreeBackups> {
        let folders = Self::folders(root, known);
        let mut out: Vec<TreeBackups> = folders
            .iter()
            // soubor na odpojeném disku může dál existovat, jeho zálohy proto zůstanou i zvlášť
            .filter(|f| {
                let paired = folders.iter().any(|now| f.was(now));
                !paired || !f.place_reachable()
            })
            .map(|f| {
                let mut backups = f.list.clone();
                for old in folders.iter().filter(|old| old.was(f)) {
                    let former =
                        (old.backups.stem != f.backups.stem).then(|| old.backups.stem.clone());
                    backups.extend(old.list.iter().cloned().map(|b| BackupInfo {
                        former: former.clone(),
                        ..b
                    }));
                }
                backups.sort_by(|a, b| b.created.cmp(&a.created));
                TreeBackups {
                    dir: f.backups.dir.to_string_lossy().into_owned(),
                    name: f.backups.stem.clone(),
                    exists: f.exists(),
                    folder: f.place_reachable(),
                    path: f.path.as_ref().map(|p| p.to_string_lossy().into_owned()),
                    backups,
                }
            })
            .filter(|t| !t.backups.is_empty())
            .collect();
        out.sort_by(|a, b| b.backups[0].created.cmp(&a.backups[0].created));
        out
    }

    /// Zálohy rodokmenu `tree_path` z doby, než se přejmenoval nebo přesunul. Hlásí-li se k nim
    /// víc souborů (kopie), nevrátí je: nepatří jen jemu.
    pub fn former(root: &Path, tree_path: &Path) -> Vec<Backups> {
        let folders = Self::folders(root, &[tree_path.to_path_buf()]);
        let dir = Backups::new(root, tree_path).dir;
        let Some(now) = folders.iter().position(|f| f.backups.dir == dir) else {
            return Vec::new();
        };
        let only_his: Vec<bool> = folders
            .iter()
            .map(|f| {
                f.was(&folders[now])
                    && f.place_reachable()
                    && folders.iter().filter(|x| f.was(x)).count() == 1
            })
            .collect();
        folders
            .into_iter()
            .zip(only_his)
            .filter_map(|(f, his)| his.then_some(f.backups))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Name, Sex};
    use crate::store::Store;

    struct Case {
        root: PathBuf,
        trees: PathBuf,
    }

    fn case(name: &str) -> Case {
        let d = std::env::temp_dir().join(format!("atavia-pair-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        let c = Case {
            root: d.join("zalohy"),
            trees: d.join("rodokmeny"),
        };
        std::fs::create_dir_all(&c.root).unwrap();
        std::fs::create_dir_all(&c.trees).unwrap();
        c
    }

    impl Case {
        fn tree(&self, name: &str) -> PathBuf {
            let path = self.trees.join(name);
            let mut s = Store::in_memory().unwrap();
            let name = Name {
                given: "Adam".into(),
                ..Default::default()
            };
            s.add_person(Sex::Male, &[name], true).unwrap();
            s.save_as(&path).unwrap();
            path
        }

        fn backup(&self, path: &Path, password: Option<&str>) {
            Backups::new(&self.root, path)
                .create_from_file(path, password, 10, 30)
                .unwrap();
        }

        /// Název, počet záloh a kolik je jich z doby před přejmenováním.
        fn all(&self, known: &[&PathBuf]) -> Vec<(String, usize, usize)> {
            let known: Vec<PathBuf> = known.iter().map(|p| (*p).clone()).collect();
            let mut out: Vec<_> = Backups::all(&self.root, &known)
                .into_iter()
                .map(|t| {
                    let former = t.backups.iter().filter(|b| b.former.is_some()).count();
                    (t.name, t.backups.len(), former)
                })
                .collect();
            out.sort();
            out
        }
    }

    #[test]
    fn renamed_tree_keeps_its_backups() {
        let c = case("rename");
        let old = c.tree("Rodina.atavia");
        c.backup(&old, None);
        let new = c.trees.join("Novákovi.atavia");
        std::fs::rename(&old, &new).unwrap();
        // ještě bez vlastní zálohy
        assert_eq!(c.all(&[&new]), [("Novákovi".into(), 1, 1)]);
        c.backup(&new, None);
        assert_eq!(c.all(&[]), [("Novákovi".into(), 2, 1)]);
        assert_eq!(Backups::former(&c.root, &new).len(), 1);
        // zpátky pod původní název: zálohy z mezidobí jsou zase u něj
        std::fs::rename(&new, &old).unwrap();
        assert_eq!(c.all(&[]), [("Rodina".into(), 2, 1)]);
    }

    #[test]
    fn copy_and_original_stay_apart() {
        let c = case("copy");
        let old = c.tree("Rodina.atavia");
        c.backup(&old, None);
        let copy = c.trees.join("Kopie.atavia");
        std::fs::copy(&old, &copy).unwrap();
        c.backup(&copy, None);
        let apart = [("Kopie".into(), 1, 0), ("Rodina".into(), 1, 0)];
        assert_eq!(c.all(&[]), apart);
        assert!(Backups::former(&c.root, &copy).is_empty());
        // jiný rodokmen se ke smazanému nepřidá
        std::fs::remove_file(&copy).unwrap();
        std::fs::remove_file(&old).unwrap();
        let other = c.tree("Jiný.atavia");
        c.backup(&other, None);
        assert_eq!(c.all(&[]).len(), 3);
    }

    #[test]
    fn moved_folder_pairs_but_unreachable_place_stays_listed() {
        let c = case("moved");
        let sub = c.trees.join("disk");
        std::fs::create_dir_all(&sub).unwrap();
        let made = c.tree("Rodina.atavia");
        let old = sub.join("Rodina.atavia");
        std::fs::rename(&made, &old).unwrap();
        c.backup(&old, None);
        std::fs::rename(&old, &made).unwrap();
        c.backup(&made, None);
        // jméno je stejné, nic se k záloze nepíše
        assert_eq!(c.all(&[]), [("Rodina".into(), 2, 0)]);
        std::fs::remove_dir_all(&sub).unwrap();
        let listed = [("Rodina".into(), 1, 0), ("Rodina".into(), 2, 0)];
        assert_eq!(c.all(&[]), listed);
        assert!(Backups::former(&c.root, &made).is_empty());
    }

    #[test]
    fn protected_tree_and_older_folder_without_note_pair() {
        let c = case("password");
        let old = c.tree("Rodina.atavia");
        let mut s = Store::open(&old).unwrap();
        s.set_password(Some(&old), Some("tajné")).unwrap();
        drop(s);
        c.backup(&old, Some("tajné"));
        let new = c.trees.join("Nová.atavia");
        std::fs::rename(&old, &new).unwrap();
        c.backup(&new, Some("tajné"));
        assert_eq!(c.all(&[]), [("Nová".into(), 2, 1)]);

        // složka ze starší verze programu: místo zná jen seznam naposledy otevřených
        let c = case("older");
        let old = c.tree("Rodina.atavia");
        c.backup(&old, None);
        std::fs::remove_file(Backups::new(&c.root, &old).dir().join(PLACE_FILE)).unwrap();
        let new = c.trees.join("Nová.atavia");
        std::fs::rename(&old, &new).unwrap();
        c.backup(&new, None);
        assert_eq!(c.all(&[]).len(), 2);
        assert_eq!(c.all(&[&old]), [("Nová".into(), 2, 1)]);
    }
}
