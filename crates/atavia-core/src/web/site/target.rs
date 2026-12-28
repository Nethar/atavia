//! Složka, do které se web ukládá: co v ní zbylo z minulého uložení a co tam patří uživateli.
//!
//! Smazat se smí jen to, co do složky zapsal tento program. Nezaheslovaný web proto nese
//! seznam svých souborů; weby ze starších verzí ho nemají a poznají se podle jmen souborů.
//! Zaheslovaný web žádný seznam nemá (prozradil by počty osob), jeho soubory se poznají samy.

use std::collections::BTreeSet;
use std::fs;
use std::io::{ErrorKind, Read, Result};
use std::path::{Path, PathBuf};

use serde::Serialize;
use sha2::{Digest, Sha256};

use super::folders::{FOLDERS, detail_page, is_number};
use super::{ICON, PAGES, lock};

/// Seznam souborů webu. Na prvním řádku má otisk `assets/data.js`: když web ve složce přepsala
/// starší verze programu, seznam už neplatí.
const MANIFEST: &str = "assets/soubory.txt";
const DATA: &str = "assets/data.js";

/// Co je ve vybrané složce, než se do ní web uloží.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    /// Zeptat se, než se sem něco zapíše: jsou tu cizí soubory.
    pub ask: bool,
    /// Cizí soubory, které mají stejné jméno jako některý soubor webu.
    pub overwrites: Vec<String>,
    /// Nová podsložka, kam se dá web uložit místo toho.
    pub subfolder: PathBuf,
}

/// Složky webu.
fn folders() -> impl Iterator<Item = &'static str> {
    FOLDERS.into_iter().chain(["media", "assets", "data"])
}

/// Může se soubor webu takhle jmenovat? Na Windows a Macu na velikosti písmen nezáleží.
fn is_site_name(path: &str) -> bool {
    let path = path.to_lowercase();
    let Some((folder, name)) = path.split_once('/') else {
        return path
            .strip_suffix(".html")
            .is_some_and(|n| PAGES.contains(&n) || detail_page(&path).is_some());
    };
    match folder {
        "assets" => [
            "style.css",
            "app.js",
            "data.js",
            "soubory.txt",
            "atavia.png",
        ]
        .contains(&name),
        "data" => name.strip_suffix(".js").is_some_and(is_number),
        "media" => {
            let stem = name.split_once('.').map_or("", |(stem, _)| stem);
            let number = ["nahled-", "zapis-"]
                .iter()
                .find_map(|p| stem.strip_prefix(p))
                .unwrap_or(stem);
            is_number(number)
        }
        _ => FOLDERS.contains(&folder) && name.strip_suffix(".html").is_some_and(is_number),
    }
}

/// Soubory ve složce a ve složkách webu v ní (hlouběji web nic nemá).
fn files_in(dir: &Path) -> Result<Vec<String>> {
    let mut found = Vec::new();
    for (folder, prefix) in std::iter::once((dir.to_path_buf(), String::new()))
        .chain(folders().map(|f| (dir.join(f), format!("{f}/"))))
    {
        let entries = match fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                continue;
            }
            Err(e) => return Err(e),
        };
        for entry in entries {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                found.push(format!("{prefix}{}", entry.file_name().to_string_lossy()));
            }
        }
    }
    Ok(found)
}

fn starts_with(path: &Path, limit: u64, test: impl Fn(&str) -> bool) -> bool {
    let mut start = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(limit).read_to_end(&mut start))
        .is_ok_and(|_| test(&String::from_utf8_lossy(&start)))
}

fn fingerprint(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Seznam souborů k uložení k webu; zaheslovaný web ho nemá.
pub(super) fn manifest(paths: &[String], data: Option<&[u8]>) -> Option<(&'static str, String)> {
    let list = [fingerprint(data?), MANIFEST.to_string()]
        .into_iter()
        .chain(paths.iter().cloned())
        .map(|line| line + "\n")
        .collect();
    Some((MANIFEST, list))
}

/// Soubory, které do složky zapsal tento program při minulém uložení.
fn old_files(dir: &Path) -> Result<BTreeSet<String>> {
    let mut old = files_in(dir)?;
    old.retain(|path| is_site_name(path));
    let plain = starts_with(&dir.join(DATA), 64, |s| {
        s.starts_with("window.") && s.contains("={main:")
    });
    let listed: Option<BTreeSet<String>> = if plain {
        let data = fs::read(dir.join(DATA))?;
        fs::read_to_string(dir.join(MANIFEST))
            .ok()
            .and_then(|list| {
                let mut lines = list.lines();
                (lines.next() == Some(fingerprint(&data).as_str()))
                    .then(|| lines.map(str::to_string).collect())
            })
    } else {
        None
    };
    let pack = |path: &str| starts_with(&dir.join(path), 32, |s| s.starts_with(lock::DATA_START));
    let locked = !plain && old.iter().any(|p| p.starts_with("data/") && pack(p));
    old.retain(|path| match (&listed, path.starts_with("data/")) {
        (_, true) => pack(path),
        (Some(list), _) => list.contains(path),
        (None, _) => plain || (locked && [ICON, "index.html"].contains(&path.as_str())),
    });
    Ok(old.into_iter().collect())
}

/// Smaže ze složky soubory minulého uložení, obyčejného i zaheslovaného webu.
pub(super) fn remove_old_export(dir: &Path) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    let old = old_files(dir)?;
    for path in &old {
        fs::remove_file(dir.join(path))?;
    }
    for folder in folders() {
        // jen prázdná složka webu; s cizími soubory uvnitř zůstane
        if old.iter().any(|p| p.starts_with(&format!("{folder}/"))) {
            let _ = fs::remove_dir(dir.join(folder));
        }
    }
    Ok(())
}

