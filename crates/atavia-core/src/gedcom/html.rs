//! Čištění HTML z textů v souboru GEDCOM.
//!
//! Některé programy ukládají formátované poznámky se značkami (`<p>…</p>`, `<br>`)
//! a entitami (`&nbsp;`, `&aacute;`). Tady se z nich stane čistý text se zachovanými
//! odstavci a řádky. Běžný text, ve kterém je jen `<`, `>` nebo `&`, zůstane beze změny:
//! za značku se bere jen známý název se správně zapsanými atributy.

use super::parse::{GedFile, Node};

/// Řádky GEDCOM s delším textem, ve kterých se HTML hledá.
const TEXT_TAGS: &[&str] = &["NOTE", "SNOTE", "TEXT"];

/// Kolikrát nejvýš se rozkódují entity, než se v textu objeví značky.
const MAX_DECODE: usize = 3;

/// Vyčistí poznámky a přepisy v celém souboru. Vlastní export se nemění, aby se
/// rodokmen načetl přesně tak, jak byl uložen.
pub fn clean_file(file: &mut GedFile) {
    let own = file
        .head()
        .is_some_and(|h| h.value_of("SOUR").trim().eq_ignore_ascii_case("ATAVIA"));
    if !own {
        file.records.iter_mut().for_each(clean_node);
    }
}

fn clean_node(n: &mut Node) {
    if TEXT_TAGS.contains(&n.tag.as_str()) && n.pointer().is_none() {
        // GEDCOM 7 může druh textu uvést výslovně
        let mime = n.value_of("MIME").trim().to_ascii_lowercase();
        if mime != "text/plain"
            && let Some(text) = to_plain(&n.value)
        {
            n.value = text;
        }
    }
    // strana v prameni je jednořádkový údaj
    if n.tag == "PAGE"
        && let Some(text) = to_plain(&n.value)
    {
        let lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        n.value = lines.collect::<Vec<_>>().join(", ");
    }
    n.children.iter_mut().for_each(clean_node);
}

/// Čistý text z HTML; `None`, když v textu žádné HTML není.
pub fn to_plain(text: &str) -> Option<String> {
    if !text.contains(['<', '&']) {
        return None;
    }
    if let Some(plain) = render(text) {
        return Some(plain);
    }
    let decoded = decode_entities(text);
    if decoded == text {
        return None;
    }
    // Celé HTML zapsané entitami (`&lt;p&gt;…`), v přepisech z MyHeritage i vícekrát
    // (`&amp;lt;br&amp;gt;`). Když se značky neobjeví, stačí jedno rozkódování.
    let mut level = decoded.clone();
    for _ in 0..MAX_DECODE {
        if let Some(plain) = render(&level) {
            return Some(plain);
        }
        let next = decode_entities(&level);
        if next == level {
            break;
        }
        level = next;
    }
    Some(decoded)
}

/// Značky, které oddělují odstavce prázdným řádkem.
const PARAGRAPHS: &[&str] = &[
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "ul",
    "ol",
    "table",
    "blockquote",
    "pre",
];
/// Značky, které začínají nový řádek.
const LINES: &[&str] = &["br", "div", "li", "tr", "hr", "center"];
/// Ostatní známé značky; samy text nečlení.
const INLINE: &[&str] = &[
    "a", "b", "i", "u", "s", "em", "strong", "span", "font", "big", "small", "sub", "sup",
    "strike", "del", "ins", "code", "tt", "img", "html", "head", "body", "tbody", "thead", "td",
    "th", "o:p", "style", "script",
];

struct Tag<'a> {
    name: String,
    closing: bool,
    attrs: Vec<(String, &'a str)>,
    /// Délka zápisu značky v bajtech.
    len: usize,
}

impl Tag<'_> {
    fn attr(&self, name: &str) -> Option<&str> {
        let found = self.attrs.iter().find(|(n, _)| n == name);
        found.map(|(_, v)| v.trim()).filter(|v| !v.is_empty())
    }
}

