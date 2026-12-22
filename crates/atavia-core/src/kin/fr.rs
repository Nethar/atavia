//! Pojmenování příbuzenských vztahů francouzsky (père, grand-oncle, cousin issu
//! de germain, épouse de l'oncle …).

use super::{BloodRel, FarKin, FarName, Link, RelName, far_kin};
use crate::model::Sex;

fn pick(sex: Sex, male: &str, female: &str, unknown: &str) -> String {
    match sex {
        Sex::Male => male,
        Sex::Female => female,
        Sex::Unknown => unknown,
    }
    .to_string()
}

fn arriere(n: u32) -> String {
    "arrière-".repeat(n as usize)
}

/// Stejná předpona pro všechny tvary: „arrière-petit-fils/arrière-petite-fille“.
fn prefixed(prefix: &str, sex: Sex, male: &str, female: &str) -> String {
    pick(
        sex,
        &format!("{prefix}{male}"),
        &format!("{prefix}{female}"),
        &format!("{prefix}{male}/{prefix}{female}"),
    )
}

/// Vzdálení příbuzní, u kterých by se „arrière-“ opakovalo víc než čtyřikrát
/// („ancêtre à la 7e génération“).
fn far(ga: u32, gb: u32, sex: Sex) -> Option<FarName> {
    let (kind, n) = far_kin(ga, gb, 3)?;
    let descendant = pick(sex, "descendant", "descendante", "descendant");
    let head = match kind {
        FarKin::Ancestor => "ancêtre".to_string(),
        FarKin::Descendant => descendant,
        FarKin::SiblingOfAncestor => format!(
            "{} d'un ancêtre",
            pick(sex, "frère", "sœur", "frère ou sœur")
        ),
        FarKin::DescendantOfSibling => format!("{descendant} d'un frère ou d'une sœur"),
    };
    Some(FarName {
        genitive: of(&head, sex),
        head,
        tail: format!(" à la {n}e génération"),
    })
}

fn blood_name(ga: u32, gb: u32, sex: Sex, half: bool) -> String {
    if let Some(f) = far(ga, gb, sex) {
        return f.nominative();
    }
    match (ga, gb) {
        (0, 0) => "même personne".into(),
        (0, 1) => pick(sex, "fils", "fille", "enfant"),
        (0, g) => {
            let p = arriere(g - 2);
            pick(
                sex,
                &format!("{p}petit-fils"),
                &format!("{p}petite-fille"),
                &format!("{p}petit-enfant"),
            )
        }
        (1, 0) => pick(sex, "père", "mère", "parent"),
        (g, 0) => {
            let p = arriere(g - 2);
            pick(
                sex,
                &format!("{p}grand-père"),
                &format!("{p}grand-mère"),
                &format!("{p}grand-parent"),
            )
        }
        (1, 1) => {
            if half {
                prefixed("demi-", sex, "frère", "sœur")
            } else {
                prefixed("", sex, "frère", "sœur")
            }
        }
        (1, 2) => prefixed("", sex, "neveu", "nièce"),
        (1, g) => {
            let p = arriere(g - 3);
            pick(
                sex,
                &format!("{p}petit-neveu"),
                &format!("{p}petite-nièce"),
                &format!("{p}petit-neveu/{p}petite-nièce"),
            )
        }
        (2, 1) => prefixed("", sex, "oncle", "tante"),
        (g, 1) => {
            let p = arriere(g - 3);
            prefixed(&format!("{p}grand-"), sex, "oncle", "tante")
        }
        (a, b) => {
            let degree = a.min(b) - 1;
            let cousin = match degree {
                1 => prefixed("", sex, "cousin germain", "cousine germaine"),
                2 => prefixed(
                    "",
                    sex,
                    "cousin issu de germain",
                    "cousine issue de germain",
                ),
                d => format!(
                    "{} au {d}e degré",
                    pick(sex, "cousin", "cousine", "cousin/cousine")
                ),
            };
            match a.abs_diff(b) {
                0 => cousin,
                1 => format!("{cousin} (une génération d'écart)"),
                d => format!("{cousin} ({d} générations d'écart)"),
            }
        }
    }
}

fn starts_with_vowel(s: &str) -> bool {
    s.chars()
        .next()
        .is_some_and(|c| "aeiouyéèêàâîôûœh".contains(c))
}

/// Předložka „de“ se členem: „de l'oncle“, „du cousin“, „de la tante“.
fn of(word: &str, sex: Sex) -> String {
    if word.contains('/') {
        format!("de {word}")
    } else if starts_with_vowel(word) {
        format!("de l'{word}")
    } else if sex == Sex::Female {
        format!("de la {word}")
    } else {
        format!("du {word}")
    }
}

fn side(rel: &BloodRel) -> &'static str {
    match rel.side {
        Some(Sex::Male) => " du côté paternel",
        Some(Sex::Female) => " du côté maternel",
        _ => "",
    }
}

