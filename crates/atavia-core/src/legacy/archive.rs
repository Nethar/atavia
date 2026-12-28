//! Otevření starého souboru a dohledání médií (v archivu nebo v adresáři).

use std::io::{Cursor, Read};
use std::path::Path;

use super::text::decode;
use super::{
    LegacyError, LegacyMediaKind, LegacyTree, MediaFiles, rod, rod_shifted, rod_tags, rodx,
};

/// Normalizuje cestu v archivu: `photos\photo1.jpg` → `photos/photo1.jpg`, malá písmena.
fn norm(path: &str) -> String {
    path.replace('\\', "/")
        .trim_start_matches('/')
        .to_lowercase()
}

fn read_zip(bytes: Vec<u8>, password: Option<&str>) -> Result<(String, MediaFiles), LegacyError> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut xml = None;
    let mut files = MediaFiles::new();
    for i in 0..zip.len() {
        let mut entry = match password {
            Some(pw) => match zip.by_index_decrypt(i, pw.as_bytes()) {
                Ok(e) => e,
                Err(zip::result::ZipError::InvalidPassword) => {
                    return Err(LegacyError::WrongPassword);
                }
                Err(e) => return Err(e.into()),
            },
            None => match zip.by_index(i) {
                Ok(e) => e,
                Err(zip::result::ZipError::UnsupportedArchive(msg)) if msg.contains("Password") => {
                    return Err(LegacyError::PasswordRequired);
                }
                Err(zip::result::ZipError::InvalidPassword) => {
                    return Err(LegacyError::PasswordRequired);
                }
                Err(e) => return Err(e.into()),
            },
        };
        if entry.is_dir() {
            continue;
        }
        let raw_name = match entry.name() {
            Ok(n) => n.into_owned(),
            Err(_) => String::from_utf8_lossy(entry.name_raw()).into_owned(),
        };
        let name = norm(&raw_name);
        let mut data = Vec::with_capacity(entry.size() as usize);
        if let Err(e) = entry.read_to_end(&mut data) {
            return Err(if password.is_some() {
                LegacyError::WrongPassword
            } else {
                LegacyError::Io(e)
            });
        }
        if name.ends_with(".rodx") && xml.is_none() {
            xml = Some(decode(&data));
        } else {
            files.insert(name, data);
        }
    }
    let xml = xml.ok_or_else(|| LegacyError::Xml("archiv neobsahuje project.rodx".into()))?;
    Ok((xml, files))
}

/// Přiřadí médiím a portrétům obsah souborů.
fn attach_media(tree: &mut LegacyTree, heads: &[i64], files: &MediaFiles, names: &MediaNames) {
    for m in &mut tree.media {
        if m.linked_path.is_some() {
            continue;
        }
        let path = match (&m.archive_path, m.kind) {
            (Some(p), _) => norm(p),
            (None, LegacyMediaKind::Photo) => {
                format!("{}/{}{}.jpg", names.photo_dir, names.photo, m.number)
            }
            (None, LegacyMediaKind::Document) => {
                format!("{}/{}{}.jpg", names.document_dir, names.document, m.number)
            }
            (None, LegacyMediaKind::File) => format!(
                "{}/{}{}.{}",
                names.file_dir, names.file, m.number, m.file_type
            ),
        };
        match files.get(&path.to_lowercase()) {
            Some(data) => m.data = Some(data.clone()),
            None => tree
                .warnings
                .push(tr!("legacy.missing_file", path = path, name = m.name)),
        }
    }
    for number in heads {
        let path = format!("{}/{}{}.jpg", names.head_dir, names.head, number);
        let found = files.get(&path).cloned();
        if let Some(p) = tree.people.iter_mut().find(|p| p.number == *number) {
            match found {
                Some(data) => p.head = Some(data),
                None => tree
                    .warnings
                    .push(tr!("legacy.missing_portrait", path = path)),
            }
        }
    }
    // portréty z rozšířeného .rodz (vlastní cesta v archivu, mají přednost)
    for p in &mut tree.people {
        let Some(path) = &p.portrait_path else {
            continue;
        };
        match files.get(&norm(path)) {
            Some(data) => p.head = Some(data.clone()),
            None => tree
                .warnings
                .push(tr!("legacy.missing_portrait", path = path)),
        }
    }
}

struct MediaNames {
    photo_dir: &'static str,
    photo: &'static str,
    document_dir: &'static str,
    document: &'static str,
    file_dir: &'static str,
    file: &'static str,
    head_dir: &'static str,
    head: &'static str,
}

const RODZ_NAMES: MediaNames = MediaNames {
    photo_dir: "photos",
    photo: "photo",
    document_dir: "documents",
    document: "document",
    file_dir: "files",
    file: "file",
    head_dir: "heads",
    head: "head",
};

const ROD_NAMES: MediaNames = MediaNames {
    photo_dir: "foto",
    photo: "foto",
    document_dir: "dokumenty",
    document: "dokument",
    file_dir: "soubory",
    file: "soubor",
    head_dir: "hlavy",
    head: "hlava",
};

/// Načte média uložená vedle souboru `.rod` v adresáři se stejným názvem.
fn read_rod_dir(path: &Path) -> MediaFiles {
    let mut files = MediaFiles::new();
    let dir = path.with_extension("");
    for sub in ["foto", "dokumenty", "soubory", "hlavy"] {
        let Ok(entries) = std::fs::read_dir(dir.join(sub)) else {
            continue;
        };
        for entry in entries.flatten() {
            if let Ok(data) = std::fs::read(entry.path()) {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                files.insert(format!("{sub}/{name}"), data);
            }
        }
    }
    files
}

pub fn open_legacy_file(path: &Path, password: Option<&str>) -> Result<LegacyTree, LegacyError> {
    let bytes = std::fs::read(path)?;
    if bytes.starts_with(b"PK") {
        let (xml, files) = read_zip(bytes, password)?;
        let (mut tree, heads) = rodx::parse(&xml)?;
        tree.format = "rodz";
        attach_media(&mut tree, &heads, &files, &RODZ_NAMES);
        return Ok(tree);
    }
    let bytes = rod_shifted::unshift(&bytes).unwrap_or(bytes);
    let text = decode(&bytes);
    let start = text.trim_start_matches('\u{feff}').trim_start();
    if start.starts_with("<?xml") || start.starts_with("<Ancestry") {
        let (mut tree, heads) = rodx::parse(start)?;
        let files = MediaFiles::new();
        attach_media(&mut tree, &heads, &files, &RODZ_NAMES);
        return Ok(tree);
    }
    if start.starts_with("Ancestry")
        || path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("rod"))
    {
        if let Some(version) = rod_tags::too_old(&text) {
            return Err(LegacyError::TooOld(version));
        }
        if rod_tags::detect(&text) {
            return Ok(rod_tags::parse(&text, &path.with_extension("")));
        }
        let (mut tree, heads) = rod::parse(&text);
        let files = read_rod_dir(path);
        attach_media(&mut tree, &heads, &files, &ROD_NAMES);
        return Ok(tree);
    }
    Err(LegacyError::UnknownFormat)
}