/// Značka na začátku `s` (`<název atribut="…">`), jen když je zapsaná správně.
fn tag_at(s: &str) -> Option<Tag<'_>> {
    let body = s.strip_prefix('<')?;
    let (closing, body) = match body.strip_prefix('/') {
        Some(r) => (true, r),
        None => (false, body),
    };
    let end = body.find(|c: char| !c.is_ascii_alphanumeric() && c != ':')?;
    let name = body[..end].to_ascii_lowercase();
    let name_of = |list: &[&str]| list.contains(&name.as_str());
    if !(name_of(PARAGRAPHS) || name_of(LINES) || name_of(INLINE)) {
        return None;
    }
    let mut rest = &body[end..];
    let mut attrs = Vec::new();
    loop {
        let trimmed = rest.trim_start();
        let after = trimmed.strip_prefix('/').unwrap_or(trimmed);
        if let Some(r) = after.strip_prefix('>') {
            return Some(Tag {
                name,
                closing,
                attrs,
                len: s.len() - r.len(),
            });
        }
        // Atribut musí mít hodnotu, jinak by se za značku vzalo i „a <b nebo c> d“.
        let end = trimmed.find(|c: char| !c.is_ascii_alphanumeric() && !"-_:".contains(c))?;
        if end == 0 || closing {
            return None;
        }
        let value = trimmed[end..].trim_start().strip_prefix('=')?.trim_start();
        let quote = value.chars().next()?;
        let (value, next) = if quote == '"' || quote == '\'' {
            value[1..].split_once(quote)?
        } else {
            value.split_at(value.find(|c: char| c.is_whitespace() || c == '>')?)
        };
        attrs.push((trimmed[..end].to_ascii_lowercase(), value));
        rest = next;
    }
}

/// Značka na začátku `s`, která v textu opravdu něco formátuje. Samotné `<b>` bez
/// konce může být obyčejný text, proto u něj musí následovat i `</b>`.
fn markup_at(s: &str) -> Option<Tag<'_>> {
    let tag = tag_at(s)?;
    let needs_end = INLINE.contains(&tag.name.as_str()) && !tag.closing && tag.attrs.is_empty();
    (!needs_end || find_end(&s[tag.len..], &tag.name).is_some()).then_some(tag)
}

/// Místo, kde v `s` začíná `</name>`.
fn find_end(s: &str, name: &str) -> Option<usize> {
    s.match_indices("</")
        .map(|(i, _)| i)
        .find(|&i| tag_at(&s[i..]).is_some_and(|t| t.name == name))
}

/// Skládaný text: mezery a konce řádků se slučují jako v prohlížeči.
#[derive(Default)]
struct Out {
    text: String,
    /// Kolik konců řádku má předcházet dalšímu textu (nejvýš 2 = prázdný řádek).
    breaks: usize,
    space: bool,
}

impl Out {
    fn break_line(&mut self, count: usize) {
        self.breaks = self.breaks.max(count);
        self.space = false;
    }

    fn push(&mut self, c: char) {
        if c.is_whitespace() {
            self.space = true;
            return;
        }
        if !self.text.is_empty() {
            if self.breaks > 0 {
                self.text.extend(std::iter::repeat_n('\n', self.breaks));
            } else if self.space {
                self.text.push(' ');
            }
        }
        self.breaks = 0;
        self.space = false;
        self.text.push(c);
    }

    fn push_text(&mut self, raw: &str) {
        let mut blank = false;
        for (i, line) in raw.split('\n').enumerate() {
            if i > 0 {
                // hned za `<br>` nebo `</p>` už další konec řádku nic nepřidá
                self.break_line(if blank { 2 } else { 1 });
            }
            blank = i > 0 && line.trim().is_empty();
            decode_entities(line).chars().for_each(|c| self.push(c));
        }
    }
}

