//! Web v jediném souboru HTML (pro mobil a posílání přes e-mail nebo chat).
//!
//! Všechny stránky běžného webu jsou v jednom dokumentu jako oddíly; zobrazí se vždy
//! ten, na který vede odkaz (`#osoba-12`, CSS `:target`), takže prohlížení funguje
//! i bez JavaScriptu, třeba v náhledu souborů v telefonu. Obrázky jsou vložené
//! přímo do souboru (data URI), každý jen jednou: co je na víc místech (portréty), je ve stylech
//! na konci stránky jako pozadí a na místě obrázku stojí prázdný se stejnými rozměry. Skript webu je v souboru také, kvůli filtrům, řazení
//! a rozbalení větví i kvůli stromu a hledání; kde skripty neběží, tyto prvky se neukážou.
//! Mapa v jednom souboru není.

use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::io::Result;

use atavia_seal::base64;

use crate::media::print::printable_size;

use super::{Progress, Site, SiteOptions, Step};

const EXTRA_STYLE: &str = r##"
.page { display: none; }
.page:target, .page:has(:target) { display: block; }
body:not(:has(:target)) #index { display: block; }
.bottom .print { display: none !important; }
.site-map { display: none; }
html:not(.js) :is(.toolbar, .filter) { display: none; }
html:not(.js) :is(.top .search, .big-search, a[href="#strom"], a[href^="#strom--"], a[href="#hledani"]) { display: none !important; }
.tree-place { position: absolute; }
.page, .view { scroll-margin-top: 100vh; }
:where(.page [id]) { scroll-margin-top: 7.5rem; }
.page:has(#rody--generace:target, #rody--generace :target) #rody--rody { display: none; }
.page #rody--generace:target, .page #rody--generace:has(:target) { display: block !important; }
.page:has(#rody--generace:target, #rody--generace :target) .view-switch a[data-view="rody--rody"] { background: var(--panel); color: inherit; }
.page:has(#rody--generace:target, #rody--generace :target) .view-switch a[data-view="rody--generace"] { background: var(--accent); color: #fff; }
img[data-image] { background-repeat: no-repeat; background-position: 50% 50%; background-size: cover; background-origin: content-box; -webkit-print-color-adjust: exact; print-color-adjust: exact; }
.portrait[data-image] { background-position: 50% 0; }
a[data-file] { cursor: pointer; }
html:not(.js) .button[data-file] { display: none; }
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
    /// Kolikrát se obrázek na stránkách ukazuje.
    uses: HashMap<String, usize>,
    /// Obrázky na víc místech v pořadí, jak přišly; jejich obsah patří do stylů.
    shared: Vec<String>,
    /// Pořadí v `shared` a prázdný obrázek stejných rozměrů.
    blanks: HashMap<String, (usize, String)>,
}

/// Vložený soubor jako adresa.
fn data_uri(path: &str, data: &[u8]) -> String {
    format!("data:{};base64,{}", mime(path), base64(data))
}

/// Prázdný obrázek s rozměry skutečného, aby na stránce zabral stejné místo.
/// `None` u formátu, jehož rozměry přečíst nejde.
fn blank(data: &[u8]) -> Option<String> {
    let (w, h) = printable_size(data).or_else(|| {
        let s = imagesize::blob_size(data).ok()?;
        Some((s.width.try_into().ok()?, s.height.try_into().ok()?))
    })?;
    (w > 0 && h > 0).then(|| {
        format!(
            "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}'/%3E"
        )
    })
}

const IMAGE: &str = " src=\"media/";

/// Kolikrát je který obrázek ve stránkách webu.
fn count_uses<'a>(pages: impl Iterator<Item = &'a str>) -> HashMap<String, usize> {
    let mut uses = HashMap::new();
    for html in pages {
        for (i, _) in html.match_indices(IMAGE) {
            let path = &html[i + " src=\"".len()..];
            if let Some(end) = path.find('"') {
                *uses.entry(path[..end].to_string()).or_default() += 1;
            }
        }
    }
    uses
}

impl Rewriter<'_> {
    /// Hodnota `src` obrázku; opakovaný obrázek k ní přidá i svůj atribut `data-image`.
    fn src(&mut self, path: &str) -> String {
        let Some(data) = self.media.get(path) else {
            return String::new();
        };
        if !self.embed {
            return path.to_string();
        }
        if let Some((n, blank)) = self.blanks.get(path) {
            return format!("{blank}\" data-image=\"{n}");
        }
        if self.uses.get(path).is_some_and(|n| *n > 1)
            && let Some(blank) = blank(data)
        {
            let n = self.shared.len();
            let value = format!("{blank}\" data-image=\"{n}");
            self.shared.push(path.to_string());
            self.blanks.insert(path.to_string(), (n, blank));
            return value;
        }
        data_uri(path, data)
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
            return match self.media.get(value) {
                Some(_) if !self.embed => value.to_string(),
                Some(data) => data_uri(value, data),
                None => "#".into(),
            };
        }
        let (target, frag) = match value.split_once('#') {
            Some((t, f)) => (t, Some(f)),
            None => (value, None),
        };
        let target = target.split('?').next().unwrap_or(target);
        match page_key(target) {
            Some(key) if self.pages.contains(key) => match frag {
                // odkaz na místo na jiné stránce (kotva) nebo na strom od osoby (doplní ho app.js)
                Some(f) if !f.is_empty() => format!("#{key}--{f}"),
                _ => format!("#{key}"),
            },
            Some(_) => "#index".into(),
            None => value.to_string(),
        }
    }

    fn is_image(&self, path: &str) -> bool {
        self.uses.contains_key(path) && self.media.contains_key(path)
    }

    /// Přepíše odkazy, zdroje obrázků, id a odkazy skriptů na ně v obsahu stránky.
    fn rewrite(&mut self, page: &str, html: &str) -> String {
        const ATTRS: [&str; 8] = [
            " href=\"",
            " src=\"",
            " id=\"",
            " action=\"",
            " data-view=\"",
            " data-gen=\"",
            " data-filter=\"",
            " style=\"object-position:",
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
            // odkaz na celý obrázek by ho vložil podruhé; otevře a stáhne ho app.js ze stránky
            if attr == " href=\"" && self.embed && self.is_image(value) {
                out.push_str(&html[pos..i]);
                let name = value.rsplit('/').next().unwrap_or(value);
                let _ = write!(out, " data-file=\"{name}");
                pos = start + len;
                continue;
            }
            out.push_str(&html[pos..start]);
            let new = match attr {
                " href=\"" | " action=\"" => self.href(page, value),
                " src=\"" if value.starts_with("media/") => self.src(value),
                " src=\"" => value.to_string(),
                // selektor začíná id seznamu nebo tabulky
                " data-filter=\"" => match value.strip_prefix('#') {
                    Some(rest) => format!("#{page}--{rest}"),
                    None => value.to_string(),
                },
                // střed portrétu platí i pro obrázek na pozadí
                " style=\"object-position:" => format!("{value};background-position:{value}"),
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
    progress: &Progress,
) -> Result<Vec<u8>> {
    let mut pages: Vec<(&str, &str)> = site
        .files
        .iter()
        .filter_map(|f| {
            let key = page_key(&f.path)?;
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
        uses: count_uses(pages.iter().filter_map(|(_, html)| main_content(html))),
        shared: Vec::new(),
        blanks: HashMap::new(),
    };

    // záhlaví a nabídka z úvodní stránky, patička také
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
    let header = between("<header class=\"top\">", "</header>");
    let header = rw.rewrite("index", &header);
    let footer = between("<footer class=\"bottom\">", "</footer>");
    // lišta je společná všem stránkám, žádná její položka proto není vyznačená
    let bar = between("<nav class=\"dock\">", "</nav>").replace(" aria-current=\"page\"", "");
    let bar = rw.rewrite("index", &bar);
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
    for (i, (key, html)) in pages.iter().enumerate() {
        progress.at(Step::Pack, i, pages.len())?;
        let Some(content) = main_content(html) else {
            continue;
        };
        let _ = write!(
            s,
            "<section class=\"page\" id=\"{key}\">\n{}\n</section>\n",
            rw.rewrite(key, content)
        );
    }
    let mut images = String::new();
    if !rw.shared.is_empty() {
        images.push_str("<style>\n");
        for (n, path) in rw.shared.iter().enumerate() {
            let uri = data_uri(path, media[path.as_str()]);
            let _ = writeln!(
                images,
                "img[data-image=\"{n}\"] {{ background-image: url({uri}); }}"
            );
        }
        images.push_str("</style>\n");
    }
    // údaje pro strom a hledání; „<“ je jen v textech a nesmí ukončit skript
    let data = site
        .files
        .iter()
        .find(|f| f.path == "assets/data.js")
        .map(|f| String::from_utf8_lossy(&f.data).replace('<', "\\u003c"))
        .unwrap_or_default();
    let _ = write!(
        s,
        "</main>\n{footer}\n{bar}\n{images}<script>\n{data}\n{script}</script>\n</body>\n</html>\n"
    );
    Ok(s.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_become_anchors() {
        let pages: HashSet<String> = ["osoba-1", "osoby", "strom"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let png: &[u8] = b"\x89PNG";
        let media: HashMap<&str, &[u8]> = [("media/5.png", png)].into_iter().collect();
        let mut rw = Rewriter {
            pages: &pages,
            media: &media,
            embed: true,
            uses: [("media/5.png".to_string(), 1)].into_iter().collect(),
            shared: Vec::new(),
            blanks: HashMap::new(),
        };
        let out = rw.rewrite(
            "osoby",
            r##"<a href="osoba-1.html">J</a><a href="#l-A">A</a><h2 id="l-A"></h2><a href="strom.html#1">S</a><img src="media/5.png"><a href="https://x.cz/a.html">w</a><a href="osoby.html#l-B">B</a>"##,
        );
        assert!(out.contains(r##"href="#osoba-1""##), "{out}");
        assert!(out.contains(r##"href="#osoby--l-A""##), "{out}");
        assert!(out.contains(r##"id="osoby--l-A""##), "{out}");
        assert!(out.contains(r##"href="#strom--1""##), "{out}");
        assert!(
            out.contains(r##"src="data:image/png;base64,iVBORw==""##),
            "{out}"
        );
        assert!(out.contains(r##"href="https://x.cz/a.html""##), "{out}");
        assert!(out.contains(r##"href="#osoby--l-B""##), "{out}");
        // střed portrétu platí i pro pozadí; odkaz na celý obrázek ho nevloží znovu
        let out = rw.rewrite(
            "osoba-1",
            r#"<img src="media/5.png" style="object-position:50% 20%"><a href="media/5.png" download>x</a>"#,
        );
        assert!(
            out.contains(r#"style="object-position:50% 20%;background-position:50% 20%""#),
            "{out}"
        );
        assert!(out.contains(r#"<a data-file="5.png" download>"#), "{out}");
    }
}
