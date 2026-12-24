//! Web v jediném souboru HTML (pro mobil a posílání přes e-mail nebo chat).
//!
//! Všechny stránky běžného webu jsou v jednom dokumentu jako oddíly; zobrazí se vždy
//! ten, na který vede odkaz (`#osoba-12`, CSS `:target`), takže prohlížení funguje
//! i bez JavaScriptu, třeba v náhledu souborů v telefonu. Obrázky jsou vložené
//! přímo do souboru (data URI). Skript webu je v souboru také, kvůli filtrům, řazení
//! a rozbalení větví; kde skripty neběží, tyto prvky se neukážou. Interaktivní strom,
//! hledání a mapa v jednom souboru nejsou.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use super::{Site, SiteOptions};

/// Stránky, které v jednom souboru nejsou (potřebují vlastní skripty a adresu).
const LEFT_OUT: [&str; 2] = ["strom", "hledani"];

const EXTRA_STYLE: &str = r##"
.page { display: none; }
.page:target, .page:has(:target) { display: block; }
body:not(:has(:target)) #index { display: block; }
.menu-toggle, .top .search, .bottom .print, .big-search { display: none !important; }
.site-map { display: none; }
html:not(.js) .toolbar, html:not(.js) .filter { display: none; }
.page, .view { scroll-margin-top: 100vh; }
:where(.page [id]) { scroll-margin-top: 7.5rem; }
.page:has(#rody--generace:target, #rody--generace :target) #rody--rody { display: none; }
.page #rody--generace:target, .page #rody--generace:has(:target) { display: block !important; }
.page:has(#rody--generace:target, #rody--generace :target) .view-switch a[data-view="rody--rody"] { background: var(--panel); color: inherit; }
.page:has(#rody--generace:target, #rody--generace :target) .view-switch a[data-view="rody--generace"] { background: var(--accent); color: #fff; }
a[href="#strom"], a[href^="#strom--"], a[href="#hledani"], a[href^="#hledani--"] { display: none !important; }
@media (max-width: 44rem) {
  .top { flex-wrap: wrap; }
  .menu { display: flex !important; flex-direction: row; flex-wrap: nowrap; overflow-x: auto; flex-basis: 100%;
    -webkit-overflow-scrolling: touch; padding-bottom: 0.2rem; }
  .menu a { white-space: nowrap; }
}
"##;

fn page_key(path: &str) -> Option<&str> {
    let name = path.strip_suffix(".html")?;
    (!name.contains('/')).then_some(name)
}

fn mime(path: &str) -> &'static str {
    match path
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "avif" => "image/avif",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        _ => "application/octet-stream",
    }
}

/// Base64 (RFC 4648) pro data URI.
pub(crate) fn base64(data: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ABC[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Obsah `<main>` stránky běžného webu.
fn main_content(html: &str) -> Option<&str> {
    let start = html.find("<main id=\"obsah\">")? + "<main id=\"obsah\">".len();
    let end = html.rfind("</main>")?;
    (start <= end).then(|| html[start..end].trim())
}

struct Rewriter<'a> {
    pages: &'a HashSet<String>,
    media: &'a HashMap<&'a str, &'a [u8]>,
    /// Vložit obrázky do stránky; jinak zůstanou jejich cesty (rozšifruje je lock.js).
    embed: bool,
    /// Hotové data URI podle cesty (obrázek bývá na víc stránkách).
    uris: HashMap<String, String>,
}

impl Rewriter<'_> {
    fn data_uri(&mut self, path: &str) -> Option<String> {
        if let Some(u) = self.uris.get(path) {
            return Some(u.clone());
        }
        let data = self.media.get(path)?;
        if !self.embed {
            return Some(path.to_string());
        }
        let uri = format!("data:{};base64,{}", mime(path), base64(data));
        self.uris.insert(path.to_string(), uri.clone());
        Some(uri)
    }

    fn href(&mut self, page: &str, value: &str) -> String {
        if let Some(frag) = value.strip_prefix('#') {
            return if frag.is_empty() {
                format!("#{page}")
            } else {
                format!("#{page}--{frag}")
            };
        }
        if value.starts_with("media/") {
            return self.data_uri(value).unwrap_or_else(|| "#".into());
        }
        let (target, frag) = match value.split_once('#') {
            Some((t, f)) => (t, Some(f)),
            None => (value, None),
        };
        let target = target.split('?').next().unwrap_or(target);
        match page_key(target) {
            Some(key) if self.pages.contains(key) || LEFT_OUT.contains(&key) => match frag {
                // odkaz na místo na jiné stránce (kotva), jinak na stránku samotnou
                Some(f)
                    if !f.is_empty() && !LEFT_OUT.contains(&key) && f.parse::<i64>().is_err() =>
                {
                    format!("#{key}--{f}")
                }
                _ => format!("#{key}"),
            },
            Some(_) => "#index".into(),
            None => value.to_string(),
        }
    }

    /// Přepíše odkazy, zdroje obrázků, id a odkazy skriptů na ně v obsahu stránky.
    fn rewrite(&mut self, page: &str, html: &str) -> String {
        const ATTRS: [&str; 7] = [
            " href=\"",
            " src=\"",
            " id=\"",
            " action=\"",
            " data-view=\"",
            " data-gen=\"",
            " data-filter=\"",
        ];
        let mut out = String::with_capacity(html.len());
        let mut pos = 0;
        // nejbližší výskyt každého atributu; hledá se znovu, až když ho mineme (jinak by se
        // u vzácných atributů procházel celý zbytek velké stránky pokaždé znovu)
        let mut found = ATTRS.map(|a| html.find(a));
        loop {
            for (f, a) in found.iter_mut().zip(ATTRS) {
                if f.is_some_and(|i| i < pos) {
                    *f = html[pos..].find(a).map(|i| i + pos);
                }
            }
            let next = found
                .iter()
                .zip(ATTRS)
                .filter_map(|(f, a)| f.map(|i| (i, a)))
                .min_by_key(|(i, _)| *i);
            let Some((i, attr)) = next else {
                out.push_str(&html[pos..]);
                break;
            };
            let start = i + attr.len();
            let Some(len) = html[start..].find('"') else {
                out.push_str(&html[pos..]);
                break;
            };
            let value = &html[start..start + len];
            out.push_str(&html[pos..start]);
            let new = match attr {
                " href=\"" | " action=\"" => self.href(page, value),
                " src=\"" if value.starts_with("media/") => {
                    self.data_uri(value).unwrap_or_default()
                }
                " src=\"" => value.to_string(),
                // selektor začíná id seznamu nebo tabulky
                " data-filter=\"" => match value.strip_prefix('#') {
                    Some(rest) => format!("#{page}--{rest}"),
                    None => value.to_string(),
                },
                _ => format!("{page}--{value}"),
            };
            out.push_str(&new);
            pos = start + len;
        }
        out
    }
}

/// Celý web jako jediný soubor HTML. Bez `embed` v něm místo obrázků zůstanou jejich cesty.
pub(crate) fn single_html(
    site: &Site,
    options: &SiteOptions,
    style: &str,
    script: &str,
    embed: bool,
) -> Vec<u8> {
    let mut pages: Vec<(&str, &str)> = site
        .files
        .iter()
        .filter_map(|f| {
            let key = page_key(&f.path)?;
            if LEFT_OUT.contains(&key) {
                return None;
            }
            Some((key, std::str::from_utf8(&f.data).ok()?))
        })
        .collect();
    // úvod první, ostatní v pořadí webu
    pages.sort_by_key(|(k, _)| *k != "index");
    let keys: HashSet<String> = pages.iter().map(|(k, _)| k.to_string()).collect();
    let media: HashMap<&str, &[u8]> = site
        .files
        .iter()
        .filter(|f| f.path.starts_with("media/"))
        .map(|f| (f.path.as_str(), f.data.as_slice()))
        .collect();
    let mut rw = Rewriter {
        pages: &keys,
        media: &media,
        embed,
        uris: HashMap::new(),
    };

    // záhlaví a nabídka z úvodní stránky (bez hledání), patička také
    let index = pages
        .iter()
        .find(|(k, _)| *k == "index")
        .map(|(_, h)| *h)
        .unwrap_or("");
    let between = |a: &str, b: &str| -> String {
        index
            .find(a)
            .and_then(|s| {
                index[s..]
                    .find(b)
                    .map(|e| index[s..s + e + b.len()].to_string())
            })
            .unwrap_or_default()
    };
    let mut header = between("<header class=\"top\">", "</header>");
    // hledání potřebuje samostatnou stránku se skriptem
    if let (Some(a), Some(b)) = (header.find("<form"), header.find("</form>")) {
        header.replace_range(a..b + "</form>".len(), "");
    }
    let header = rw.rewrite("index", &header);
    let footer = between("<footer class=\"bottom\">", "</footer>");
    let head_start = index.find("<!DOCTYPE html>").unwrap_or(0);
    let head_end = index.find("<link rel=\"stylesheet\"").unwrap_or(head_start);
    let mut s = index[head_start..head_end].to_string();
    if s.is_empty() {
        let _ = write!(
            s,
            "<!DOCTYPE html>\n<html data-theme=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{}</title>\n",
            options.theme.code(),
            super::html::h(&options.title)
        );
    }
    let _ = write!(
        s,
        "<style>\n{style}\n{EXTRA_STYLE}</style>\n</head>\n<body class=\"single\">\n{header}\n<main>\n"
    );
    for (key, html) in &pages {
        let Some(content) = main_content(html) else {
            continue;
        };
        let _ = write!(
            s,
            "<section class=\"page\" id=\"{key}\">\n{}\n</section>\n",
            rw.rewrite(key, content)
        );
    }
    let _ = write!(
        s,
        "</main>\n{footer}\n<script>\n{script}</script>\n</body>\n</html>\n"
    );
    s.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn links_become_anchors() {
        let pages: HashSet<String> = ["osoba-1", "osoby"].iter().map(|s| s.to_string()).collect();
        let png: &[u8] = b"\x89PNG";
        let media: HashMap<&str, &[u8]> = [("media/5.png", png)].into_iter().collect();
        let mut rw = Rewriter {
            pages: &pages,
            media: &media,
            embed: true,
            uris: HashMap::new(),
        };
        let out = rw.rewrite(
            "osoby",
            r##"<a href="osoba-1.html">J</a><a href="#l-A">A</a><h2 id="l-A"></h2><a href="strom.html#1">S</a><img src="media/5.png"><a href="https://x.cz/a.html">w</a><a href="osoby.html#l-B">B</a>"##,
        );
        assert!(out.contains(r##"href="#osoba-1""##), "{out}");
        assert!(out.contains(r##"href="#osoby--l-A""##), "{out}");
        assert!(out.contains(r##"id="osoby--l-A""##), "{out}");
        assert!(out.contains(r##"href="#strom""##), "{out}");
        assert!(
            out.contains(r##"src="data:image/png;base64,iVBORw==""##),
            "{out}"
        );
        assert!(out.contains(r##"href="https://x.cz/a.html""##), "{out}");
        assert!(out.contains(r##"href="#osoby--l-B""##), "{out}");
    }
}
