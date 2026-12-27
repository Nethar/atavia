//! Čtení souboru GEDCOM: rozpoznání kódování a rozklad řádků do stromu záznamů.
//!
//! Čtení je tolerantní: snese prázdné řádky, odsazení, chybné úrovně,
//! nezalomené pokračování textu i chybně deklarované kódování. Každá oprava
//! se zapíše do upozornění.

use crate::calendar::age::grouped;
use crate::i18n::language;
use encoding_rs::{Encoding, UTF_16BE, UTF_16LE, WINDOWS_1250, WINDOWS_1252};
use unicode_normalization::UnicodeNormalization;

/// Jeden řádek GEDCOM i se svými podřízenými řádky.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Node {
    pub xref: Option<String>,
    pub tag: String,
    /// Hodnota včetně spojených řádků `CONT`/`CONC`.
    pub value: String,
    pub children: Vec<Node>,
}

impl Node {
    /// První podřízený řádek se značkou `tag`.
    pub fn child(&self, tag: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.tag == tag)
    }

    /// Hodnota prvního podřízeného řádku se značkou `tag` (prázdná, když chybí).
    pub fn value_of(&self, tag: &str) -> &str {
        self.child(tag).map(|c| c.value.as_str()).unwrap_or("")
    }

    pub fn children_with<'a>(&'a self, tag: &'a str) -> impl Iterator<Item = &'a Node> + 'a {
        self.children.iter().filter(move |c| c.tag == tag)
    }

    /// Odkaz `@X@` v hodnotě bez zavináčů.
    pub fn pointer(&self) -> Option<&str> {
        pointer(&self.value)
    }
}

/// Vrátí identifikátor z odkazu `@X@`.
pub fn pointer(value: &str) -> Option<&str> {
    let v = value.trim();
    if v.len() > 2 && v.starts_with('@') && v.ends_with('@') && v != "@VOID@" {
        Some(&v[1..v.len() - 1])
    } else {
        None
    }
}

/// Načtený soubor GEDCOM.
#[derive(Debug, Clone, Default)]
pub struct GedFile {
    /// Záznamy na úrovni 0 (HEAD, INDI, FAM …).
    pub records: Vec<Node>,
    /// Použité kódování (např. `UTF-8`, `ANSEL`, `windows-1250`).
    pub encoding: String,
    /// Upozornění vzniklá při čtení.
    pub warnings: Vec<String>,
}

impl GedFile {
    pub fn head(&self) -> Option<&Node> {
        self.records.iter().find(|r| r.tag == "HEAD")
    }

    /// Verze GEDCOM z hlavičky (`5.5.1`, `7.0` …).
    pub fn version(&self) -> String {
        self.head()
            .and_then(|h| h.child("GEDC"))
            .map(|g| g.value_of("VERS").trim().to_string())
            .unwrap_or_default()
    }
}

/// Načte GEDCOM z bajtů.
pub fn parse(bytes: &[u8]) -> GedFile {
    let mut warnings = Vec::new();
    let (text, encoding) = decode(bytes, &mut warnings);
    let records = parse_lines(&text, &mut warnings);
    GedFile {
        records,
        encoding,
        warnings,
    }
}

/// Deklarované kódování z řádku `1 CHAR …` (hledá se v čistém ASCII začátku souboru).
fn declared_charset(bytes: &[u8]) -> Option<String> {
    let head = &bytes[..bytes.len().min(8192)];
    let text: String = head.iter().map(|&b| b as char).collect();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if parts.next() == Some("1") && parts.next() == Some("CHAR") {
            return Some(parts.collect::<Vec<_>>().join(" ").to_uppercase());
        }
        if line.trim_start().starts_with("0 ") && !line.contains("HEAD") {
            break;
        }
    }
    None
}

/// Počet znaků typických pro češtinu a slovenštinu (pro odhad kódování).
fn czech_score(s: &str) -> usize {
    s.chars()
        .filter(|c| "ěščřžýáíéůúťďňľĺôäĚŠČŘŽÝÁÍÉŮÚŤĎŇĽĹÔ".contains(*c))
        .count()
}

