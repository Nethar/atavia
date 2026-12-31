//! Pomůcky pro psaní HTML: escapování, popisky, odkazy na osoby a rámec stránky.

use std::fmt::Write;

use crate::card::{CardEvent, PersonRef};
use crate::model::{PersonId, Sex};

use super::model::Person;
use super::{MapProvider, SiteOptions};

/// Escapování textu pro HTML (text i hodnoty atributů).
pub(crate) fn h(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Víceřádkový text jako odstavce.
pub(crate) fn paragraphs(s: &str) -> String {
    s.split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| format!("<p>{}</p>", h(p).replace('\n', "<br>")))
        .collect()
}

/// Kódování části adresy URL (pro odkazy do map).
pub(crate) fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

pub(crate) fn person_url(id: PersonId) -> String {
    format!("osoba-{id}.html")
}

pub(crate) fn family_url(id: i64) -> String {
    format!("svazek-{id}.html")
}

pub(crate) fn media_page_url(id: i64) -> String {
    format!("medium-{id}.html")
}

pub(crate) fn event_label(kind: &str) -> String {
    match crate::i18n::text_opt(&format!("event.{kind}")) {
        Some(t) => t.to_string(),
        None => capitalize(kind),
    }
}

/// Název údaje u události; oddávající se u křtu a pohřbu jmenuje jinak (křtil, pohřbil).
pub(crate) fn detail_label(kind: &str, event: &str) -> String {
    crate::i18n::text_opt(&format!("detail.{kind}.{event}"))
        .or_else(|| crate::i18n::text_opt(&format!("detail.{kind}")))
        .map_or_else(|| kind.to_string(), str::to_string)
}

pub(crate) fn attribute_label(kind: &str, label: Option<&str>) -> String {
    if let Some(l) = label.filter(|l| !l.trim().is_empty()) {
        return l.to_string();
    }
    if let Some(n) = kind.strip_prefix("custom") {
        return tr!("attr.custom", n = n);
    }
    match crate::i18n::text_opt(&format!("attr.{kind}")) {
        Some(t) => t.to_string(),
        None => capitalize(kind),
    }
}

pub(crate) fn union_label(kind: &str) -> &'static str {
    crate::i18n::text(match kind {
        "married" => "union.married",
        "divorced" => "union.divorced",
        _ => "union.partners",
    })
}

/// „adoptivní otec“, „nevlastní matka“ …; `None` u vlastního rodiče.
pub(crate) fn parent_label(relation: &str, sex: crate::model::Sex) -> Option<&'static str> {
    let key = match relation {
        "adopted" => "parent.adopted",
        "step" => "parent.step",
        "foster" => "parent.foster",
        _ => return None,
    };
    Some(crate::i18n::text_sex(key, Some(sex)))
}

pub(crate) fn relation_label(kind: &str) -> &'static str {
    crate::i18n::text(match kind {
        "adopted" => "parents.adopted",
        "step" => "parents.step",
        "foster" => "parents.foster",
        _ => "parents.birth",
    })
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// Rodová podoba slova.
pub(crate) fn sex_class(sex: Sex) -> &'static str {
    match sex {
        Sex::Male => "m",
        Sex::Female => "f",
        Sex::Unknown => "u",
    }
}

/// Roky života pro seznamy: „1900–1970“, „* 1900“, „† 1970“.
pub(crate) fn years(birth: Option<&str>, death: Option<&str>) -> String {
    let y = |t: Option<&str>| t.and_then(crate::date::GenDate::shown_year);
    match (y(birth), y(death)) {
        (Some(b), Some(d)) => crate::date::GenDate::year_span(&b, &d),
        (Some(b), None) => format!("* {b}"),
        (None, Some(d)) => format!("† {d}"),
        (None, None) if death.is_some() => "†".into(),
        _ => String::new(),
    }
}

pub(crate) fn ref_years(r: &PersonRef) -> String {
    years(r.birth.as_deref(), r.death.as_deref())
}

