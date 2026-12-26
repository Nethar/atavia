//! Čitelné poznámky v GEDCOM 5.5.1 k údajům, pro které norma nemá značku: kdo křtil, kmotři,
//! svědci … a která událost je hlavní svého druhu. Jiné programy vlastní značky (`_OFFI` …)
//! přeskočí, poznámku ukážou. Při načtení se poznámky vytvořené exportem poznají a do popisu
//! události se nedostanou.

use std::collections::HashSet;

use super::parse::Node;
use crate::i18n::{Lang, language, lookup_in};
use crate::sources::SearchState;

/// Role u události v pořadí, v jakém jsou v souboru: (druh údaje, jméno).
type Role<'a> = (&'static str, &'a str);

/// Vlastní značka pod svědkem: řádek drží jedním textem víc lidí („Adam, Bohumil“ z Ancestry 1).
/// Bez ní je každý řádek jeden svědek i s čárkami.
pub(super) const JOINT: &str = "_JOINT";

/// Je údaj o svědcích společný text víc lidí (při exportu dostane značku [`JOINT`])?
pub(super) fn is_joint(kind: &str, value: &str) -> bool {
    kind == "witnesses" && !crate::witness::is_one(value)
}

/// Druh údaje pro svědka načteného z řádku `n`.
pub(super) fn witness_kind(n: &Node) -> &'static str {
    if n.value_of(JOINT).trim().eq_ignore_ascii_case("Y") {
        "witnesses"
    } else {
        "witness"
    }
}

/// Vztah v `ASSO`.`RELA` a jemu odpovídající druh údaje.
const RELATIONS: [(&str, &str); 5] = [
    ("godparent", "godparent"),
    ("officiant", "officiant"),
    ("witness", "witnesses"),
    ("midwife", "midwife"),
    ("last rites", "last_rites"),
];

fn role_label(lang: Lang, role: &str, event: &str) -> String {
    let own = format!("detail.{role}.{event}");
    let general = format!("detail.{role}");
    let label = lookup_in(lang, &[&own, &general]);
    let mut chars = label.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn roles_text(lang: Lang, event: &str, roles: &[Role<'_>]) -> String {
    let line = |role: &str, names: &str| {
        lookup_in(lang, &["gedcom.role_note"])
            .replace("{role}", &role_label(lang, role, event))
            .replace("{names}", names)
    };
    let mut lines: Vec<String> = roles
        .iter()
        .filter(|r| r.0 != "witnesses")
        .map(|(role, name)| line(role, name))
        .collect();
    let witnesses: Vec<&str> = roles
        .iter()
        .filter(|r| r.0 == "witnesses")
        .map(|r| r.1)
        .collect();
    match witnesses[..] {
        [] => {}
        [one] if crate::witness::is_one(one) => lines.push(line("witness", one)),
        _ => lines.push(line("witnesses", &crate::witness::join(&witnesses))),
    }
    lines.join("\n")
}

/// Poznámka s rolemi u události („Křtil: …“), `None`, když událost žádné nemá.
/// `details` jsou údaje události v pořadí exportu: (druh, jméno, je propojený s osobou).
pub(super) fn roles_note<'a>(
    event: &str,
    details: impl Iterator<Item = (&'a str, &'a str, bool)>,
) -> Option<String> {
    let mut roles: Vec<Role<'a>> = Vec::new();
    // svědci zadaní jen textem se zapisují až za ostatními rolemi
    let mut text_witnesses: Vec<Role<'a>> = Vec::new();
    for (kind, name, linked) in details {
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        match kind {
            "witness" | "witnesses" if linked => roles.push(("witnesses", name)),
            "witness" | "witnesses" => text_witnesses.push(("witnesses", name)),
            _ => {
                if let Some((_, role)) = RELATIONS.iter().find(|(_, r)| *r == kind) {
                    roles.push((role, name));
                }
            }
        }
    }
    roles.append(&mut text_witnesses);
    (!roles.is_empty()).then(|| roles_text(language(), event, &roles))
}

/// Role zapsaná v řádku pod událostí (vlastní značka, nebo `ASSO` s `_PHRASE`).
fn role_of(n: &Node) -> Option<Role<'_>> {
    let (role, name) = match n.tag.as_str() {
        "_GODP" => ("godparent", n.value.as_str()),
        "_OFFI" => ("officiant", n.value.as_str()),
        "_MIDW" => ("midwife", n.value.as_str()),
        "_LRIT" => ("last_rites", n.value.as_str()),
        "_WITN" => ("witnesses", n.value.as_str()),
        "ASSO" => {
            let rela = n.value_of("RELA").trim();
            let (_, role) = RELATIONS.iter().find(|(r, _)| *r == rela)?;
            (*role, n.value_of("_PHRASE"))
        }
        _ => return None,
    };
    let name = name.trim();
    (!name.is_empty()).then_some((role, name))
}