fn decode(bytes: &[u8], warnings: &mut Vec<String>) -> (String, String) {
    if let Some(rest) = bytes.strip_prefix(b"\xEF\xBB\xBF") {
        return (String::from_utf8_lossy(rest).into_owned(), "UTF-8".into());
    }
    if bytes.starts_with(b"\xFF\xFE") {
        return (UTF_16LE.decode(bytes).0.into_owned(), "UTF-16".into());
    }
    if bytes.starts_with(b"\xFE\xFF") {
        return (UTF_16BE.decode(bytes).0.into_owned(), "UTF-16".into());
    }
    // UTF-16 bez BOM: nulové bajty na lichých/sudých pozicích
    if bytes.len() >= 4 && bytes[0] == b'0' && bytes[1] == 0 {
        return (UTF_16LE.decode(bytes).0.into_owned(), "UTF-16".into());
    }
    if bytes.len() >= 4 && bytes[0] == 0 && bytes[1] == b'0' {
        return (UTF_16BE.decode(bytes).0.into_owned(), "UTF-16".into());
    }

    let declared = declared_charset(bytes).unwrap_or_default();
    let ascii = bytes.is_ascii();
    if ascii {
        return (
            String::from_utf8_lossy(bytes).into_owned(),
            if declared.is_empty() {
                "ASCII".into()
            } else {
                declared
            },
        );
    }
    let utf8 = std::str::from_utf8(bytes).ok();

    match declared.as_str() {
        "ANSEL" => {
            // Některé programy píšou ANSEL, ale ve skutečnosti ukládají UTF-8.
            if let Some(s) = utf8 {
                warnings.push(tr!("gedcom.ansel_is_utf8"));
                return (s.to_string(), "UTF-8".into());
            }
            return (decode_ansel(bytes), "ANSEL".into());
        }
        "UTF-8" | "UTF8" | "UNICODE" => {
            if let Some(s) = utf8 {
                return (s.to_string(), "UTF-8".into());
            }
            warnings.push(tr!("gedcom.utf8_is_1250"));
            return (
                WINDOWS_1250.decode(bytes).0.into_owned(),
                "windows-1250".into(),
            );
        }
        _ => {}
    }
    if let Some(s) = utf8 {
        return (s.to_string(), "UTF-8".into());
    }
    if matches!(declared.as_str(), "IBMPC" | "IBM PC" | "CP852" | "IBM852") {
        return (decode_cp852(bytes), "CP852".into());
    }
    // Jmenovité kódování (windows-1250, ISO-8859-2 …)
    if let Some(enc) = Encoding::for_label(declared.as_bytes())
        && enc != WINDOWS_1252
    {
        return (enc.decode(bytes).0.into_owned(), enc.name().to_string());
    }
    // ANSI, ASCII s osmibitovými znaky nebo windows-1252: rozhodne čeština
    let cz = WINDOWS_1250.decode(bytes).0.into_owned();
    let west = WINDOWS_1252.decode(bytes).0.into_owned();
    if czech_score(&cz) >= czech_score(&west) {
        (cz, "windows-1250".into())
    } else {
        (west, "windows-1252".into())
    }
}

/// Kódová stránka 852 (DOS Latin 2), horní polovina.
const CP852_HIGH: &str = "ÇüéâäůćçłëŐőîŹÄĆÉĹĺôöĽľŚśÖÜŤťŁ×čáíóúĄąŽžĘę¬źČş«»░▒▓│┤ÁÂĚŞ╣║╗╝Żż┐└┴┬├─┼Ăă╚╔╩╦╠═╬¤đĐĎËďŇÍÎě┘┌█▄ŢŮ▀ÓßÔŃńňŠšŔÚŕŰýÝţ´\u{ad}˝˛ˇ˘§÷¸°¨˙űŘř■\u{a0}";