/// Převede HTML na text; `None`, když v něm není žádná značka.
fn render(html: &str) -> Option<String> {
    let mut out = Out::default();
    let mut found = false;
    // odkazy: adresa a místo, kde začíná jejich text
    let mut links: Vec<(String, usize)> = Vec::new();
    let mut plain_from = 0;
    let mut pos = 0;
    // `<br>` hned za `<br>` je prázdný řádek
    let mut after_br = false;
    while let Some(i) = html[pos..].find('<').map(|i| pos + i) {
        if html[i..].starts_with("<!--")
            && let Some(end) = html[i..].find("-->")
        {
            out.push_text(&html[plain_from..i]);
            pos = i + end + 3;
            plain_from = pos;
            continue;
        }
        let Some(tag) = markup_at(&html[i..]) else {
            pos = i + 1;
            continue;
        };
        found = true;
        let before = &html[plain_from..i];
        after_br &= before.chars().all(char::is_whitespace);
        out.push_text(before);
        pos = i + tag.len;
        let name = tag.name.as_str();
        if PARAGRAPHS.contains(&name) {
            out.break_line(2);
        } else if name == "br" {
            out.break_line(if after_br { 2 } else { 1 });
        } else if LINES.contains(&name) {
            out.break_line(1);
        }
        after_br = name == "br";
        match (name, tag.closing) {
            ("li", false) => "- ".chars().for_each(|c| out.push(c)),
            ("td" | "th", _) => out.space = true,
            ("style" | "script", false) => {
                pos += find_end(&html[pos..], name).unwrap_or(0);
            }
            ("img", _) => {
                if let Some(alt) = tag.attr("alt").or_else(|| tag.attr("src").filter(is_web)) {
                    out.push_text(alt);
                }
            }
            ("a", false) => links.push((
                decode_entities(tag.attr("href").unwrap_or("")),
                out.text.len(),
            )),
            ("a", true) => {
                if let Some((href, from)) = links.pop() {
                    let href = href.strip_prefix("mailto:").unwrap_or(&href);
                    let shown = out.text[from..].trim();
                    let known = shown.contains(href.trim_end_matches('/'))
                        || (shown.contains('.') && href.contains(shown));
                    if !known && (is_web(&href) || href.contains('@')) {
                        if shown.is_empty() {
                            out.push_text(href);
                        } else {
                            out.push_text(&format!(" ({href})"));
                        }
                    }
                }
            }
            _ => {}
        }
        plain_from = pos;
    }
    out.push_text(&html[plain_from..]);
    found.then_some(out.text)
}

fn is_web(url: &&str) -> bool {
    url.starts_with("http://") || url.starts_with("https://") || url.starts_with("www.")
}

/// Nahradí známé entity (`&nbsp;`, `&aacute;`, `&#345;`); ostatní `&` nechá být.
fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let entity = rest[1..]
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '#')
            .filter(|&end| rest[1 + end..].starts_with(';'))
            .and_then(|end| Some((entity(&rest[1..1 + end])?, end + 2)));
        match entity {
            Some((c, len)) => {
                match c {
                    // neviditelné znaky pro zalomení a dělení slov
                    '\u{ad}' | '\u{200b}'..='\u{200d}' => {}
                    '\u{a0}' | '\u{2002}' | '\u{2003}' | '\u{2009}' => out.push(' '),
                    c => out.push(c),
                }
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    let Some(number) = name.strip_prefix('#') else {
        return ENTITIES.iter().find(|(n, _)| *n == name).map(|(_, c)| *c);
    };
    let code = match number.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
        None => number.parse().ok()?,
    };
    if (0x80..0xa0).contains(&code) {
        // čísla znaků podle windows-1252, jak je čtou prohlížeče
        let byte = [code as u8];
        return encoding_rs::WINDOWS_1252.decode(&byte).0.chars().next();
    }
    char::from_u32(code).filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
}

