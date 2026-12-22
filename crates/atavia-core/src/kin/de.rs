//! Pojmenování příbuzenských vztahů německy (Vater, Großonkel, Cousin 2. Grades,
//! Ehefrau des Onkels …).

use super::{BloodRel, Link, RelName};
use crate::model::Sex;

fn pick(sex: Sex, male: &str, female: &str, unknown: &str) -> String {
    match sex {
        Sex::Male => male,
        Sex::Female => female,
        Sex::Unknown => unknown,
    }
    .to_string()
}

/// Předpona „Ur“ n-krát: Urgroßvater, Ururgroßvater; od čtvrté „5-fach Ur…“.
fn ur(n: u32, word: &str) -> String {
    if n == 0 {
        return word.to_string();
    }
    let mut chars = word.chars();
    let lower = match chars.next() {
        Some(c) => c.to_lowercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    };
    if n <= 3 {
        format!("Ur{}{lower}", "ur".repeat(n as usize - 1))
    } else {
        format!("{n}-fach Ur{lower}")
    }
}

/// Název pokrevního příbuzného: podstatné jméno (skloňuje se) a nesklonný dovětek.
struct Noun {
    head: String,
    tail: String,
}

fn noun(head: String) -> Noun {
    Noun {
        head,
        tail: String::new(),
    }
}

fn blood_noun(ga: u32, gb: u32, sex: Sex, half: bool) -> Noun {
    match (ga, gb) {
        (0, 0) => noun("dieselbe Person".into()),
        (0, 1) => noun(pick(sex, "Sohn", "Tochter", "Kind")),
        (0, g) => noun(ur(g - 2, &pick(sex, "Enkel", "Enkelin", "Enkelkind"))),
        (1, 0) => noun(pick(sex, "Vater", "Mutter", "Elternteil")),
        (g, 0) => noun(ur(
            g - 2,
            &pick(sex, "Großvater", "Großmutter", "Großelternteil"),
        )),
        (1, 1) => noun(if half {
            pick(sex, "Halbbruder", "Halbschwester", "Halbgeschwister")
        } else {
            pick(sex, "Bruder", "Schwester", "Geschwister")
        }),
        (1, 2) => noun(pick(sex, "Neffe", "Nichte", "Neffe/Nichte")),
        (1, g) => noun(ur(
            g - 3,
            &pick(sex, "Großneffe", "Großnichte", "Großneffe/Großnichte"),
        )),
        (2, 1) => noun(pick(sex, "Onkel", "Tante", "Onkel/Tante")),
        (g, 1) => noun(ur(
            g - 3,
            &pick(sex, "Großonkel", "Großtante", "Großonkel/Großtante"),
        )),
        (a, b) => {
            let degree = a.min(b) - 1;
            let mut tail = String::new();
            if degree > 1 {
                tail.push_str(&format!(" {degree}. Grades"));
            }
            match a.abs_diff(b) {
                0 => {}
                1 => tail.push_str(", um eine Generation versetzt"),
                d => tail.push_str(&format!(", um {d} Generationen versetzt")),
            }
            Noun {
                head: pick(sex, "Cousin", "Cousine", "Cousin/Cousine"),
                tail,
            }
        }
    }
}

fn blood_name(ga: u32, gb: u32, sex: Sex, half: bool) -> String {
    let n = blood_noun(ga, gb, sex, half);
    format!("{}{}", n.head, n.tail)
}

/// Druhý pád s členem: „des Onkels“, „der Tante“, „des Neffen“.
fn genitive(n: &Noun, sex: Sex) -> String {
    if sex == Sex::Female {
        return format!("der {}{}", n.head, n.tail);
    }
    if n.head.contains('/') {
        return format!("von {}{}", n.head, n.tail);
    }
    let head = if n.head.ends_with('e') {
        format!("{}n", n.head)
    } else if n.head.ends_with("kind") || n.head.ends_with("Kind") {
        format!("{}es", n.head)
    } else if n.head.ends_with('s') {
        n.head.clone()
    } else {
        format!("{}s", n.head)
    };
    format!("des {head}{}", n.tail)
}

fn side(rel: &BloodRel) -> &'static str {
    match rel.side {
        Some(Sex::Male) => " väterlicherseits",
        Some(Sex::Female) => " mütterlicherseits",
        _ => "",
    }
}

fn partner_name(kind: &str, sex: Sex) -> String {
    match kind {
        "married" => pick(sex, "Ehemann", "Ehefrau", "Ehepartner"),
        "divorced" => pick(sex, "Ex-Ehemann", "Ex-Ehefrau", "Ex-Ehepartner"),
        _ => pick(sex, "Partner", "Partnerin", "Partner"),
    }
}

fn partner_genitive(kind: &str, sex: Sex) -> String {
    match (kind, sex) {
        ("married", Sex::Male) => "des Ehemanns",
        ("married", Sex::Female) => "der Ehefrau",
        ("married", _) => "des Ehepartners",
        ("divorced", Sex::Male) => "des Ex-Ehemanns",
        ("divorced", Sex::Female) => "der Ex-Ehefrau",
        ("divorced", _) => "des Ex-Ehepartners",
        (_, Sex::Female) => "der Partnerin",
        _ => "des Partners",
    }
    .to_string()
}