pub(super) fn decode_cp852(bytes: &[u8]) -> String {
    let high: Vec<char> = CP852_HIGH.chars().collect();
    bytes
        .iter()
        .map(|&b| {
            if b < 0x80 {
                b as char
            } else {
                high.get((b - 0x80) as usize).copied().unwrap_or('\u{fffd}')
            }
        })
        .collect()
}

/// Převede text v kódování ANSEL (ANSI Z39.47) do Unicode.
/// Diakritika v ANSEL předchází základní písmeno, v Unicode za ním následuje.
fn decode_ansel(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut pending: Vec<char> = Vec::new();
    for &b in bytes {
        if let Some(mark) = ansel_combining(b) {
            pending.push(mark);
            continue;
        }
        let c = match b {
            0x00..=0x7F => b as char,
            0xA1 => 'Ł',
            0xA2 => 'Ø',
            0xA3 => 'Đ',
            0xA4 => 'Þ',
            0xA5 => 'Æ',
            0xA6 => 'Œ',
            0xA7 => 'ʹ',
            0xA8 => '·',
            0xA9 => '♭',
            0xAA => '®',
            0xAB => '±',
            0xAC => 'Ơ',
            0xAD => 'Ư',
            0xAE => 'ʼ',
            0xB0 => 'ʻ',
            0xB1 => 'ł',
            0xB2 => 'ø',
            0xB3 => 'đ',
            0xB4 => 'þ',
            0xB5 => 'æ',
            0xB6 => 'œ',
            0xB7 => 'ʺ',
            0xB8 => 'ı',
            0xB9 => '£',
            0xBA => 'ð',
            0xBC => 'ơ',
            0xBD => 'ư',
            0xBE => '□',
            0xBF => '■',
            0xC0 => '°',
            0xC1 => 'ℓ',
            0xC2 => '℗',
            0xC3 => '©',
            0xC4 => '♯',
            0xC5 => '¿',
            0xC6 => '¡',
            0xC7 => 'ß',
            0xC8 => '€',
            0xCF => 'ß',
            _ => '\u{fffd}',
        };
        out.push(c);
        out.extend(pending.drain(..));
    }
    out.extend(pending);
    out.nfc().collect()
}

/// Kombinační znaménko ANSEL → Unicode.
fn ansel_combining(b: u8) -> Option<char> {
    Some(match b {
        0xE0 => '\u{309}',
        0xE1 => '\u{300}',
        0xE2 => '\u{301}',
        0xE3 => '\u{302}',
        0xE4 => '\u{303}',
        0xE5 => '\u{304}',
        0xE6 => '\u{306}',
        0xE7 => '\u{307}',
        0xE8 => '\u{308}',
        0xE9 => '\u{30C}',
        0xEA => '\u{30A}',
        0xEB => '\u{361}',
        0xEC => '\u{360}',
        0xED => '\u{315}',
        0xEE => '\u{30B}',
        0xEF => '\u{310}',
        0xF0 => '\u{327}',
        0xF1 => '\u{328}',
        0xF2 => '\u{323}',
        0xF3 => '\u{324}',
        0xF4 => '\u{325}',
        0xF5 => '\u{333}',
        0xF6 => '\u{332}',
        0xF7 => '\u{326}',
        0xF8 => '\u{31C}',
        0xF9 => '\u{32E}',
        0xFA => '\u{360}',
        0xFE => '\u{313}',
        _ => return None,
    })
}