/// Pojmenované entity: latinka s diakritikou a běžná interpunkce.
#[rustfmt::skip]
const ENTITIES: &[(&str, char)] = &[
    ("quot", '\u{22}'),
    ("amp", '\u{26}'),
    ("apos", '\u{27}'),
    ("lt", '\u{3c}'),
    ("gt", '\u{3e}'),
    ("nbsp", '\u{a0}'),
    ("iexcl", '\u{a1}'),
    ("cent", '\u{a2}'),
    ("pound", '\u{a3}'),
    ("curren", '\u{a4}'),
    ("yen", '\u{a5}'),
    ("brvbar", '\u{a6}'),
    ("sect", '\u{a7}'),
    ("uml", '\u{a8}'),
    ("copy", '\u{a9}'),
    ("ordf", '\u{aa}'),
    ("laquo", '\u{ab}'),
    ("not", '\u{ac}'),
    ("shy", '\u{ad}'),
    ("reg", '\u{ae}'),
    ("macr", '\u{af}'),
    ("deg", '\u{b0}'),
    ("plusmn", '\u{b1}'),
    ("sup2", '\u{b2}'),
    ("sup3", '\u{b3}'),
    ("acute", '\u{b4}'),
    ("micro", '\u{b5}'),
    ("para", '\u{b6}'),
    ("middot", '\u{b7}'),
    ("cedil", '\u{b8}'),
    ("sup1", '\u{b9}'),
    ("ordm", '\u{ba}'),
    ("raquo", '\u{bb}'),
    ("frac14", '\u{bc}'),
    ("frac12", '\u{bd}'),
    ("frac34", '\u{be}'),
    ("iquest", '\u{bf}'),
    ("Agrave", '\u{c0}'),
    ("Aacute", '\u{c1}'),
    ("Acirc", '\u{c2}'),
    ("Atilde", '\u{c3}'),
    ("Auml", '\u{c4}'),
    ("Aring", '\u{c5}'),
    ("AElig", '\u{c6}'),
    ("Ccedil", '\u{c7}'),
    ("Egrave", '\u{c8}'),
    ("Eacute", '\u{c9}'),
    ("Ecirc", '\u{ca}'),
    ("Euml", '\u{cb}'),
    ("Igrave", '\u{cc}'),
    ("Iacute", '\u{cd}'),
    ("Icirc", '\u{ce}'),
    ("Iuml", '\u{cf}'),
    ("ETH", '\u{d0}'),
    ("Ntilde", '\u{d1}'),
    ("Ograve", '\u{d2}'),
    ("Oacute", '\u{d3}'),
    ("Ocirc", '\u{d4}'),
    ("Otilde", '\u{d5}'),
    ("Ouml", '\u{d6}'),
    ("times", '\u{d7}'),
    ("Oslash", '\u{d8}'),
    ("Ugrave", '\u{d9}'),
    ("Uacute", '\u{da}'),
    ("Ucirc", '\u{db}'),
    ("Uuml", '\u{dc}'),
    ("Yacute", '\u{dd}'),
    ("THORN", '\u{de}'),
    ("szlig", '\u{df}'),
    ("agrave", '\u{e0}'),
    ("aacute", '\u{e1}'),
    ("acirc", '\u{e2}'),
    ("atilde", '\u{e3}'),
    ("auml", '\u{e4}'),
    ("aring", '\u{e5}'),
    ("aelig", '\u{e6}'),
    ("ccedil", '\u{e7}'),
    ("egrave", '\u{e8}'),
    ("eacute", '\u{e9}'),
    ("ecirc", '\u{ea}'),
    ("euml", '\u{eb}'),
    ("igrave", '\u{ec}'),
    ("iacute", '\u{ed}'),
    ("icirc", '\u{ee}'),
    ("iuml", '\u{ef}'),
    ("eth", '\u{f0}'),
    ("ntilde", '\u{f1}'),
    ("ograve", '\u{f2}'),
    ("oacute", '\u{f3}'),
    ("ocirc", '\u{f4}'),
    ("otilde", '\u{f5}'),
    ("ouml", '\u{f6}'),
    ("divide", '\u{f7}'),
    ("oslash", '\u{f8}'),
    ("ugrave", '\u{f9}'),
    ("uacute", '\u{fa}'),
    ("ucirc", '\u{fb}'),
    ("uuml", '\u{fc}'),
    ("yacute", '\u{fd}'),
    ("thorn", '\u{fe}'),
    ("yuml", '\u{ff}'),
    ("Amacr", '\u{100}'),
    ("amacr", '\u{101}'),
    ("Abreve", '\u{102}'),
    ("abreve", '\u{103}'),
    ("Aogon", '\u{104}'),
    ("aogon", '\u{105}'),
    ("Cacute", '\u{106}'),
    ("cacute", '\u{107}'),
    ("Ccirc", '\u{108}'),
    ("ccirc", '\u{109}'),
    ("Cdot", '\u{10a}'),
    ("cdot", '\u{10b}'),
    ("Ccaron", '\u{10c}'),
    ("ccaron", '\u{10d}'),
    ("Dcaron", '\u{10e}'),
    ("dcaron", '\u{10f}'),
    ("Dstrok", '\u{110}'),
    ("dstrok", '\u{111}'),
    ("Emacr", '\u{112}'),
    ("emacr", '\u{113}'),
    ("Edot", '\u{116}'),
    ("edot", '\u{117}'),
    ("Eogon", '\u{118}'),
    ("eogon", '\u{119}'),
    ("Ecaron", '\u{11a}'),
    ("ecaron", '\u{11b}'),
    ("Gcirc", '\u{11c}'),
    ("gcirc", '\u{11d}'),
    ("Gbreve", '\u{11e}'),
    ("gbreve", '\u{11f}'),
    ("Gdot", '\u{120}'),
    ("gdot", '\u{121}'),
    ("Gcedil", '\u{122}'),
    ("Hcirc", '\u{124}'),
    ("hcirc", '\u{125}'),
    ("Hstrok", '\u{126}'),
    ("hstrok", '\u{127}'),
    ("Itilde", '\u{128}'),
    ("itilde", '\u{129}'),
    ("Imacr", '\u{12a}'),
    ("imacr", '\u{12b}'),
    ("Iogon", '\u{12e}'),
    ("iogon", '\u{12f}'),
    ("Idot", '\u{130}'),
    ("imath", '\u{131}'),
    ("IJlig", '\u{132}'),
    ("ijlig", '\u{133}'),
    ("Jcirc", '\u{134}'),
    ("jcirc", '\u{135}'),
    ("Kcedil", '\u{136}'),
    ("kcedil", '\u{137}'),
    ("kgreen", '\u{138}'),
    ("Lacute", '\u{139}'),
    ("lacute", '\u{13a}'),
    ("Lcedil", '\u{13b}'),
    ("lcedil", '\u{13c}'),
    ("Lcaron", '\u{13d}'),
    ("lcaron", '\u{13e}'),
    ("Lmidot", '\u{13f}'),
    ("lmidot", '\u{140}'),
    ("Lstrok", '\u{141}'),
    ("lstrok", '\u{142}'),
    ("Nacute", '\u{143}'),
    ("nacute", '\u{144}'),
    ("Ncedil", '\u{145}'),
    ("ncedil", '\u{146}'),
    ("Ncaron", '\u{147}'),
    ("ncaron", '\u{148}'),
    ("napos", '\u{149}'),
    ("ENG", '\u{14a}'),
    ("eng", '\u{14b}'),
    ("Omacr", '\u{14c}'),
    ("omacr", '\u{14d}'),
    ("Odblac", '\u{150}'),
    ("odblac", '\u{151}'),
    ("OElig", '\u{152}'),
    ("oelig", '\u{153}'),
    ("Racute", '\u{154}'),
    ("racute", '\u{155}'),
    ("Rcedil", '\u{156}'),
    ("rcedil", '\u{157}'),
    ("Rcaron", '\u{158}'),
    ("rcaron", '\u{159}'),
    ("Sacute", '\u{15a}'),
    ("sacute", '\u{15b}'),
    ("Scirc", '\u{15c}'),
    ("scirc", '\u{15d}'),
    ("Scedil", '\u{15e}'),
    ("scedil", '\u{15f}'),
    ("Scaron", '\u{160}'),
    ("scaron", '\u{161}'),
    ("Tcedil", '\u{162}'),
    ("tcedil", '\u{163}'),
    ("Tcaron", '\u{164}'),
    ("tcaron", '\u{165}'),
    ("Tstrok", '\u{166}'),
    ("tstrok", '\u{167}'),
    ("Utilde", '\u{168}'),
    ("utilde", '\u{169}'),
    ("Umacr", '\u{16a}'),
    ("umacr", '\u{16b}'),
    ("Ubreve", '\u{16c}'),
    ("ubreve", '\u{16d}'),
    ("Uring", '\u{16e}'),
    ("uring", '\u{16f}'),
    ("Udblac", '\u{170}'),
    ("udblac", '\u{171}'),
    ("Uogon", '\u{172}'),
    ("uogon", '\u{173}'),
    ("Wcirc", '\u{174}'),
    ("wcirc", '\u{175}'),
    ("Ycirc", '\u{176}'),
    ("ycirc", '\u{177}'),
    ("Yuml", '\u{178}'),
    ("Zacute", '\u{179}'),
    ("zacute", '\u{17a}'),
    ("Zdot", '\u{17b}'),
    ("zdot", '\u{17c}'),
    ("Zcaron", '\u{17d}'),
    ("zcaron", '\u{17e}'),
    ("ensp", '\u{2002}'),
    ("emsp", '\u{2003}'),
    ("thinsp", '\u{2009}'),
    ("zwnj", '\u{200c}'),
    ("zwj", '\u{200d}'),
    ("ndash", '\u{2013}'),
    ("mdash", '\u{2014}'),
    ("lsquo", '\u{2018}'),
    ("rsquo", '\u{2019}'),
    ("sbquo", '\u{201a}'),
    ("ldquo", '\u{201c}'),
    ("rdquo", '\u{201d}'),
    ("bdquo", '\u{201e}'),
    ("dagger", '\u{2020}'),
    ("Dagger", '\u{2021}'),
    ("bull", '\u{2022}'),
    ("hellip", '\u{2026}'),
    ("permil", '\u{2030}'),
    ("prime", '\u{2032}'),
    ("Prime", '\u{2033}'),
    ("lsaquo", '\u{2039}'),
    ("rsaquo", '\u{203a}'),
    ("euro", '\u{20ac}'),
    ("trade", '\u{2122}'),
    ("larr", '\u{2190}'),
    ("rarr", '\u{2192}'),
    ("minus", '\u{2212}'),
    ("asymp", '\u{2248}'),
    ("ne", '\u{2260}'),
    ("le", '\u{2264}'),
    ("ge", '\u{2265}'),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn plain(html: &str, text: &str) {
        assert_eq!(to_plain(html).as_deref(), Some(text), "{html}");
    }

    #[test]
    fn keeps_paragraphs_and_lines() {
        plain(
            "<p>Narozen v&nbsp;Brn&#283;.</p>\n<p>Druh&yacute; <b>odstavec</b><br />nov\u{fd} \u{159}\u{e1}dek</p>",
            "Narozen v Brn\u{11b}.\n\nDruh\u{fd} odstavec\nnov\u{fd} \u{159}\u{e1}dek",
        );
        plain("<div>a</div><div>b</div>", "a\nb");
        plain("a<br>b<br><br>c<BR/>\nd", "a\nb\n\nc\nd");
        plain("<p>a</p><p>&nbsp;</p><p>b</p>", "a\n\nb");
        plain("<ul><li>a</li><li>b</li></ul>", "- a\n- b");
        plain("a\nb <i>c</i>", "a\nb c");
        plain("<b>a</b>\n\nb", "a\n\nb");
    }

    #[test]
    fn drops_formatting_and_keeps_links() {
        plain(
            "<span style=\"font-family: 'Arial'; color:#000\">a  <font size=2>b</font></span><!-- x --><o:p></o:p>",
            "a b",
        );
        plain(
            "<a href=\"https://example.com/?a=1&amp;b=2\" target=\"_blank\">matrika</a>",
            "matrika (https://example.com/?a=1&b=2)",
        );
        plain(
            "<a href=\"https://example.com/\">example.com</a> <a href=\"mailto:a@example.com\">a@example.com</a>",
            "example.com a@example.com",
        );
        plain("<style>p { x: y }</style><p>a</p>", "a");
    }

    #[test]
    fn decodes_entities_once() {
        plain("R&amp;B, 3 &lt; 5", "R&B, 3 < 5");
        plain("&lt;p&gt;a&lt;/p&gt;&lt;p&gt;b&lt;/p&gt;", "a\n\nb");
        plain("<p>&amp;lt; &#150;</p>", "&lt; \u{2013}");
        plain("<p>3 < 5 & 7 > 6</p>", "3 < 5 & 7 > 6");
    }

    #[test]
    fn decodes_repeatedly_only_to_reach_markup() {
        plain("a&amp;lt;br&amp;gt;b &amp;amp; c", "a\nb & c");
        plain("a&amp;amp;lt;br&amp;amp;gt;b", "a\nb");
        plain("&amp;lt;p&amp;gt;a&amp;lt;/p&amp;gt;b", "a\n\nb");
        // bez známých značek se rozkóduje jen jednou
        plain("3 &amp;lt; 5", "3 &lt; 5");
        plain("&amp;lt;nic&amp;gt;", "&lt;nic&gt;");
    }

    #[test]
    fn leaves_ordinary_text_alone() {
        for text in [
            "Nov\u{e1}k & syn,  1850 < 1860 > 1840",
            "Jan <jan@example.com>",
            "a <b nebo c> d",
            "mo\u{17e}n\u{e1} <b>, mo\u{17e}n\u{e1} <i>",
            "<nezn\u{e1}m\u{fd}> <?> <3 <",
            "https://example.com/?a=1&copy=2&lt",
            "&neznama; &; &#0; &#xD800;",
            "dva\n\n\n  \u{159}\u{e1}dky",
        ] {
            assert_eq!(to_plain(text), None, "{text}");
        }
    }
}
