//! Web chráněný heslem, který funguje na jakémkoli hostingu i z disku.
//!
//! Čitelná je jen stránka s políčkem na heslo (`index.html`, bez jmen a názvu rodu). Všechno
//! ostatní (stránky, styly, data hledání, fotky i jejich názvy) je v zašifrovaných balících,
//! které po zadání hesla rozšifruje prohlížeč návštěvníka (`assets/lock.js`).
//!
//! - Klíč: PBKDF2-HMAC-SHA256 z hesla a soli, 600 000 kol.
//! - Balík: náhodných 12 bajtů, pak AES-256-GCM. K ověření patří číslo exportu a balíku,
//!   takže se nedají zaměnit ani smíchat balíky ze dvou nahrání.
//! - Balík 0: délka (4 bajty) a zabalený JSON `{cesta: [balík, začátek, délka, délka po rozbalení]}`.
//!   Text se před šifrováním balí (deflate), fotky ne; velký soubor pokračuje v dalších balících.
//! - Balíky jsou v souborech `data/N.js` jako base64: skript se na rozdíl od obyčejného souboru
//!   načte i z disku. V jednom souboru pro mobil jsou přímo ve stránce.

use std::fmt::Write as _;
use std::io::{Error, ErrorKind, Result, Write as _};
use std::path::Path;

use atavia_seal::{Cipher, base64};
use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;

use super::html::h;
use super::single::single_html;
use super::{Progress, Site, SiteFile, SiteOptions, Step, pages};

const PAGE_STYLE: &str = include_str!("assets/lock.css");
const PAGE_SCRIPT: &str = include_str!("assets/lock.js");
const CRYPTO: &str = include_str!("assets/lock-crypto.js");

const ITERATIONS: u32 = 600_000;
/// Nejkratší přijatelné heslo (okno exportu radí delší).
const MIN_PASSWORD: usize = 8;
/// Hostingy zdarma omezují velikost souboru (25 MB) i počet souborů (1 000).
const PACK_MIN: usize = 512 * 1024;
const PACK_MAX: usize = 8 * 1024 * 1024;
const PACK_COUNT: usize = 400;
/// Čím začíná soubor s balíkem (podle toho se pozná i při mazání staršího exportu).
const DATA_START: &str = "LOCK_DATA(";

/// Heslo webu. Se stejným heslem i solí vyjde stejný klíč, takže po novém nahrání webu
/// zůstane otevřený těm, kdo si heslo nechali zapamatovat.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Protection {
    pub password: String,
    /// 32 šestnáctkových číslic; jinak se vytvoří náhodná.
    #[serde(default)]
    pub salt: String,
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut out = [0; N];
    getrandom::fill(&mut out).map_err(|e| Error::other(e.to_string()))?;
    Ok(out)
}

