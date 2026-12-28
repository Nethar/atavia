//! Rozmístění souborů webu do složek při zápisu.
//!
//! Generátor skládá stránky vedle sebe (`osoba-12.html`), z toho vychází web v jednom souboru
//! i zaheslovaný web. Do složky a do archivu ZIP se stránky osob, svazků a médií zapisují
//! do podsložek (`osoba/12.html`); tady se podle toho upraví jejich odkazy.

use std::borrow::Cow;
use std::collections::HashSet;

use super::{Site, SiteFile};

/// Druhy stránek, které mají vlastní složku.
pub(super) const FOLDERS: [&str; 3] = ["osoba", "svazek", "medium"];

pub(super) fn is_number(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// Druh a číslo stránky `osoba-12.html`.
pub(super) fn detail_page(path: &str) -> Option<(&str, &str)> {
    let (kind, id) = path.strip_suffix(".html")?.split_once('-')?;
    (FOLDERS.contains(&kind) && is_number(id)).then_some((kind, id))
}

/// Cesta souboru v zapsaném webu.
fn placed(path: &str) -> String {
    match detail_page(path) {
        Some((kind, id)) => format!("{kind}/{id}.html"),
        None => path.to_string(),
    }
}

pub(super) struct Layout<'a> {
    /// Soubory webu; jiné odkazy (na internet, kotvy) zůstanou, jak jsou.
    files: HashSet<&'a str>,
}

impl<'a> Layout<'a> {
    pub fn new(site: &'a Site) -> Self {
        Layout {
            files: site.files.iter().map(|f| f.path.as_str()).collect(),
        }
    }

    /// Cesta a obsah souboru tak, jak se zapíše.
    pub fn place<'f>(&self, file: &'f SiteFile) -> (String, Cow<'f, [u8]>) {
        let path = placed(&file.path);
        let page = file
            .path
            .ends_with(".html")
            .then(|| std::str::from_utf8(&file.data).ok())
            .flatten();
        let data = match page {
            Some(html) => {
                let root = if path.contains('/') { "../" } else { "" };
                Cow::Owned(self.relink(html, root).into_bytes())
            }
            None => Cow::Borrowed(file.data.as_slice()),
        };
        (path, data)
    }

    /// Upraví odkazy stránky, ze které se do kořene webu jde přes `root`.
    fn relink(&self, html: &str, root: &str) -> String {
        let mut out = String::with_capacity(html.len() + html.len() / 16);
        let mut rest = html;
        if !root.is_empty()
            && let Some(at) = html.find("<html ")
        {
            // odtud skládá adresy app.js
            let at = at + "<html ".len();
            out.push_str(&html[..at]);
            out.push_str(&format!("data-root=\"{root}\" "));
            rest = &html[at..];
        }
        while let Some(at) = rest.find("=\"") {
            let start = at + 2;
            let Some(len) = rest[start..].find('"') else {
                break;
            };
            let value = &rest[start..start + len];
            let link = [" href", " src", " action"]
                .iter()
                .any(|a| rest[..at].ends_with(a));
            out.push_str(&rest[..start]);
            let end = value.find(['?', '#']).unwrap_or(value.len());
            if link && self.files.contains(&value[..end]) {
                out.push_str(root);
                out.push_str(&placed(&value[..end]));
                out.push_str(&value[end..]);
            } else {
                out.push_str(value);
            }
            rest = &rest[start + len..];
        }
        out.push_str(rest);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_follow_the_folders() {
        let file = |path: &str, html: &str| SiteFile {
            path: path.into(),
            data: html.as_bytes().to_vec(),
        };
        let site = Site {
            files: vec![
                file(
                    "osoba-1.html",
                    r##"<html lang="cs"><a href="osoba-2.html#zivot">B</a><a class="x" href="#zivot">Z</a><img alt="osoby.html" src="media/5.png"><form action="hledani.html"><a href="https://x.cz/osoby.html">w</a><a href="strom.html#1">S</a>"##,
                ),
                file("osoba-2.html", ""),
                file("hledani.html", ""),
                file(
                    "strom.html",
                    r#"<html lang="cs"><a href="osoba-1.html">A</a><a href="hledani.html?q=a">H</a>"#,
                ),
                file("media/5.png", ""),
            ],
            people: 2,
            media: 1,
            portraits: 0,
        };
        let layout = Layout::new(&site);
        let text = |i: usize| {
            let (path, data) = layout.place(&site.files[i]);
            (path, String::from_utf8(data.into_owned()).unwrap())
        };
        assert_eq!(
            text(0),
            (
                "osoba/1.html".to_string(),
                r##"<html data-root="../" lang="cs"><a href="../osoba/2.html#zivot">B</a><a class="x" href="#zivot">Z</a><img alt="osoby.html" src="../media/5.png"><form action="../hledani.html"><a href="https://x.cz/osoby.html">w</a><a href="../strom.html#1">S</a>"##.to_string()
            )
        );
        assert_eq!(
            text(3),
            (
                "strom.html".to_string(),
                r#"<html lang="cs"><a href="osoba/1.html">A</a><a href="hledani.html?q=a">H</a>"#
                    .to_string()
            )
        );
    }
}
