//! Pojmenování příbuzenských vztahů česky (otec, prastrýc, sestřenice 2. stupně,
//! manželka bratrance z otcovy strany …).

use super::{BloodRel, FarKin, FarName, Link, RelName, far_kin};
use crate::model::Sex;

fn pra(n: u32) -> String {
    "pra".repeat(n as usize)
}

fn pick(sex: Sex, male: &str, female: &str, unknown: &str) -> String {
    match sex {
        Sex::Male => male,
        Sex::Female => female,
        Sex::Unknown => unknown,
    }
    .to_string()
}

/// Vzdálení příbuzní, u kterých by se „pra“ opakovalo víc než čtyřikrát („předek v 7. generaci“).
fn far(ga: u32, gb: u32, sex: Sex) -> Option<FarName> {
    let (kind, n) = far_kin(ga, gb, 2)?;
    let (head, genitive) = match kind {
        FarKin::Ancestor => ("předek".to_string(), "předka".to_string()),
        FarKin::Descendant => ("potomek".to_string(), "potomka".to_string()),
        FarKin::SiblingOfAncestor => (
            pick(sex, "bratr předka", "sestra předka", "sourozenec předka"),
            pick(sex, "bratra předka", "sestry předka", "sourozence předka"),
        ),
        FarKin::DescendantOfSibling => (
            "potomek sourozence".to_string(),
            "potomka sourozence".to_string(),
        ),
    };
    Some(FarName {
        head,
        genitive,
        tail: format!(" v {n}. generaci"),
    })
}

/// Pokrevní vztah bez strany („bratranec“, „prababička“).
fn blood_name(ga: u32, gb: u32, sex: Sex, half: bool) -> String {
    if let Some(f) = far(ga, gb, sex) {
        return f.nominative();
    }
    match (ga, gb) {
        (0, 0) => "táž osoba".into(),
        (0, 1) => pick(sex, "syn", "dcera", "dítě"),
        (0, 2) => pick(sex, "vnuk", "vnučka", "vnouče"),
        (0, g) => {
            let p = pra(g - 2);
            pick(
                sex,
                &format!("{p}vnuk"),
                &format!("{p}vnučka"),
                &format!("{p}vnouče"),
            )
        }
        (1, 0) => pick(sex, "otec", "matka", "rodič"),
        (2, 0) => pick(sex, "děd", "babička", "prarodič"),
        (g, 0) => {
            let p = pra(g - 2);
            pick(
                sex,
                &format!("{p}děd"),
                &format!("{p}babička"),
                &format!("{p}rodič"),
            )
        }
        (1, 1) => {
            let base = pick(sex, "bratr", "sestra", "sourozenec");
            if half {
                format!("nevlastní {base}")
            } else {
                base
            }
        }
        (1, g) => {
            let p = pra(g - 2);
            pick(
                sex,
                &format!("{p}synovec"),
                &format!("{p}neteř"),
                &format!("{p}synovec/{p}neteř"),
            )
        }
        (g, 1) => {
            let p = pra(g - 2);
            pick(
                sex,
                &format!("{p}strýc"),
                &format!("{p}teta"),
                &format!("{p}strýc/{p}teta"),
            )
        }
        (2, 2) => pick(sex, "bratranec", "sestřenice", "bratranec/sestřenice"),
        (a, b) if a == b => {
            let base = pick(sex, "bratranec", "sestřenice", "bratranec/sestřenice");
            format!("{base} {}. stupně", a - 1)
        }
        (a, b) => {
            let cousin = pick(sex, "bratranec", "sestřenice", "bratranec/sestřenice");
            let n = a.min(b) - 1;
            let degree = if n == 1 {
                String::new()
            } else {
                format!(" {n}. stupně")
            };
            let diff = a.abs_diff(b);
            let dir = if a > b { "starší" } else { "mladší" };
            let by = match diff {
                1 => "o generaci".to_string(),
                2..=4 => format!("o {diff} generace"),
                _ => format!("o {diff} generací"),
            };
            format!("{cousin}{degree} {by} {dir}")
        }
    }
}

