//! Práce s cestami k odkazovaným souborům nezávisle na systému.
//!
//! Cesty v rodokmenu mohou pocházet z Windows (`C:\Fotky\a.jpg`) i z macOS nebo
//! Linuxu (`/Users/…/a.jpg`), proto se dělí podle obou oddělovačů.

use crate::gedcom::files::{has_drive, is_web, percent_decode, strip_file_url};

fn is_sep(c: char) -> bool {
    c == '/' || c == '\\'
}

/// Přípona souboru bezpečná pro název souboru na disku: jen písmena a číslice
/// (z cizího souboru může přijít třeba `../../x`), malými písmeny, nejvýš 10 znaků.
pub fn safe_ext(ext: &str) -> String {
    ext.trim()
        .trim_start_matches('.')
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(10)
        .collect::<String>()
        .to_ascii_lowercase()
}

/// Název souboru (poslední část cesty).
pub fn file_name(path: &str) -> &str {
    path.rsplit(is_sep).next().unwrap_or(path)
}

/// Části cesty s jejich začátkem v původním textu.
pub(super) fn components(path: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, c) in path.char_indices() {
        if is_sep(c) {
            if i > start {
                out.push((start, &path[start..i]));
            }
            start = i + c.len_utf8();
        }
    }
    if start < path.len() {
        out.push((start, &path[start..]));
    }
    out
}

/// Oddělovač, který cesta používá (pro doplnění zbytku cesty ve stejném stylu).
fn separator_of(path: &str) -> Option<char> {
    match (path.contains('/'), path.contains('\\')) {
        (true, false) => Some('/'),
        (false, true) => Some('\\'),
        _ => None,
    }
}

/// Nahradí začátek cesty `from` za `to`, pokud jím cesta začíná (celými částmi).
/// Zbytek cesty dostane oddělovače podle `to`, aby šla převést cesta z Windows na Mac.
pub fn replace_prefix(path: &str, from: &str, to: &str) -> Option<String> {
    let from_trim = from.trim_end_matches(is_sep);
    let base = if from_trim.is_empty() {
        from
    } else {
        from_trim
    };
    let rest = path.strip_prefix(base)?;
    if !(rest.is_empty() || rest.starts_with(is_sep) || base.ends_with(is_sep)) {
        return None;
    }
    let to_trim = to.trim_end_matches(is_sep);
    let rest = match separator_of(to).or(separator_of(path)) {
        Some(sep) => rest.replace(is_sep, &sep.to_string()),
        None => rest.to_string(),
    };
    let rest = rest.trim_start_matches(is_sep);
    if rest.is_empty() {
        return Some(to_trim.to_string());
    }
    let sep = separator_of(to)
        .or(separator_of(path))
        .unwrap_or(std::path::MAIN_SEPARATOR);
    Some(format!("{to_trim}{sep}{rest}"))
}

/// Jaká část cesty se změnila, když se soubor `old` našel jako `new`
/// (např. `D:\Rodokmen` → `/Users/jan/Rodokmen`). Shodný konec cesty se nepočítá.
pub fn changed_prefix(old: &str, new: &str) -> Option<(String, String)> {
    let a = components(old);
    let b = components(new);
    let mut same = 0;
    while same < a.len().min(b.len())
        && a[a.len() - 1 - same].1.to_lowercase() == b[b.len() - 1 - same].1.to_lowercase()
    {
        same += 1;
    }
    // Musí se shodovat aspoň název souboru a něco se musí lišit.
    if same == 0 || same == a.len() && same == b.len() {
        return None;
    }
    let cut = |path: &str, comps: &[(usize, &str)]| -> String {
        if same == comps.len() {
            String::new()
        } else {
            path[..comps[comps.len() - same].0]
                .trim_end_matches(is_sep)
                .to_string()
        }
    };
    let from = cut(old, &a);
    let to = cut(new, &b);
    if from.is_empty() || from == to {
        return None;
    }
    Some((from, to))
}

/// Cesta k porovnání: tentýž soubor dá totéž, ať je zapsaný jako `C:\Fotky\a.jpg`,
/// `C:/Fotky/a.jpg`, nebo `file:///C:/Fotky/a.jpg`. Na Windows nezáleží na velikosti písmen.
pub(crate) fn path_key(path: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let path = path.trim();
    if is_web(path) {
        return path.to_string();
    }
    let path = match strip_file_url(path) {
        Some(p) => percent_decode(&p).unwrap_or(p),
        None => path.to_string(),
    };
    let path: String = path.nfc().collect();
    // na jiných systémech smí být zpětné lomítko v názvu a velikost písmen rozhoduje
    if has_drive(&path) || path.starts_with("\\\\") || path.starts_with("//") {
        path.replace('\\', "/").to_lowercase()
    } else {
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_path_written_differently() {
        let key = path_key(r"C:\Fotky\Řeka 1.jpg");
        for path in [
            "C:/Fotky/Řeka 1.jpg",
            "file:///C:/Fotky/%C5%98eka%201.jpg",
            r"c:\fotky\ŘEKA 1.JPG",
            "C:/Fotky/R\u{30c}eka 1.jpg",
        ] {
            assert_eq!(path_key(path), key, "{path}");
        }
        assert_eq!(
            path_key("file://server/f/a.jpg"),
            path_key(r"\\Server\f\a.jpg")
        );
        assert_eq!(path_key("file:///home/a%20b.jpg"), "/home/a b.jpg");
        assert_ne!(path_key("/home/a.jpg"), path_key("/home/A.jpg"));
        assert_ne!(
            path_key("https://x.cz/a.jpg"),
            path_key("https://x.cz/A.jpg")
        );
    }

    #[test]
    fn names() {
        assert_eq!(file_name(r"C:\Fotky\děda.jpg"), "děda.jpg");
        assert_eq!(file_name("/a/b/c.png"), "c.png");
        assert_eq!(file_name("c.png"), "c.png");
    }

    #[test]
    fn prefix_replacement() {
        assert_eq!(
            replace_prefix("/old/foto/a.jpg", "/old", "/new").as_deref(),
            Some("/new/foto/a.jpg")
        );
        assert_eq!(
            replace_prefix("/old/foto/a.jpg", "/old/", "/new/").as_deref(),
            Some("/new/foto/a.jpg")
        );
        // jen celé části cesty
        assert_eq!(replace_prefix("/older/a.jpg", "/old", "/new"), None);
        assert_eq!(replace_prefix("/x/old/a.jpg", "/old", "/new"), None);
        // z Windows na Mac
        assert_eq!(
            replace_prefix(
                r"C:\Rodokmen\fotky\a.jpg",
                r"C:\Rodokmen",
                "/Users/jan/Rodokmen"
            )
            .as_deref(),
            Some("/Users/jan/Rodokmen/fotky/a.jpg")
        );
    }

    #[test]
    fn detects_moved_folder() {
        assert_eq!(
            changed_prefix(
                r"D:\Rodokmen\fotky\a.jpg",
                "/Users/jan/Rodokmen/fotky/a.jpg"
            ),
            Some((r"D:".to_string(), "/Users/jan".to_string()))
        );
        assert_eq!(
            changed_prefix("/a/b/x.jpg", "/c/x.jpg"),
            Some(("/a/b".to_string(), "/c".to_string()))
        );
        assert_eq!(changed_prefix("/a/x.jpg", "/a/y.jpg"), None);
        assert_eq!(changed_prefix("/a/x.jpg", "/a/x.jpg"), None);
    }
}