/// Odkaz na osobu se jménem a roky.
pub(crate) fn person_link(r: &PersonRef) -> String {
    let y = ref_years(r);
    let link = person_name_link(r);
    if y.is_empty() {
        link
    } else {
        format!(r#"{link} <span class="years">{}</span>"#, h(&y))
    }
}

/// Odkaz na osobu jen se jménem.
pub(crate) fn person_name_link(r: &PersonRef) -> String {
    let name = if r.name.trim().is_empty() {
        crate::i18n::text("common.no_name")
    } else {
        &r.name
    };
    format!(
        r#"<a class="person {}" href="{}">{}</a>"#,
        sex_class(r.sex),
        person_url(r.id),
        h(name)
    )
}

/// Odkaz na hledání místa v mapě.
pub(crate) fn map_link(place: &str, coords: Option<(f64, f64)>, provider: MapProvider) -> String {
    let q = url_encode(place);
    let url = match (provider, coords) {
        (MapProvider::None, _) => return String::new(),
        (MapProvider::MapyCz, Some((lat, lon))) => {
            format!("https://mapy.com/fnc/v1/showmap?center={lon:.5},{lat:.5}&zoom=13&marker=true")
        }
        (MapProvider::Google, Some((lat, lon))) => {
            format!("https://www.google.com/maps/search/?api=1&query={lat:.5},{lon:.5}")
        }
        (MapProvider::OpenStreetMap, Some((lat, lon))) => format!(
            "https://www.openstreetmap.org/?mlat={lat:.5}&mlon={lon:.5}#map=13/{lat:.5}/{lon:.5}"
        ),
        (MapProvider::MapyCz, None) => format!("https://mapy.com/fnc/v1/search?query={q}"),
        (MapProvider::Google, None) => {
            format!("https://www.google.com/maps/search/?api=1&query={q}")
        }
        (MapProvider::OpenStreetMap, None) => {
            format!("https://www.openstreetmap.org/search?query={q}")
        }
    };
    format!(
        r#" <a class="map" href="{}" target="_blank" rel="noopener" title="{}">{}</a>"#,
        h(&url),
        h(&tr!("web.map_title")),
        h(&tr!("web.map"))
    )
}

/// Datum a místo události v jednom textu („3. 4. 1900, Tábor“).
pub(crate) fn date_place(e: &CardEvent) -> String {
    [e.date.trim(), e.place.trim()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Celé jméno s tituly.
pub(crate) fn full_name(p: &Person) -> String {
    let name = p
        .card
        .names
        .iter()
        .find(|n| n.kind == crate::model::NameKind::Primary)
        .or(p.card.names.first());
    let base = if p.card.person.name.trim().is_empty() {
        tr!("common.no_name")
    } else {
        p.card.person.name.clone()
    };
    match name {
        Some(n) => {
            let mut s = String::new();
            if !n.prefix_title.trim().is_empty() {
                s.push_str(n.prefix_title.trim());
                s.push(' ');
            }
            s.push_str(&base);
            if !n.suffix_title.trim().is_empty() {
                s.push_str(", ");
                s.push_str(n.suffix_title.trim());
            }
            s
        }
        None => base,
    }
}

/// Položka hlavní nabídky.
pub(crate) struct NavItem {
    pub href: &'static str,
    pub label: &'static str,
}

/// Spodní lišta na mobilu: `path` je adresa stránky, `current` položka nabídky, pod kterou patří.
/// „Více“ rozbalí nabídku; bez skriptů vede na dlaždice částí webu na úvodní stránce.
pub(crate) fn dock(nav: &[NavItem], path: &str, current: &str) -> String {
    let tree = match path
        .strip_prefix("osoba-")
        .and_then(|p| p.strip_suffix(".html"))
    {
        Some(id) => format!("strom.html#{id}"),
        None => "strom.html".into(),
    };
    let has = |href: &str| nav.iter().any(|n| n.href == href);
    let mut items = vec![
        ("home", "index.html", "web.nav.home"),
        ("find", "hledani.html", "web.search"),
    ];
    if has("strom.html") {
        items.push(("tree", &tree, "web.nav.tree"));
    }
    items.push(("people", "osoby.html", "web.nav.people"));
    if nav.len() > 1 {
        items.push(("more", "index.html#casti", "web.nav.more"));
    }
    let here = if path == "index.html" || path == "hledani.html" {
        path
    } else {
        current
    };
    let known = items.iter().any(|(_, href, _)| page_of(href) == here);
    let mut s = String::from(r#"<nav class="dock">"#);
    for (kind, href, label) in &items {
        let on = if *kind == "more" {
            !known
        } else {
            page_of(href) == here
        };
        let _ = write!(
            s,
            r#"<a class="to-{kind}" href="{href}"{}>{}</a>"#,
            if on { r#" aria-current="page""# } else { "" },
            h(crate::i18n::text(label))
        );
    }
    s.push_str("</nav>");
    s
}

fn page_of(href: &str) -> &str {
    href.split('#').next().unwrap_or(href)
}

/// Rámec stránky: hlavička s nabídkou a hledáním, obsah, patička.
pub(crate) fn page(
    options: &SiteOptions,
    nav: &[NavItem],
    current: &str,
    title: &str,
    body_class: &str,
    content: &str,
    dock: &str,
) -> String {
    let site = h(&options.title);
    let full_title = if title.is_empty() || title == options.title {
        site.clone()
    } else {
        format!("{} – {site}", h(title))
    };
    let mut menu = String::new();
    for item in nav {
        let _ = write!(
            menu,
            r#"<a href="{}"{}>{}</a>"#,
            item.href,
            if item.href == current {
                r#" aria-current="page""#
            } else {
                ""
            },
            item.label
        );
    }
    let footer_author = if options.author.trim().is_empty() {
        String::new()
    } else {
        format!("{} · ", h(options.author.trim()))
    };
    format!(
        r##"<!DOCTYPE html>
<html lang="{lang}" data-theme="{theme}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="generator" content="Atavia 2">
<title>{full_title}</title>
<meta property="og:title" content="{full_title}">
<link rel="stylesheet" href="assets/style.css">
{icon}
<script src="assets/data.js" defer></script>
<script src="assets/app.js" defer></script>
</head>
<body class="{body_class}">
<a class="skip" href="#obsah">{skip}</a>
<header class="top">
  <a class="brand" href="index.html">{site}</a>
  <nav class="menu" aria-label="{menu_label}">{menu}</nav>
  <form class="search" role="search" action="hledani.html">
    <input type="search" name="q" placeholder="{search}…" aria-label="{search}" autocomplete="off">
    <div class="results" hidden></div>
  </form>
</header>
<main id="obsah">
{content}
</main>
<footer class="bottom">
  <span>{footer_author}{state}</span>
  <span>{made_with}</span>
  <button class="print" onclick="window.print()">{print}</button>
</footer>
{dock}
</body>
</html>
"##,
        icon = super::ICON_LINK,
        theme = options.theme.code(),
        lang = crate::i18n::language().code(),
        skip = h(&tr!("web.skip_to_content")),
        menu_label = h(&tr!("web.menu")),
        search = h(&tr!("web.search_person")),
        state = tr!("web.state_as_of", date = h(&options.date_text)),
        made_with = tr!(
            "web.made_with",
            program = r#"<a href="https://atavia.nethar.cz/">Atavia 2</a>"#
        ),
        print = h(&tr!("web.print")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escaping_and_urls() {
        assert_eq!(
            h("<a href=\"x\">&'"),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;"
        );
        assert_eq!(url_encode("Nové Město n. M."), "Nov%C3%A9+M%C4%9Bsto+n.+M.");
        assert_eq!(years(Some("3.4.1900"), Some("1970")), "1900–1970");
        assert_eq!(years(Some("asi 1900"), None), "* 1900");
        assert_eq!(years(None, Some("")), "†");
        assert_eq!(paragraphs("a\nb\n\nc<"), "<p>a<br>b</p><p>c&lt;</p>");
    }
}