fn hex(data: &[u8]) -> String {
    data.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

fn parse_salt(s: &str) -> Option<[u8; 16]> {
    if s.len() != 32 || !s.is_ascii() {
        return None;
    }
    let mut out = [0; 16];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// Mezery navíc a způsob zápisu diakritiky nerozhodují (stejně v `lock.js`).
fn normalize(password: &str) -> String {
    let text: String = password.nfkc().collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

struct Locked {
    id: String,
    salt: [u8; 16],
    iterations: u32,
    cipher: Cipher,
}

impl Locked {
    fn new(protection: &Protection, iterations: u32) -> Result<Self> {
        let password = normalize(&protection.password);
        if password.chars().count() < MIN_PASSWORD {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                tr!("web.lock.short", n = MIN_PASSWORD),
            ));
        }
        let salt = match parse_salt(&protection.salt) {
            Some(s) => s,
            None => random()?,
        };
        Ok(Self {
            id: hex(&random::<8>()?),
            salt,
            iterations,
            cipher: Cipher::from_password(&password, &salt, iterations),
        })
    }

    /// Zašifrovaný balík v base64.
    fn seal(&self, n: usize, data: &[u8]) -> Result<String> {
        let aad = format!("{}/{n}", self.id);
        self.cipher
            .seal(random()?, aad.as_bytes(), data)
            .map_err(|e| Error::other(e.to_string()))
    }

    /// Stránka s políčkem na heslo; `data` jsou balíky webu v jednom souboru.
    fn page(&self, data: Option<&[String]>) -> Vec<u8> {
        let texts = json!({
            "opening": tr!("web.lock.opening"),
            "wrong": tr!("web.lock.wrong"),
            "failed": tr!("web.lock.failed"),
            "lock": tr!("web.lock.lock"),
            "lockTitle": tr!("web.lock.lock_title"),
        });
        let config = json!({
            "id": self.id,
            "salt": base64(&self.salt),
            "iterations": self.iterations,
            "single": data.is_some(),
            "texts": texts,
        });
        let mut s = format!(
            r#"<!DOCTYPE html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex, nofollow, noarchive">
<title>{title}</title>
<style id="lock-style">
{PAGE_STYLE}</style>
</head>
<body>
<main id="lock" hidden>
<h1>{title}</h1>
<form id="form">
<label for="password">{password}</label>
<input id="password" type="password" autocomplete="current-password" autocapitalize="none" autocorrect="off" spellcheck="false" required>
<label class="check"><input id="show" type="checkbox"> {show}</label>
<label class="check"><input id="remember" type="checkbox"> {remember}</label>
<button id="submit">{open}</button>
<p id="state" role="status"></p>
</form>
</main>
<noscript>{noscript}</noscript>
"#,
            lang = crate::i18n::language().code(),
            title = h(&tr!("web.lock.title")),
            password = h(&tr!("web.lock.password")),
            show = h(&tr!("web.lock.show")),
            remember = h(&tr!("web.lock.remember")),
            open = h(&tr!("web.lock.open")),
            noscript = h(&tr!("web.lock.noscript")),
        );
        for d in data.unwrap_or_default() {
            let _ = writeln!(s, r#"<script type="text/plain">{d}</script>"#);
        }
        let _ = write!(
            s,
            "<script>\nwindow.LOCK = {config};\n{CRYPTO}{PAGE_SCRIPT}</script>\n</body>\n</html>\n"
        );
        s.into_bytes()
    }
}

fn deflate(data: &[u8]) -> Result<Vec<u8>> {
    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(data)?;
    e.finish()
}

fn is_text(path: &str) -> bool {
    [".html", ".js", ".css", ".svg", ".txt"]
        .iter()
        .any(|e| path.ends_with(e))
}

/// Rozdělí soubory do balíků; balík 0 je jejich seznam.
fn pack<'a>(files: impl Iterator<Item = (&'a str, &'a [u8])> + Clone) -> Result<Vec<Vec<u8>>> {
    let total: usize = files.clone().map(|(_, d)| d.len()).sum();
    let target = (total / PACK_COUNT).clamp(PACK_MIN, PACK_MAX);
    let mut list = Map::new();
    let mut packs = vec![Vec::new()];
    let mut open: Vec<u8> = Vec::new();
    for (path, raw) in files {
        let packed;
        let (data, size) = if is_text(path) && !raw.is_empty() {
            packed = deflate(raw)?;
            (packed.as_slice(), raw.len())
        } else {
            (raw, 0)
        };
        if !open.is_empty() && open.len() + data.len() > target {
            packs.push(std::mem::take(&mut open));
        }
        list.insert(
            path.into(),
            json!([packs.len(), open.len(), data.len(), size]),
        );
        if data.len() > target {
            packs.extend(data.chunks(PACK_MAX).map(<[u8]>::to_vec));
        } else {
            open.extend_from_slice(data);
        }
    }
    if !open.is_empty() {
        packs.push(open);
    }
    let list = Value::Object(list).to_string();
    let size = u32::try_from(list.len()).map_err(Error::other)?;
    packs[0] = [size.to_be_bytes().as_slice(), &deflate(list.as_bytes())?].concat();
    Ok(packs)
}

fn seal_all(locked: &Locked, packs: &[Vec<u8>], progress: &Progress) -> Result<Vec<String>> {
    packs
        .iter()
        .enumerate()
        .map(|(n, d)| {
            progress.at(Step::Encrypt, n, packs.len())?;
            locked.seal(n, d)
        })
        .collect()
}

pub(super) fn protect(site: &Site, protection: &Protection, progress: &Progress) -> Result<Site> {
    encrypt(site, protection, ITERATIONS, progress)
}

fn encrypt(
    site: &Site,
    protection: &Protection,
    iterations: u32,
    progress: &Progress,
) -> Result<Site> {
    progress.at(Step::Encrypt, 0, 1)?;
    let locked = Locked::new(protection, iterations)?;
    let packs = pack(
        site.files
            .iter()
            .map(|f| (f.path.as_str(), f.data.as_slice())),
    )?;
    let mut files = vec![SiteFile {
        path: "index.html".into(),
        data: locked.page(None),
    }];
    for (n, d) in seal_all(&locked, &packs, progress)?.into_iter().enumerate() {
        files.push(SiteFile {
            path: format!("data/{n}.js"),
            data: format!("{DATA_START}{n},\"{d}\")\n").into_bytes(),
        });
    }
    Ok(Site {
        files,
        people: site.people,
        media: site.media,
    })
}

pub(super) fn protect_single(
    site: &Site,
    options: &SiteOptions,
    protection: &Protection,
    progress: &Progress,
) -> Result<Vec<u8>> {
    let locked = Locked::new(protection, ITERATIONS)?;
    let page = single_html(site, options, pages::STYLE, pages::SCRIPT, false, progress)?;
    progress.at(Step::Encrypt, 0, 1)?;
    let media = site
        .files
        .iter()
        .filter(|f| f.path.starts_with("media/"))
        .map(|f| (f.path.as_str(), f.data.as_slice()));
    let packs = pack(std::iter::once(("index.html", page.as_slice())).chain(media))?;
    Ok(locked.page(Some(&seal_all(&locked, &packs, progress)?)))
}

/// Smaže balíky staršího zaheslovaného exportu; jiné soubory ve složce `data` zůstanou.
pub(super) fn remove_old_data(dir: &Path) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let numbered = name
            .strip_suffix(".js")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        if !numbered || !entry.file_type()?.is_file() {
            continue;
        }
        let mut start = Vec::new();
        std::io::Read::read_to_end(
            &mut std::io::Read::take(std::fs::File::open(entry.path())?, DATA_START.len() as u64),
            &mut start,
        )?;
        if start == DATA_START.as_bytes() {
            std::fs::remove_file(entry.path())?;
        }
    }
    // prázdná složka; s cizími soubory uvnitř zůstane
    let _ = std::fs::remove_dir(dir);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(files: &[(&str, &[u8])]) -> Site {
        Site {
            files: files
                .iter()
                .map(|(p, d)| SiteFile {
                    path: p.to_string(),
                    data: d.to_vec(),
                })
                .collect(),
            people: 1,
            media: 0,
        }
    }

    fn protect_with(site: &Site, protection: &Protection, iterations: u32) -> Result<Site> {
        encrypt(site, protection, iterations, &Progress::none())
    }

    fn protection(password: &str) -> Protection {
        Protection {
            password: password.into(),
            salt: "000102030405060708090a0b0c0d0e0f".into(),
        }
    }

    #[test]
    fn nothing_readable_outside() {
        let page = b"<title>Novotn\xC3\xBD z Lhoty</title>";
        let web = protect_with(
            &site(&[("index.html", page), ("media/7.jpg", b"JFIF-novotny")]),
            &protection("modrá kočka letí"),
            10,
        )
        .unwrap();
        assert_eq!(web.files[0].path, "index.html");
        for f in &web.files {
            let text = String::from_utf8_lossy(&f.data);
            for secret in ["Novotn", "novotny", "Lhoty", "media/7", "modrá"] {
                assert!(!text.contains(secret), "{} obsahuje {secret}", f.path);
            }
        }
        let html = String::from_utf8_lossy(&web.files[0].data);
        assert!(html.contains(r#"<meta name="robots" content="noindex"#));
    }

    #[test]
    fn password_spelling_and_length() {
        assert_eq!(normalize("  modra\u{301}\u{a0} kočka "), "modrá kočka");
        assert!(Locked::new(&protection("krátké"), 10).is_err());
        assert!(parse_salt("zz0102030405060708090a0b0c0d0e0f").is_none());
        assert!(parse_salt("").is_none());
    }

    #[test]
    fn packs_hold_everything() {
        let big = vec![7u8; PACK_MAX * 2 + 5];
        let small = vec![1u8; PACK_MIN / 2 + 1];
        let files: [(&str, &[u8]); 5] = [
            ("a.html", b"ahoj"),
            ("media/1.jpg", &small),
            ("media/2.jpg", &big),
            ("media/3.jpg", &small),
            ("media/4.jpg", b""),
        ];
        let packs = pack(files.iter().copied()).unwrap();
        assert!(packs.iter().all(|p| p.len() <= PACK_MAX));
        let mut json = String::new();
        std::io::Read::read_to_string(
            &mut flate2::read::DeflateDecoder::new(&packs[0][4..]),
            &mut json,
        )
        .unwrap();
        let list: Value = serde_json::from_str(&json).unwrap();
        for (path, data) in &files[1..] {
            let at = |i: usize| list[*path][i].as_u64().unwrap() as usize;
            let mut read = Vec::new();
            let (mut n, mut from) = (at(0), at(1));
            while read.len() < at(2) {
                let end = packs[n].len().min(from + at(2) - read.len());
                read.extend_from_slice(&packs[n][from..end]);
                n += 1;
                from = 0;
            }
            assert!(read == *data, "{path}");
        }
    }

    #[test]
    fn old_export_is_removed() {
        let dir = std::env::temp_dir().join(format!("atavia-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let plain = site(&[
            ("index.html", b"x"),
            ("osoby.html", b"x"),
            ("osoba-1.html", b"x"),
            ("assets/data.js", b"x"),
            ("media/1.jpg", b"x"),
        ]);
        plain.write_dir(&dir).unwrap();
        std::fs::write(dir.join("vlastni.html"), "x").unwrap();
        let locked = protect_with(&plain, &protection("modrá kočka letí"), 10).unwrap();
        locked.write_dir(&dir).unwrap();
        let has = |p: &str| dir.join(p).exists();
        assert!(has("data/0.js") && has("index.html") && has("vlastni.html"));
        assert!(!has("osoby.html") && !has("osoba-1.html") && !has("assets") && !has("media"));
        std::fs::write(dir.join("data/9.js"), "cizí").unwrap();
        plain.write_dir(&dir).unwrap();
        assert!(has("osoby.html") && has("data/9.js") && !has("data/0.js"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