/// Rozebere jeden řádek `úroveň [@xref@] ZNAČKA [hodnota]`.
fn split_line(line: &str) -> Option<(usize, Option<String>, String, String)> {
    let line = line.trim_start_matches(['\u{feff}', ' ', '\t']);
    let (level, rest) = line.split_once([' ', '\t']).unwrap_or((line, ""));
    let level: usize = level.parse().ok()?;
    let rest = rest.trim_start();
    let (xref, rest) = if rest.starts_with('@') {
        let (x, r) = rest.split_once([' ', '\t']).unwrap_or((rest, ""));
        if x.len() > 2 && x.ends_with('@') {
            (Some(x[1..x.len() - 1].to_string()), r.trim_start())
        } else {
            (None, rest)
        }
    } else {
        (None, rest)
    };
    let (tag, value) = match rest.split_once(' ') {
        Some((t, v)) => (t, v),
        None => (rest, ""),
    };
    if tag.is_empty() {
        return None;
    }
    let value = value.strip_suffix('\r').unwrap_or(value);
    // `@@` je zdvojený zavináč (GEDCOM 5.5.1 kdekoli v textu, 7.0 na začátku)
    let value = value.replace("@@", "@");
    Some((level, xref, tag.to_uppercase(), value))
}

/// Řádky textu s čísly, jak je ukáže textový editor: konec `\r\n` se počítá jednou
/// a prázdné řádky se počítají také.
fn numbered_lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut number = 1;
    let mut after_cr = false;
    text.split_inclusive(['\n', '\r']).filter_map(move |piece| {
        // `\n` hned za `\r` patří k témuž konci řádku
        if std::mem::replace(&mut after_cr, piece.ends_with('\r')) && piece == "\n" {
            return None;
        }
        number += 1;
        Some((number - 1, piece.trim_end_matches(['\n', '\r'])))
    })
}

/// Začátek řádku do upozornění.
fn excerpt(line: &str) -> String {
    const MAX: usize = 40;
    let line = line.trim();
    match line.char_indices().nth(MAX) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line.to_string(),
    }
}