fn partner_name(kind: &str, sex: Sex) -> String {
    match kind {
        "married" => pick(sex, "mari", "épouse", "conjoint"),
        "divorced" => pick(sex, "ex-mari", "ex-épouse", "ex-conjoint"),
        _ => pick(sex, "compagnon", "compagne", "partenaire"),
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
            (1, 0) => pick(b.sex, "beau-père", "belle-mère", "beau-parent"),
            (1, 1) => prefixed("", b.sex, "beau-frère", "belle-sœur"),
            (0, 1) => pick(b.sex, "beau-fils", "belle-fille", "enfant du conjoint"),
            _ => {
                let partner = of(&partner_name(partner_kind, *partner_sex), *partner_sex);
                match far(b.ga, b.gb, b.sex) {
                    Some(f) => f.of_partner(&partner, side(b)),
                    None => format!(
                        "{} {partner}{}",
                        blood_name(b.ga, b.gb, b.sex, b.half),
                        side(b)
                    ),
                }
            }
        },
        RelName::RelativesPartner { rel: b, kind, sex } => match (b.ga, b.gb) {
            (0, 1) => pick(*sex, "gendre", "belle-fille", "conjoint de l'enfant"),
            (1, 1) => prefixed("", *sex, "beau-frère", "belle-sœur"),
            (1, 0) => pick(*sex, "beau-père", "belle-mère", "beau-parent"),
            _ => format!(
                "{} {}{}",
                partner_name(kind, *sex),
                of(&blood_name(b.ga, b.gb, b.sex, b.half), b.sex),
                side(b)
            ),
        },
        RelName::Distant => "parent éloigné par alliance".into(),
    }
}

pub(super) fn link(link: Link) -> String {
    match link {
        Link::Parent(sex) => pick(sex, "père", "mère", "parent"),
        Link::Child(sex) => pick(sex, "fils", "fille", "enfant"),
        Link::Partner(kind, sex) => partner_name(kind, sex),
    }
}

/// „son père“, „sa mère“, „son épouse“: krok na cestě s přivlastněním předchozí osobě
/// (francouzština se řídí rodem toho, o kom se mluví, ne pohlavím předchozí osoby).
pub(super) fn owned(label: &str, sex: Sex) -> String {
    let word = if sex == Sex::Female && !starts_with_vowel(label) {
        "sa"
    } else {
        "son"
    };
    format!("{word} {label}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(blood_name(2, 2, Sex::Male, false), "cousin germain");
        assert_eq!(
            blood_name(3, 3, Sex::Female, false),
            "cousine issue de germain"
        );
        assert_eq!(blood_name(4, 4, Sex::Male, false), "cousin au 3e degré");
        assert_eq!(
            blood_name(2, 3, Sex::Male, false),
            "cousin germain (une génération d'écart)"
        );
        assert_eq!(
            blood_name(0, 4, Sex::Male, false),
            "arrière-arrière-petit-fils"
        );
        assert_eq!(blood_name(3, 1, Sex::Female, false), "grand-tante");
        assert_eq!(blood_name(4, 1, Sex::Male, false), "arrière-grand-oncle");
        assert_eq!(blood_name(1, 3, Sex::Female, false), "petite-nièce");
        assert_eq!(blood_name(1, 1, Sex::Female, true), "demi-sœur");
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
            "épouse de l'oncle du côté paternel"
        );
        let cousin = BloodRel {
            ga: 2,
            gb: 2,
            sex: Sex::Male,
            half: false,
            side: None,
        };
        assert_eq!(
            name(&RelName::PartnersRelative {
                rel: cousin,
                partner_kind: "married".into(),
                partner_sex: Sex::Male
            }),
            "cousin germain du mari"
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
            "arrière-arrière-arrière-arrière-grand-père"
        );
        assert_eq!(
            blood(rel(7, 0, F, Some(F))),
            "ancêtre à la 7e génération du côté maternel"
        );
        assert_eq!(blood(rel(0, 7, F, None)), "descendante à la 7e génération");
        assert_eq!(
            blood(rel(8, 1, F, Some(M))),
            "sœur d'un ancêtre à la 7e génération du côté paternel"
        );
        assert_eq!(
            blood(rel(1, 8, M, None)),
            "descendant d'un frère ou d'une sœur à la 7e génération"
        );
        assert_eq!(
            name(&RelName::PartnersRelative {
                rel: rel(7, 0, F, Some(F)),
                partner_kind: "married".into(),
                partner_sex: F
            }),
            "ancêtre de l'épouse à la 7e génération du côté maternel"
        );
        assert_eq!(
            name(&RelName::RelativesPartner {
                rel: rel(7, 0, M, Some(M)),
                kind: "married".into(),
                sex: F
            }),
            "épouse de l'ancêtre à la 7e génération du côté paternel"
        );
    }

    #[test]
    fn owned_links() {
        assert_eq!(owned("père", Sex::Male), "son père");
        assert_eq!(owned("mère", Sex::Female), "sa mère");
        assert_eq!(owned("épouse", Sex::Female), "son épouse");
    }
}