/// Podívá se do vybrané složky, jestli v ní uložení webu nemůže něco pokazit.
pub fn survey(dir: &Path) -> Result<Target> {
    let old = old_files(dir)?;
    let mut overwrites = files_in(dir)?;
    overwrites.retain(|path| is_site_name(path) && !old.contains(path));
    overwrites.sort();
    let mut foreign = !overwrites.is_empty();
    // web se do složky ukládá znovu: vlastní soubory vedle něj už si tam uživatel dal vědomě
    if !foreign && old.is_empty() {
        for entry in fs::read_dir(dir)? {
            let name = entry?.file_name().to_string_lossy().to_lowercase();
            let system = name.starts_with('.') || ["thumbs.db", "desktop.ini"].contains(&&*name);
            foreign |= !system;
        }
    }
    let subfolder = (1..)
        .map(|n| match n {
            1 => dir.join("web"),
            n => dir.join(format!("web-{n}")),
        })
        .find(|path| !path.exists())
        .expect("volné jméno se vždy najde");
    Ok(Target {
        ask: foreign,
        overwrites,
        subfolder,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web::site::{Site, SiteFile};

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("atavia-cil-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(dir: &Path, path: &str, text: &str) {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn site(files: &[&str]) -> Site {
        Site {
            files: files
                .iter()
                .map(|path| SiteFile {
                    path: path.to_string(),
                    data: match *path {
                        DATA => format!("window.ATAVIA={{main:1}};//{}", files.len()).into_bytes(),
                        _ => b"x".to_vec(),
                    },
                })
                .collect(),
            people: 0,
            media: 0,
            portraits: 0,
        }
    }

    #[test]
    fn only_own_files_are_removed() {
        let dir = folder("vlastni");
        site(&["index.html", "osoba-1.html", "media/1.jpg", DATA])
            .write_dir(&dir)
            .unwrap();
        // jméno jako od programu, ale program ho nezapsal
        for path in ["media/2.jpg", "osoba/2.html", "media/logo.png"] {
            put(&dir, path, "moje");
        }
        site(&["index.html", DATA]).write_dir(&dir).unwrap();
        let has = |p: &str| dir.join(p).exists();
        assert!(!has("osoba/1.html") && !has("media/1.jpg"));
        assert!(has("media/2.jpg") && has("osoba/2.html") && has("media/logo.png"));
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Web ze starší verze nemá seznam, nebo v něm zůstal seznam z novějšího uložení.
    #[test]
    fn older_export_without_a_valid_list() {
        let dir = folder("starsi");
        for list in [None, Some("jiný otisk\nindex.html\n")] {
            for path in ["osoba-7.html", "media/7.jpg", "media/nahled-7.jpg"] {
                put(&dir, path, "x");
            }
            put(&dir, DATA, "window.ATAVIA={main:7};");
            if let Some(list) = list {
                put(&dir, MANIFEST, list);
            }
            put(&dir, "osoba-babicka.html", "moje");
            assert!(!survey(&dir).unwrap().ask);
            remove_old_export(&dir).unwrap();
            assert_eq!(files_in(&dir).unwrap(), ["osoba-babicka.html"]);
            assert!(!dir.join("media").exists() && !dir.join("assets").exists());
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn asks_about_foreign_files() {
        let dir = folder("cizi");
        assert!(!survey(&dir).unwrap().ask);
        put(&dir, ".DS_Store", "x");
        assert!(!survey(&dir).unwrap().ask);
        put(&dir, "dopis.txt", "x");
        let target = survey(&dir).unwrap();
        assert!(target.ask && target.overwrites.is_empty());
        assert_eq!(target.subfolder, dir.join("web"));

        // cizí web: přepsaly by se i soubory ve složkách
        put(&dir, "index.html", "x");
        put(&dir, "assets/app.js", "x");
        put(&dir, "web/index.html", "x");
        let target = survey(&dir).unwrap();
        assert_eq!(target.overwrites, ["assets/app.js", "index.html"]);
        assert_eq!(target.subfolder, dir.join("web-2"));
        remove_old_export(&dir).unwrap();
        assert!(dir.join("index.html").exists() && dir.join("assets/app.js").exists());

        // vlastní web se přepíše bez ptaní, i když je vedle něj něco cizího
        let web = dir.join("web-2");
        site(&["index.html", DATA]).write_dir(&web).unwrap();
        put(&web, "dopis.txt", "x");
        assert!(!survey(&web).unwrap().ask);
        fs::remove_dir_all(&dir).unwrap();
    }
}