fn parse_lines(text: &str, warnings: &mut Vec<String>) -> Vec<Node> {
    // Zásobník otevřených uzlů: (úroveň, uzel)
    let mut stack: Vec<(usize, Node)> = Vec::new();
    let mut records: Vec<Node> = Vec::new();
    let mut bad_lines = 0usize;
    let mut bad_examples: Vec<String> = Vec::new();
    let mut level_fixes = 0usize;

    fn close_to(stack: &mut Vec<(usize, Node)>, records: &mut Vec<Node>, level: usize) {
        while let Some((l, _)) = stack.last() {
            if *l < level {
                break;
            }
            let (_, node) = stack.pop().expect("neprázdný zásobník");
            match stack.last_mut() {
                Some((_, parent)) => parent.children.push(node),
                None => records.push(node),
            }
        }
    }

    for (number, raw) in numbered_lines(text) {
        if raw.trim().is_empty() {
            continue;
        }
        let Some((mut level, xref, tag, value)) = split_line(raw) else {
            // Řádek bez úrovně: pokračování předchozího textu (zalomený poznámkový řádek)
            if let Some((_, node)) = stack.last_mut() {
                node.value.push('\n');
                node.value.push_str(raw.trim_end());
            }
            bad_lines += 1;
            if bad_examples.len() < super::EXAMPLES {
                bad_examples.push(tr!(
                    "gedcom.bad_line",
                    line = grouped(number as i64, language()),
                    text = excerpt(raw)
                ));
            }
            continue;
        };
        let parent_level = stack.last().map(|(l, _)| *l);
        if let Some(pl) = parent_level
            && level > pl + 1
        {
            level = pl + 1;
            level_fixes += 1;
        }
        if parent_level.is_none() && level > 0 {
            level = 0;
            level_fixes += 1;
        }
        if (tag == "CONT" || tag == "CONC")
            && let Some((pl, parent)) = stack.last_mut()
            && *pl + 1 == level
        {
            if tag == "CONT" {
                parent.value.push('\n');
            }
            parent.value.push_str(&value);
            continue;
        }
        close_to(&mut stack, &mut records, level);
        stack.push((
            level,
            Node {
                xref,
                tag,
                value,
                children: Vec::new(),
            },
        ));
    }
    close_to(&mut stack, &mut records, 0);
    if bad_lines > 0 {
        warnings.push(super::with_examples(
            trn!("gedcom.bad_lines", bad_lines),
            &bad_examples,
            bad_lines,
        ));
    }
    if level_fixes > 0 {
        warnings.push(trn!("gedcom.level_fixes", level_fixes));
    }
    records
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tree_and_continuations() {
        let g = parse(
            b"0 HEAD\n1 CHAR UTF-8\n0 @I1@ INDI\n1 NAME Jan /Nov\xc3\xa1k/\n1 NOTE prvni\n2 CONT druhy\n2 CONC  radek\n0 TRLR\n",
        );
        assert_eq!(g.records.len(), 3);
        let indi = &g.records[1];
        assert_eq!(indi.xref.as_deref(), Some("I1"));
        assert_eq!(indi.value_of("NAME"), "Jan /Novák/");
        assert_eq!(indi.value_of("NOTE"), "prvni\ndruhy radek");
    }

    #[test]
    fn tolerates_bad_levels_and_indent() {
        let g = parse(b"0 @I1@ INDI\r\n   1 NAME A /B/\r\n3 GIVN A\r\n\r\nvolny text\r\n0 TRLR");
        let indi = &g.records[0];
        let name = indi.child("NAME").unwrap();
        assert_eq!(name.child("GIVN").unwrap().value, "A\nvolny text");
        assert_eq!(g.warnings.len(), 2);
    }

    /// Číslo řádku je stejné jako v textovém editoru, ať má soubor jakékoli konce řádků.
    #[test]
    fn bad_lines_are_listed() {
        let lines = [
            "0 HEAD",
            "",
            "0 @I1@ INDI",
            "1 NOTE Text",
            "a pak se odstěhovali do Brna, kde pracoval jako tkadlec",
            "  druhý ",
            "1 SEX M",
            "třetí",
            "čtvrtý",
            "pátý",
            "šestý",
            "sedmý",
            "0 TRLR",
        ];
        for end in ["\n", "\r\n", "\r"] {
            let g = parse(lines.join(end).as_bytes());
            assert_eq!(g.warnings.len(), 1);
            let shown: Vec<&str> = g.warnings[0].lines().collect();
            assert_eq!(
                shown[1..],
                [
                    "ř. 5: „a pak se odstěhovali do Brna, kde pracov…“",
                    "ř. 6: „druhý“",
                    "ř. 8: „třetí“",
                    "ř. 9: „čtvrtý“",
                    "ř. 10: „pátý“",
                    "… a 2 další",
                ],
                "{end:?}"
            );
        }
    }

    #[test]
    fn decodes_ansel() {
        // "Dvořák" v ANSEL: ř = 0xE9 + r, á = 0xE2 + a
        let g = parse(b"0 HEAD\n1 CHAR ANSEL\n0 @I1@ INDI\n1 NAME Anton\xe2in /Dvo\xe9r\xe2ak/\n");
        assert_eq!(g.encoding, "ANSEL");
        assert_eq!(g.records[1].value_of("NAME"), "Antonín /Dvořák/");
    }

    #[test]
    fn guesses_czech_ansi() {
        let (bytes, _, _) =
            WINDOWS_1250.encode("0 HEAD\n1 CHAR ANSI\n0 @I1@ INDI\n1 NAME Jiří /Šťastný/\n");
        let g = parse(&bytes);
        assert_eq!(g.encoding, "windows-1250");
        assert_eq!(g.records[1].value_of("NAME"), "Jiří /Šťastný/");
    }

    #[test]
    fn decodes_utf16_and_cp852() {
        let mut bytes = vec![0xFF, 0xFE];
        for u in "0 @I1@ INDI\n1 NAME Žofie /Malá/\n".encode_utf16() {
            bytes.extend(u.to_le_bytes());
        }
        assert_eq!(parse(&bytes).records[0].value_of("NAME"), "Žofie /Malá/");
        // Ž = 0xA6, á = 0xA0 v CP852
        let g = parse(b"0 HEAD\n1 CHAR IBMPC\n0 @I1@ INDI\n1 NAME \xa6ofie /Mal\xa0/\n");
        assert_eq!(g.records[1].value_of("NAME"), "Žofie /Malá/");
    }
}
