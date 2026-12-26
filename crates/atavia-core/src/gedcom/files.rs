//! Cesty k souborům médií v GEDCOM (`FILE`): hledání na disku i v balíčku GEDZIP a zápis.
//!
//! GEDCOM 7 píše cestu jako adresu URL: mezera je `%20`, soubor na disku `file:///C:/…`.
//! Starší verze píší obyčejnou cestu. Programy to ale míchají, a tak se vždy zkusí nejdřív
//! přesně to, co je napsané, a teprve potom převedené tvary.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use encoding_rs::{WINDOWS_1250, WINDOWS_1252};
use unicode_normalization::UnicodeNormalization;

use super::parse::{GedFile, Node, decode_cp852};
use crate::media::paths::file_name;

/// Zdroj souborů médií: složka vedle souboru GEDCOM, nebo obsah balíčku GEDZIP.
pub enum MediaSource<'a> {
    None,
    Dir(&'a Path),
    Files(&'a HashMap<String, Vec<u8>>),
}

/// Obsah složky podle názvu bez ohledu na velikost písmen a zápis diakritiky.
type Listing = HashMap<String, Vec<PathBuf>>;

/// Hledání souborů, na které GEDCOM odkazuje.
pub(super) struct MediaFiles<'a> {
    src: MediaSource<'a>,
    /// Soubory balíčku podle názvu (viz [`fold`]).
    packed: HashMap<String, Vec<&'a str>>,
    dirs: RefCell<HashMap<PathBuf, Listing>>,
}

impl<'a> MediaFiles<'a> {
    pub fn new(src: MediaSource<'a>) -> Self {
        let mut packed: HashMap<String, Vec<&'a str>> = HashMap::new();
        if let MediaSource::Files(files) = src {
            for path in files.keys() {
                packed.entry(fold(file_name(path))).or_default().push(path);
            }
        }
        Self {
            src,
            packed,
            dirs: RefCell::default(),
        }
    }

    /// Je rodokmen v balíčku i se soubory?
    pub fn is_packed(&self) -> bool {
        matches!(self.src, MediaSource::Files(_))
    }

    /// Mají se soubory kde hledat?
    pub fn is_available(&self) -> bool {
        !matches!(self.src, MediaSource::None)
    }

    /// Obsah souboru; `paths` jsou zápisy téže cesty od nejdůležitějšího.
    pub fn read(&self, paths: &[&str]) -> Option<Vec<u8>> {
        match &self.src {
            MediaSource::None => None,
            MediaSource::Files(files) => files.get(self.find_packed(files, paths)?).cloned(),
            MediaSource::Dir(dir) => std::fs::read(self.find_on_disk(dir, paths)?).ok(),
        }
    }

    /// Úplná cesta k souboru na disku. Odkaz v rodokmenu uloženém jinde než GEDCOM by jinak
    /// nevedl nikam.
    pub fn locate(&self, paths: &[&str]) -> Option<String> {
        let MediaSource::Dir(dir) = &self.src else {
            return None;
        };
        let found = self.find_on_disk(dir, paths)?;
        found.is_absolute().then(|| {
            let path = found.to_string_lossy();
            // `file:///C:/…` stejně, jak cestu píše Windows
            if has_drive(&path) {
                path.replace('/', "\\")
            } else {
                path.into_owned()
            }
        })
    }

