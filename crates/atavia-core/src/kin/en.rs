//! Pojmenování příbuzenských vztahů anglicky (father, great-uncle,
//! second cousin once removed, wife's cousin …).

use super::{BloodRel, Link, MAX_REPEAT, RelName};
use crate::model::Sex;

fn pick(sex: Sex, male: &str, female: &str, unknown: &str) -> String {
    match sex {
        Sex::Male => male,
        Sex::Female => female,
        Sex::Unknown => unknown,
    }
    .to_string()
}

/// „great-great-“; od pátého se počítá, jak je v rodopise zvykem („5th great-grandfather“).
fn greats(n: u32) -> String {
    if n > MAX_REPEAT {
        format!("{} great-", numeral(n))
    } else {
        "great-".repeat(n as usize)
    }
}

/// „5th“, „12th“, „21st“.
fn numeral(n: u32) -> String {
    let suffix = match (n % 10, n % 100) {
        (1, x) if x != 11 => "st",
        (2, x) if x != 12 => "nd",
        (3, x) if x != 13 => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

fn ordinal(n: u32) -> String {
    match n {
        1 => "first".into(),
        2 => "second".into(),
        3 => "third".into(),
        4 => "fourth".into(),
        5 => "fifth".into(),
        6 => "sixth".into(),
        7 => "seventh".into(),
        8 => "eighth".into(),
        9 => "ninth".into(),
        _ => numeral(n),
    }
}

fn removed(n: u32) -> String {
    match n {
        1 => "once removed".into(),
        2 => "twice removed".into(),
        _ => format!("{n} times removed"),
    }
}

fn blood_name(ga: u32, gb: u32, sex: Sex, half: bool) -> String {
    match (ga, gb) {
        (0, 0) => "same person".into(),
        (0, 1) => pick(sex, "son", "daughter", "child"),
        (0, g) => {
            let p = greats(g - 2);
            pick(
                sex,
                &format!("{p}grandson"),
                &format!("{p}granddaughter"),
                &format!("{p}grandchild"),
            )
        }
        (1, 0) => pick(sex, "father", "mother", "parent"),
        (g, 0) => {
            let p = greats(g - 2);
            pick(
                sex,
                &format!("{p}grandfather"),
                &format!("{p}grandmother"),
                &format!("{p}grandparent"),
            )
        }
        (1, 1) => {
            if half {
                pick(sex, "half-brother", "half-sister", "half-sibling")
            } else {
                pick(sex, "brother", "sister", "sibling")
            }
        }
        (1, g) => {
            let p = greats(g - 2);
            pick(
                sex,
                &format!("{p}nephew"),
                &format!("{p}niece"),
                &format!("{p}nephew/niece"),
            )
        }
        (g, 1) => {
            let p = greats(g - 2);
            pick(
                sex,
                &format!("{p}uncle"),
                &format!("{p}aunt"),
                &format!("{p}uncle/aunt"),
            )
        }
        (a, b) => {
            let cousin = format!("{} cousin", ordinal(a.min(b) - 1));
            match a.abs_diff(b) {
                0 => cousin,
                d => format!("{cousin} {}", removed(d)),
            }
        }
    }
}

fn side(rel: &BloodRel) -> &'static str {
    match rel.side {
        Some(Sex::Male) => " on the father's side",
        Some(Sex::Female) => " on the mother's side",
        _ => "",
    }
}

fn partner_name(kind: &str, sex: Sex) -> String {
    match kind {
        "married" => pick(sex, "husband", "wife", "spouse"),
        "divorced" => pick(sex, "ex-husband", "ex-wife", "ex-spouse"),
        _ => "partner".into(),
    }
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
            (1, 0) => pick(b.sex, "father-in-law", "mother-in-law", "parent-in-law"),
            (1, 1) => pick(b.sex, "brother-in-law", "sister-in-law", "sibling-in-law"),
            (0, 1) => pick(b.sex, "stepson", "stepdaughter", "stepchild"),
            _ => format!(
                "{}'s {}",
                partner_name(partner_kind, *partner_sex),
                name(&RelName::Blood(*b))
            ),
        },
        RelName::RelativesPartner { rel: b, kind, sex } => match (b.ga, b.gb) {
            (0, 1) => pick(*sex, "son-in-law", "daughter-in-law", "child-in-law"),
            (1, 1) => pick(*sex, "brother-in-law", "sister-in-law", "sibling-in-law"),
            (1, 0) => pick(*sex, "stepfather", "stepmother", "step-parent"),
            // the wife of an uncle is an aunt by marriage, the husband of a niece a nephew by marriage
            (g, 1) if g >= 2 => {
                let p = greats(g - 2);
                format!(
                    "{}{}",
                    pick(
                        *sex,
                        &format!("{p}uncle by marriage"),
                        &format!("{p}aunt by marriage"),
                        &format!("{p}uncle/aunt by marriage"),
                    ),
                    side(b)
                )
            }
            (1, g) if g >= 2 => {
                let p = greats(g - 2);
                pick(
                    *sex,
                    &format!("{p}nephew by marriage"),
                    &format!("{p}niece by marriage"),
                    &format!("{p}nephew/niece by marriage"),
                )
            }
            _ => format!(
                "{}'s {}{}",
                blood_name(b.ga, b.gb, b.sex, b.half),
                partner_name(kind, *sex),
                side(b)
            ),
        },
        RelName::Distant => "distant relative by marriage".into(),
    }
}

pub(super) fn link(link: Link) -> String {
    match link {
        Link::Parent(sex) => pick(sex, "father", "mother", "parent"),
        Link::Child(sex) => pick(sex, "son", "daughter", "child"),
        Link::Partner(kind, sex) => partner_name(kind, sex),
    }
}

/// „his mother“, „her son“: krok na cestě s přivlastněním předchozí osobě.
pub(super) fn owned(label: &str, owner: Sex) -> String {
    match owner {
        Sex::Male => format!("his {label}"),
        Sex::Female => format!("her {label}"),
        Sex::Unknown => format!("their {label}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(blood_name(2, 2, Sex::Male, false), "first cousin");
        assert_eq!(blood_name(3, 3, Sex::Female, false), "second cousin");
        assert_eq!(
            blood_name(2, 3, Sex::Male, false),
            "first cousin once removed"
        );
        assert_eq!(blood_name(0, 4, Sex::Male, false), "great-great-grandson");
        assert_eq!(blood_name(3, 1, Sex::Male, false), "great-uncle");
        assert_eq!(blood_name(1, 1, Sex::Female, true), "half-sister");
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
            "aunt by marriage on the father's side"
        );
    }

    #[test]
    fn far_generations() {
        use Sex::{Female as F, Male as M};
        let rel = |ga, gb, sex, side| BloodRel {
            ga,
            gb,
            sex,
            half: false,
            side,
        };
        let blood = |r| name(&RelName::Blood(r));
        assert_eq!(
            blood(rel(6, 0, M, None)),
            "great-great-great-great-grandfather"
        );
        assert_eq!(
            blood(rel(7, 0, F, Some(F))),
            "5th great-grandmother on the mother's side"
        );
        assert_eq!(blood(rel(0, 23, M, None)), "21st great-grandson");
        assert_eq!(blood(rel(7, 1, M, None)), "5th great-uncle");
        assert_eq!(blood(rel(1, 7, F, None)), "5th great-niece");
        assert_eq!(
            name(&RelName::RelativesPartner {
                rel: rel(7, 0, M, None),
                kind: "married".into(),
                sex: F
            }),
            "5th great-grandfather's wife"
        );
    }
}