/// „ z otcovy strany“ (jen u vzdálenějších příbuzných, kde je strana jasná).
fn side(rel: &BloodRel) -> &'static str {
    match rel.side {
        Some(Sex::Male) => " z otcovy strany",
        Some(Sex::Female) => " z matčiny strany",
        _ => "",
    }
}

/// 2. pád nejběžnějších pojmenování („manželka bratrance“).
fn genitive(name: &str) -> Option<String> {
    let table = [
        ("otec", "otce"),
        ("matka", "matky"),
        ("rodič", "rodiče"),
        ("bratr", "bratra"),
        ("sestra", "sestry"),
        ("sourozenec", "sourozence"),
        ("syn", "syna"),
        ("dcera", "dcery"),
        ("dítě", "dítěte"),
        ("vnuk", "vnuka"),
        ("vnučka", "vnučky"),
        ("děd", "děda"),
        ("babička", "babičky"),
        ("strýc", "strýce"),
        ("teta", "tety"),
        ("bratranec", "bratrance"),
        ("sestřenice", "sestřenice"),
        ("synovec", "synovce"),
        ("neteř", "neteře"),
        ("manžel", "manžela"),
        ("manželka", "manželky"),
        ("partner", "partnera"),
        ("partnerka", "partnerky"),
    ];
    // „nevlastní bratr“ → „nevlastního bratra“, „prastrýc“ → „prastrýce“
    let (prefix, word) = match name.strip_prefix("nevlastní ") {
        Some(rest) => ("nevlastního ", rest),
        None => ("", name),
    };
    let stem = word.trim_start_matches("pra");
    let pras = &word[..word.len() - stem.len()];
    table
        .iter()
        .find(|(n, _)| *n == stem)
        .map(|(_, g)| format!("{prefix}{pras}{g}"))
}

fn partner_name(kind: &str, sex: Sex) -> String {
    match kind {
        "married" => pick(sex, "manžel", "manželka", "manžel/manželka"),
        "divorced" => pick(
            sex,
            "bývalý manžel",
            "bývalá manželka",
            "bývalý manžel/manželka",
        ),
        _ => pick(sex, "partner", "partnerka", "partner/partnerka"),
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
        } => match (b.ga, b.gb, b.sex) {
            (1, 0, Sex::Male) => "tchán".into(),
            (1, 0, Sex::Female) => "tchyně".into(),
            (1, 1, Sex::Male) => "švagr".into(),
            (1, 1, Sex::Female) => "švagrová".into(),
            (0, 1, Sex::Male) => "nevlastní syn".into(),
            (0, 1, Sex::Female) => "nevlastní dcera".into(),
            _ => {
                let full = name(&RelName::Blood(*b));
                let gp = genitive(&partner_name(partner_kind, *partner_sex));
                match (gp, far(b.ga, b.gb, b.sex)) {
                    (Some(gp), Some(f)) => f.of_partner(&gp, side(b)),
                    (Some(gp), None) => format!("{full} {gp}"),
                    (None, _) => format!("{full} (příbuzný partnera)"),
                }
            }
        },
        RelName::RelativesPartner { rel: b, kind, sex } => {
            let q = b.sex;
            match (b.ga, b.gb, q, sex) {
                (0, 1, _, Sex::Male) => "zeť".into(),
                (0, 1, _, Sex::Female) => "snacha".into(),
                (1, 1, Sex::Male | Sex::Female, Sex::Male) => "švagr".into(),
                (1, 1, Sex::Male | Sex::Female, Sex::Female) => "švagrová".into(),
                (1, 0, Sex::Male | Sex::Female, Sex::Male) => "nevlastní otec".into(),
                (1, 0, Sex::Male | Sex::Female, Sex::Female) => "nevlastní matka".into(),
                _ => {
                    let partner = partner_name(kind, *sex);
                    if let Some(f) = far(b.ga, b.gb, q) {
                        return f.partner_of(&partner, side(b));
                    }
                    let base = blood_name(b.ga, b.gb, q, b.half);
                    match genitive(&base) {
                        Some(gb) => format!("{partner} {gb}{}", side(b)),
                        None => format!("{partner} příbuzného ({})", name(&RelName::Blood(*b))),
                    }
                }
            }
        }
        RelName::Distant => "vzdálený příbuzný přes sňatky".into(),
    }
}