    fn find_packed(&self, files: &'a HashMap<String, Vec<u8>>, paths: &[&str]) -> Option<&'a str> {
        let wanted = variants(paths);
        for w in &wanted {
            let w = parts(w).join("/");
            if let Some((key, _)) = files.get_key_value(&w) {
                return Some(key);
            }
        }
        // jinak podle názvu; z víc stejných ten, který má stejné i složky
        wanted.iter().find_map(|w| {
            let same_end = |path: &str| {
                parts(path)
                    .iter()
                    .rev()
                    .zip(parts(w).iter().rev())
                    .take_while(|(a, b)| fold(a) == fold(b))
                    .count()
            };
            let found = self.packed.get(&fold(file_name(w)))?;
            let best = found.iter().map(|p| same_end(p)).max()?;
            let mut found = found.iter().filter(|p| same_end(p) == best);
            let first = found.next()?;
            // nejde-li poznat, který to je, raději žádný než cizí fotka
            found
                .all(|p| files.get(*p) == files.get(*first))
                .then_some(*first)
        })
    }

    fn find_on_disk(&self, dir: &Path, paths: &[&str]) -> Option<PathBuf> {
        let wanted = variants(paths);
        for w in &wanted {
            let path = Path::new(w);
            if path.is_absolute() && path.is_file() {
                return Some(path.to_path_buf());
            }
            if !is_absolute(w) {
                let path = parts(w).iter().fold(dir.to_path_buf(), |d, p| d.join(p));
                if path.is_file() {
                    return Some(path);
                }
            }
        }
        // soubory přenesené i s GEDCOM jinam: konec cesty, od nejdelšího
        wanted.iter().find_map(|w| {
            let parts = parts(w);
            (0..parts.len()).find_map(|i| self.walk(dir, &parts[i..]))
        })
    }

    /// Soubor `parts` pod složkou `dir`, i když se liší velikostí písmen nebo zápisem diakritiky.
    fn walk(&self, dir: &Path, parts: &[&str]) -> Option<PathBuf> {
        let mut at = dir.to_path_buf();
        for (i, part) in parts.iter().enumerate() {
            if *part == ".." {
                return None;
            }
            let last = i + 1 == parts.len();
            let fits = |p: &Path| if last { p.is_file() } else { p.is_dir() };
            let exact = at.join(part);
            if fits(&exact) {
                at = exact;
                continue;
            }
            let mut dirs = self.dirs.borrow_mut();
            let listing = dirs.entry(at.clone()).or_insert_with(|| list(&at));
            let mut found = listing
                .get(&fold(part))
                .into_iter()
                .flatten()
                .filter(|p| fits(p));
            let (first, other) = (found.next()?.clone(), found.next());
            if other.is_some() {
                return None;
            }
            at = first;
        }
        Some(at)
    }
}

fn list(dir: &Path) -> Listing {
    let mut out = Listing::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        out.entry(fold(&entry.file_name().to_string_lossy()))
            .or_default()
            .push(entry.path());
    }
    out
}

/// Název pro porovnání: bez ohledu na velikost písmen a na to, zda je `č` jeden znak, nebo dva.
fn fold(name: &str) -> String {
    name.nfc().collect::<String>().to_lowercase()
}

/// Části cesty bez označení disku.
fn parts(path: &str) -> Vec<&str> {
    let path = if has_drive(path) { &path[2..] } else { path };
    path.split(['/', '\\'])
        .filter(|p| !p.is_empty() && *p != ".")
        .collect()
}

/// Začíná cesta diskem Windows (`C:`)?
pub(crate) fn has_drive(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 1
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && b.get(2).is_none_or(|c| matches!(c, b'/' | b'\\'))
}

/// Úplná cesta na kterémkoli systému?
fn is_absolute(path: &str) -> bool {
    path.starts_with(['/', '\\']) || has_drive(path)
}

/// Adresa souboru na webu?
pub(crate) fn is_web(path: &str) -> bool {
    let low = path.trim().to_ascii_lowercase();
    ["http://", "https://", "ftp://"]
        .iter()
        .any(|s| low.starts_with(s))
}