pub(super) fn name(rel: &RelName) -> String {
    match rel {
        RelName::Blood(b) => format!("{}{}", blood_name(b.ga, b.gb, b.sex, b.half), side(b)),
        RelName::Partner { kind, sex } => partner_name(kind, *sex),
        RelName::PartnersRelative {
            rel: b,
            partner_kind,
            partner_sex,
        } => match (b.ga, b.gb) {
            (1, 0) => pick(
                b.sex,
                "Schwiegervater",
                "Schwiegermutter",
                "Schwiegerelternteil",
            ),
            (1, 1) => pick(b.sex, "Schwager", "Schwägerin", "Schwager/Schwägerin"),
            (0, 1) => pick(b.sex, "Stiefsohn", "Stieftochter", "Stiefkind"),
            _ => format!(
                "{}{} {}",
                blood_name(b.ga, b.gb, b.sex, b.half),
                side(b),
                partner_genitive(partner_kind, *partner_sex)
            ),
        },
        RelName::RelativesPartner { rel: b, kind, sex } => match (b.ga, b.gb) {
            (0, 1) => pick(*sex, "Schwiegersohn", "Schwiegertochter", "Schwiegerkind"),
            (1, 1) => pick(*sex, "Schwager", "Schwägerin", "Schwager/Schwägerin"),
            (1, 0) => pick(*sex, "Stiefvater", "Stiefmutter", "Stiefelternteil"),
            _ => format!(
                "{} {}{}",
                partner_name(kind, *sex),
                genitive(&blood_noun(b.ga, b.gb, b.sex, b.half), b.sex),
                side(b)
            ),
        },
        RelName::Distant => "entfernter angeheirateter Verwandter".into(),
    }
}

pub(super) fn link(link: Link) -> String {
    match link {
        Link::Parent(sex) => pick(sex, "Vater", "Mutter", "Elternteil"),
        Link::Child(sex) => pick(sex, "Sohn", "Tochter", "Kind"),
        Link::Partner(kind, sex) => partner_name(kind, sex),
    }
}

/// „seine Mutter“, „ihr Sohn“: krok na cestě s přivlastněním předchozí osobě
/// (koncovka podle pohlaví osoby `sex`, o které se mluví).
pub(super) fn owned(label: &str, owner: Sex, sex: Sex) -> String {
    let stem = match owner {
        Sex::Male => "sein",
        Sex::Female => "ihr",
        Sex::Unknown => return label.to_string(),
    };
    let ending = if sex == Sex::Female { "e" } else { "" };
    format!("{stem}{ending} {label}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(blood_name(2, 2, Sex::Male, false), "Cousin");
        assert_eq!(blood_name(3, 3, Sex::Female, false), "Cousine 2. Grades");
        assert_eq!(
            blood_name(2, 3, Sex::Male, false),
            "Cousin, um eine Generation versetzt"
        );
        assert_eq!(blood_name(0, 2, Sex::Male, false), "Enkel");
        assert_eq!(blood_name(0, 4, Sex::Male, false), "Ururenkel");
        assert_eq!(blood_name(4, 0, Sex::Female, false), "Ururgroßmutter");
        assert_eq!(blood_name(7, 0, Sex::Male, false), "5-fach Urgroßvater");
        assert_eq!(blood_name(3, 1, Sex::Male, false), "Großonkel");
        assert_eq!(blood_name(4, 1, Sex::Female, false), "Urgroßtante");
        assert_eq!(blood_name(1, 3, Sex::Male, false), "Großneffe");
        assert_eq!(blood_name(1, 1, Sex::Female, true), "Halbschwester");
        let rel = BloodRel {
            ga: 2,
            gb: 1,
            sex: Sex::Male,
            half: false,
            side: Some(Sex::Male),
        };
        assert_eq!(
            name(&RelName::RelativesPartner {
                rel,
                kind: "married".into(),
                sex: Sex::Female
            }),
            "Ehefrau des Onkels väterlicherseits"
        );
        let nephew = BloodRel {
            ga: 1,
            gb: 2,
            sex: Sex::Male,
            half: false,
            side: None,
        };
        assert_eq!(
            name(&RelName::RelativesPartner {
                rel: nephew,
                kind: "married".into(),
                sex: Sex::Female
            }),
            "Ehefrau des Neffen"
        );
        let cousin = BloodRel {
            ga: 2,
            gb: 2,
            sex: Sex::Female,
            half: false,
            side: None,
        };
        assert_eq!(
            name(&RelName::PartnersRelative {
                rel: cousin,
                partner_kind: "married".into(),
                partner_sex: Sex::Female
            }),
            "Cousine der Ehefrau"
        );
    }

    #[test]
    fn owned_links() {
        assert_eq!(owned("Mutter", Sex::Male, Sex::Female), "seine Mutter");
        assert_eq!(owned("Sohn", Sex::Female, Sex::Male), "ihr Sohn");
        assert_eq!(owned("Kind", Sex::Male, Sex::Unknown), "sein Kind");
    }
}