pub(super) fn link(link: Link) -> String {
    match link {
        Link::Parent(sex) => pick(sex, "otec", "matka", "rodič"),
        Link::Child(sex) => pick(sex, "syn", "dcera", "dítě"),
        Link::Partner(kind, sex) => partner_name(kind, sex),
    }
}

/// „jeho matka“, „její syn“: krok na cestě s přivlastněním předchozí osobě.
pub(super) fn owned(label: &str, owner: Sex) -> String {
    match owner {
        Sex::Male => format!("jeho {label}"),
        Sex::Female => format!("její {label}"),
        Sex::Unknown => label.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(blood_name(2, 2, Sex::Male, false), "bratranec");
        assert_eq!(blood_name(3, 3, Sex::Female, false), "sestřenice 2. stupně");
        assert_eq!(blood_name(0, 4, Sex::Male, false), "prapravnuk");
        assert_eq!(blood_name(3, 0, Sex::Female, false), "prababička");
        assert_eq!(blood_name(3, 1, Sex::Male, false), "prastrýc");
        assert_eq!(blood_name(1, 1, Sex::Male, true), "nevlastní bratr");
        assert_eq!(
            blood_name(2, 3, Sex::Male, false),
            "bratranec o generaci mladší"
        );
        assert_eq!(genitive("prastrýc").as_deref(), Some("prastrýce"));
        assert_eq!(
            genitive("nevlastní bratr").as_deref(),
            Some("nevlastního bratra")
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
        assert_eq!(blood(rel(6, 0, M, None)), "prapraprapraděd");
        assert_eq!(
            blood(rel(7, 0, F, Some(F))),
            "předek v 7. generaci z matčiny strany"
        );
        assert_eq!(
            blood(rel(10, 0, M, Some(M))),
            "předek v 10. generaci z otcovy strany"
        );
        assert_eq!(blood(rel(0, 6, F, None)), "prapraprapravnučka");
        assert_eq!(blood(rel(0, 7, F, None)), "potomek v 7. generaci");
        assert_eq!(blood(rel(6, 1, M, None)), "praprapraprastrýc");
        assert_eq!(
            blood(rel(7, 1, F, Some(M))),
            "sestra předka v 6. generaci z otcovy strany"
        );
        assert_eq!(
            blood(rel(1, 7, M, None)),
            "potomek sourozence v 6. generaci"
        );
        assert_eq!(
            name(&RelName::PartnersRelative {
                rel: rel(7, 0, F, Some(F)),
                partner_kind: "married".into(),
                partner_sex: F
            }),
            "předek manželky v 7. generaci z matčiny strany"
        );
        assert_eq!(
            name(&RelName::RelativesPartner {
                rel: rel(7, 0, M, Some(M)),
                kind: "married".into(),
                sex: F
            }),
            "manželka předka v 7. generaci z otcovy strany"
        );
        assert_eq!(
            name(&RelName::RelativesPartner {
                rel: rel(7, 1, M, None),
                kind: "married".into(),
                sex: F
            }),
            "manželka bratra předka v 6. generaci"
        );
    }

    #[test]
    fn owned_links() {
        assert_eq!(owned("matka", Sex::Male), "jeho matka");
        assert_eq!(owned("syn", Sex::Female), "její syn");
        assert_eq!(owned("syn", Sex::Unknown), "syn");
    }
}