/// Pořadí poznámky s rolemi mezi řádky události, pokud ji vytvořil export. Export ji píše
/// před role, takže stejně znějící poznámka uživatele (za nimi) zůstane; jazyk exportu mohl
/// být jiný než současný. Stačí, když jsou v ní jen lidé, které uvádějí i značky: po přidání
/// kmotra nebo svědka do souboru poznámka z exportu dál říká jen část téhož.
fn roles_note_index(n: &Node, event: &str) -> Option<usize> {
    let first = n.children.iter().position(|c| role_of(c).is_some())?;
    let roles: Vec<Role<'_>> = n.children[first..].iter().filter_map(role_of).collect();
    n.children[..first].iter().position(|c| {
        c.tag == "NOTE"
            && Lang::ALL
                .iter()
                .any(|l| only_roles(*l, event, &roles, c.value.trim()))
    })
}

/// Má text jen řádky, které by z rolí `roles` vytvořil export?
fn only_roles(lang: Lang, event: &str, roles: &[Role<'_>], text: &str) -> bool {
    let expected = roles_text(lang, event, roles);
    if expected == text {
        return true;
    }
    let lines: HashSet<&str> = expected.lines().collect();
    // starší verze psaly „Svědci: …“ i u jediného člověka a lidi oddělovaly vždy čárkou
    let labels = ["witness", "witnesses"].map(|role| {
        lookup_in(lang, &["gedcom.role_note"])
            .replace("{role}", &role_label(lang, role, event))
            .replace("{names}", "")
    });
    let known: HashSet<&str> = roles
        .iter()
        .filter(|r| r.0 == "witnesses")
        .flat_map(|r| r.1.split([',', ';']))
        .map(str::trim)
        .collect();
    let witnesses = |line: &str| {
        labels
            .iter()
            .filter_map(|l| line.strip_prefix(l.trim()))
            .any(|names| names.split([',', ';']).all(|n| known.contains(n.trim())))
    };
    !text.is_empty()
        && text
            .lines()
            .map(str::trim)
            .all(|l| lines.contains(l) || witnesses(l))
}

fn primary_text(lang: Lang, event: &str) -> &'static str {
    let own = format!("gedcom.primary.{event}");
    lookup_in(lang, &[&own, "gedcom.primary"])
}

/// Poznámka u hlavní události, která není první svého druhu („★ Hlavní bydliště“).
pub(super) fn primary_note(event: &str) -> &'static str {
    primary_text(language(), event)
}

fn is_primary_note(n: &Node, event: &str) -> bool {
    n.tag == "NOTE"
        && Lang::ALL
            .iter()
            .any(|l| primary_text(*l, event) == n.value.trim())
}

/// Událost označená jako hlavní svého druhu: poznámkou z exportu, nebo `2 _PRIM Y`
/// (GEDCOM 7, jiné programy a starší soubory).
pub(super) fn marked_primary(n: &Node, event: &str) -> bool {
    matches!(
        n.value_of("_PRIM").trim().to_uppercase().as_str(),
        "Y" | "YES"
    ) || n.children.iter().any(|c| is_primary_note(c, event))
}

/// Poznámka o tom, co u události ověřit (viz export); není součástí popisu.
pub(super) fn is_verify_note(n: &Node) -> bool {
    n.children_with("_UNVERIFIED").next().is_some()
}

/// Poznámky události, které patří do jejího popisu (bez těch, které vytvořil export).
pub(super) fn own_notes<'a>(n: &'a Node, event: &str) -> Vec<&'a Node> {
    let roles = roles_note_index(n, event);
    n.children
        .iter()
        .enumerate()
        .filter(|(i, c)| {
            c.tag == "NOTE" && Some(*i) != roles && !is_verify_note(c) && !is_primary_note(c, event)
        })
        .map(|(_, c)| c)
        .collect()
}

/// Kniha v seznamu „Kde už jsem hledal“: název, prohledané roky nebo strany a výsledek.
pub(super) type Search<'a> = (&'a str, &'a str, SearchState);

fn searches_text(lang: Lang, searches: &[Search<'_>]) -> String {
    let mut lines = vec![lookup_in(lang, &["gedcom.searches"]).to_string()];
    lines.extend(searches.iter().map(|(title, extent, state)| {
        let book = [*title, *extent]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let state = match state {
            SearchState::NotFound => "gedcom.search_not_found",
            SearchState::Todo => "gedcom.search_todo",
        };
        lookup_in(lang, &["gedcom.search_line"])
            .replace("{state}", lookup_in(lang, &[state]))
            .replace("{book}", &book)
    }));
    lines.join("\n")
}

/// Poznámka u osoby se seznamem „Kde už jsem hledal“; vlastní značky `_SEARCH` jiné programy
/// přeskočí.
pub(super) fn searches_note(searches: &[Search<'_>]) -> String {
    searches_text(language(), searches)
}

/// Poznámka, kterou k seznamu `searches` vytvořil export (v kterémkoli jazyce programu). Stojí
/// před první značkou `_SEARCH`; poznámka, kterou uživatel změnil, zůstane.
pub(super) fn own_searches_note<'a>(person: &'a Node, searches: &[Search<'_>]) -> Option<&'a Node> {
    let first = person.children.iter().position(|c| c.tag == "_SEARCH")?;
    let expected: Vec<String> = Lang::ALL
        .iter()
        .map(|l| searches_text(*l, searches))
        .collect();
    person.children[..first].iter().find(|c| {
        c.tag == "NOTE"
            && expected.iter().any(|e| {
                // text se značkami HTML se při načtení čistí
                e == c.value.trim() || super::html::to_plain(e).is_some_and(|p| p == c.value.trim())
            })
    })
}