/// Zápisy cest k vyzkoušení: jak jsou napsané, potom s převedenými znaky `%20`.
fn variants(paths: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for path in paths {
        let plain = strip_file_url(path.trim()).unwrap_or_else(|| path.trim().to_string());
        let decoded = percent_decode(&plain);
        for p in std::iter::once(plain).chain(decoded) {
            if !p.is_empty() && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// Cesta z adresy `file:`; u jiného zápisu `None`. Znaky `%20` nechává.
pub(crate) fn strip_file_url(url: &str) -> Option<String> {
    let scheme = url.get(..5)?;
    if !scheme.eq_ignore_ascii_case("file:") {
        return None;
    }
    let rest = &url[5..];
    let path = match rest.strip_prefix("//") {
        None => rest.to_string(),
        Some(r) if r.starts_with(['/', '\\']) || has_drive(r) => r.to_string(),
        Some(r) => match r.split_once('/') {
            Some((host, path)) if host.eq_ignore_ascii_case("localhost") => format!("/{path}"),
            // složka v síti `file://server/slozka`
            Some(_) => format!("//{r}"),
            None => r.to_string(),
        },
    };
    // `/C:/Fotky` → `C:/Fotky`
    Some(match path.strip_prefix('/') {
        Some(p) if has_drive(p) => p.to_string(),
        _ => path,
    })
}

/// Převede `%C5%99` na znaky; když v textu nic takového není, `None`.
pub(crate) fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let hex = |i: usize| bytes.get(i).and_then(|b| (*b as char).to_digit(16));
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    let mut found = false;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let (Some(a), Some(b)) = (hex(i + 1), hex(i + 2))
        {
            out.push((a * 16 + b) as u8);
            found = true;
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    found.then(|| {
        String::from_utf8(out).unwrap_or_else(|e| WINDOWS_1250.decode(e.as_bytes()).0.into_owned())
    })
}

/// Cesta k uložení jako odkaz, když se soubor nenašel: čitelná, ne jako adresa URL.
pub(super) fn link_path(path: &str, v7: bool) -> String {
    let path = path.trim();
    if is_web(path) {
        return path.to_string();
    }
    match strip_file_url(path) {
        Some(p) => {
            let p = percent_decode(&p).unwrap_or(p);
            if has_drive(&p) || p.starts_with("//") {
                p.replace('/', "\\")
            } else {
                p
            }
        }
        None if v7 => percent_decode(path).unwrap_or_else(|| path.to_string()),
        None => path.to_string(),
    }
}

/// Cesta jako adresa URL pro `FILE` v GEDCOM 7. Diakritika zůstává čitelná (norma ji dovoluje),
/// převádějí se jen znaky, které v adrese být nesmí.
pub(super) fn to_url(path: &str) -> String {
    let path = path.trim();
    if is_web(path) || strip_file_url(path).is_some() {
        return path.to_string();
    }
    let absolute = is_absolute(path);
    let slashes = if has_drive(path) || path.starts_with('\\') || !absolute {
        path.replace('\\', "/")
    } else {
        path.to_string()
    };
    let mut out = match (absolute, slashes.starts_with('/')) {
        (false, _) => String::new(),
        (true, true) if slashes.starts_with("//") => "file:".to_string(),
        (true, true) => "file://".to_string(),
        (true, false) => "file:///".to_string(),
    };
    for c in slashes.chars() {
        let escape = c.is_ascii_control()
            || " \"#%<>?[\\]^`{|}".contains(c)
            // `a:b.jpg` by vypadalo jako adresa s neznámým začátkem
            || c == ':' && !absolute;
        if escape {
            out.push_str(&format!("%{:02X}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

/// Opraví názvy souborů v balíčku, které nejsou v UTF-8 a kódování neuvádějí. Správné je to,
/// ve kterém název souhlasí s některou cestou v GEDCOM. `odd` jsou názvy v `files` a jejich
/// původní bajty.
pub(super) fn fix_names(
    files: &mut HashMap<String, Vec<u8>>,
    odd: Vec<(String, Vec<u8>)>,
    file: &GedFile,
) {
    if odd.is_empty() {
        return;
    }
    let mut wanted = HashSet::new();
    let mut nodes: Vec<&Node> = file.records.iter().collect();
    while let Some(n) = nodes.pop() {
        if n.tag == "FILE" || n.tag == "_ALTPATH" {
            wanted.extend(variants(&[&n.value]).iter().map(|p| fold(file_name(p))));
        }
        nodes.extend(&n.children);
    }
    for (name, raw) in odd {
        let fixed = [
            decode_cp852(&raw),
            WINDOWS_1250.decode(&raw).0.into_owned(),
            WINDOWS_1252.decode(&raw).0.into_owned(),
        ]
        .into_iter()
        .map(|n| n.replace('\\', "/"))
        .find(|n| wanted.contains(&fold(file_name(n))));
        if let Some(fixed) = fixed
            && !files.contains_key(&fixed)
            && let Some(data) = files.remove(&name)
        {
            files.insert(fixed, data);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_to_paths() {
        for (url, path) in [
            ("file:///G:/A%20B/%C5%99eka.jpg", r"G:\A B\řeka.jpg"),
            ("FILE:///home/jan/a%20b.jpg", "/home/jan/a b.jpg"),
            ("file://localhost/C:/a.jpg", r"C:\a.jpg"),
            ("file://server/fotky/a.jpg", r"\\server\fotky\a.jpg"),
            ("file://C:/a.jpg", r"C:\a.jpg"),
            ("file://a.jpg", "a.jpg"),
            ("file:/home/a.jpg", "/home/a.jpg"),
            ("media/a%20b.jpg", "media/a b.jpg"),
            ("media/100%.jpg", "media/100%.jpg"),
            ("https://x.cz/a%20b.jpg", "https://x.cz/a%20b.jpg"),
        ] {
            assert_eq!(link_path(url, true), path, "{url}");
        }
        assert_eq!(percent_decode("%E8%E1p.jpg").as_deref(), Some("čáp.jpg"));
        // starší verze procenta za kódování nepovažují
        assert_eq!(link_path("a%20b.jpg", false), "a%20b.jpg");
    }

    #[test]
    fn paths_to_urls_and_back() {
        for (path, url) in [
            ("Osoby/Řeka 1.jpg", "Osoby/Řeka%201.jpg"),
            ("a%20b#1.jpg", "a%2520b%231.jpg"),
            (r"C:\Fotky\a b.jpg", "file:///C:/Fotky/a%20b.jpg"),
            (r"\\server\foto\a.jpg", "file://server/foto/a.jpg"),
            ("/home/jan/a?.jpg", "file:///home/jan/a%3F.jpg"),
            ("https://x.cz/a?b=1", "https://x.cz/a?b=1"),
            ("", ""),
        ] {
            assert_eq!(to_url(path), url, "{path}");
            assert_eq!(link_path(url, true), path, "{url}");
        }
    }
}
