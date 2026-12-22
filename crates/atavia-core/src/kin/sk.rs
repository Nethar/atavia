//! Pomenovanie príbuzenských vzťahov slovensky (otec, prastrýko, sesternica 2. stupňa,
//! manželka bratranca z otcovej strany …). Na rozdiel od češtiny slovenčina rozlišuje
//! strýka (otcov brat) a uja (matkin brat).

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

/// Brat otca je strýko, brat matky ujo; ak strana nie je jasná, oboje.
fn uncle(side: Option<Sex>) -> &'static str {
    match side {
        Some(Sex::Male) => "strýko",
        Some(Sex::Female) => "ujo",
        _ => "strýko/ujo",
    }
}

/// Vzdialení príbuzní, pri ktorých by sa „pra“ opakovalo viac než štyrikrát („predok v 7. generácii“).
fn far(ga: u32, gb: u32, sex: Sex) -> Option<FarName> {
    let (kind, n) = far_kin(ga, gb, 2)?;
    let (head, genitive) = match kind {
        FarKin::Ancestor => ("predok".to_string(), "predka".to_string()),
        FarKin::Descendant => ("potomok".to_string(), "potomka".to_string()),
        FarKin::SiblingOfAncestor => (
            pick(sex, "brat predka", "sestra predka", "súrodenec predka"),
            pick(sex, "brata predka", "sestry predka", "súrodenca predka"),
        ),
        FarKin::DescendantOfSibling => (
            "potomok súrodenca".to_string(),
            "potomka súrodenca".to_string(),
        ),
    };
    Some(FarName {
        head,
        genitive,
        tail: format!(" v {n}. generácii"),
    })
}

/// Pokrvný vzťah („bratranec“, „prastará mama“); `side` rozhoduje strýko/ujo.
fn blood_name(ga: u32, gb: u32, sex: Sex, half: bool, side: Option<Sex>) -> String {
    if let Some(f) = far(ga, gb, sex) {
        return f.nominative();
    }
    match (ga, gb) {
        (0, 0) => "tá istá osoba".into(),
        (0, 1) => pick(sex, "syn", "dcéra", "dieťa"),
        (0, 2) => pick(sex, "vnuk", "vnučka", "vnúča"),
        (0, g) => {
            let p = pra(g - 2);
            pick(
                sex,
                &format!("{p}vnuk"),
                &format!("{p}vnučka"),
                &format!("{p}vnúča"),
            )
        }
        (1, 0) => pick(sex, "otec", "matka", "rodič"),
        (g, 0) => {
            let p = pra(g - 2);
            pick(
                sex,
                &format!("{p}starý otec"),
                &format!("{p}stará mama"),
                &format!("{p}starý rodič"),
            )
        }
        (1, 1) => {
            if half {
                pick(
                    sex,
                    "nevlastný brat",
                    "nevlastná sestra",
                    "nevlastný súrodenec",
                )
            } else {
                pick(sex, "brat", "sestra", "súrodenec")
            }
        }
        (1, g) => {
            let p = pra(g - 2);
            pick(
                sex,
                &format!("{p}synovec"),
                &format!("{p}neter"),
                &format!("{p}synovec/{p}neter"),
            )
        }
        (g, 1) => {
            let p = pra(g - 2);
            let u = uncle(side);
            pick(
                sex,
                &format!("{p}{u}"),
                &format!("{p}teta"),
                &format!("{p}{u}/{p}teta"),
            )
        }
        (2, 2) => pick(sex, "bratranec", "sesternica", "bratranec/sesternica"),
        (a, b) if a == b => {
            let base = pick(sex, "bratranec", "sesternica", "bratranec/sesternica");
            format!("{base} {}. stupňa", a - 1)
        }
        (a, b) => {
            let cousin = pick(sex, "bratranec", "sesternica", "bratranec/sesternica");
            let n = a.min(b) - 1;
            let degree = if n == 1 {
                String::new()
            } else {
                format!(" {n}. stupňa")
            };
            let diff = a.abs_diff(b);
            let dir = if a > b { "starší" } else { "mladší" };
            let by = match diff {
                1 => "o generáciu".to_string(),
                2..=4 => format!("o {diff} generácie"),
                _ => format!("o {diff} generácií"),
            };
            format!("{cousin}{degree} {by} {dir}")
        }
    }
}

/// „ z otcovej strany“ (len pri vzdialenejších príbuzných, kde je strana jasná).
/// Pri strýkovi a ujovi stranu hovorí už samotné slovo.
fn side(rel: &BloodRel) -> &'static str {
    if rel.ga >= 2 && rel.gb == 1 && rel.sex == Sex::Male && far(rel.ga, rel.gb, rel.sex).is_none()
    {
        return "";
    }
    match rel.side {
        Some(Sex::Male) => " z otcovej strany",
        Some(Sex::Female) => " z matkinej strany",
        _ => "",
    }
}

/// 2. pád najbežnejších pomenovaní („manželka bratranca“).
fn genitive(name: &str) -> Option<String> {
    let table = [
        ("otec", "otca"),
        ("matka", "matky"),
        ("rodič", "rodiča"),
        ("brat", "brata"),
        ("sestra", "sestry"),
        ("súrodenec", "súrodenca"),
        ("syn", "syna"),
        ("dcéra", "dcéry"),
        ("dieťa", "dieťaťa"),
        ("vnuk", "vnuka"),
        ("vnučka", "vnučky"),
        ("starý otec", "starého otca"),
        ("stará mama", "starej mamy"),
        ("starý rodič", "starého rodiča"),
        ("strýko", "strýka"),
        ("ujo", "uja"),
        ("teta", "tety"),
        ("bratranec", "bratranca"),
        ("sesternica", "sesternice"),
        ("synovec", "synovca"),
        ("neter", "netere"),
        ("manžel", "manžela"),
        ("manželka", "manželky"),
        ("partner", "partnera"),
        ("partnerka", "partnerky"),
    ];
    // „nevlastný brat“ → „nevlastného brata“, „nevlastná sestra“ → „nevlastnej sestry“
    let (prefix, word) = if let Some(rest) = name.strip_prefix("nevlastný ") {
        ("nevlastného ", rest)
    } else if let Some(rest) = name.strip_prefix("nevlastná ") {
        ("nevlastnej ", rest)
    } else {
        ("", name)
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

fn blood_full(b: &BloodRel) -> String {
    format!(
        "{}{}",
        blood_name(b.ga, b.gb, b.sex, b.half, b.side),
        side(b)
    )
}

pub(super) fn name(rel: &RelName) -> String {
    match rel {
        RelName::Blood(b) => blood_full(b),
        RelName::Partner { kind, sex } => partner_name(kind, *sex),
        RelName::PartnersRelative {
            rel: b,
            partner_kind,
            partner_sex,
        } => match (b.ga, b.gb, b.sex) {
            (1, 0, Sex::Male) => "svokor".into(),
            (1, 0, Sex::Female) => "svokra".into(),
            (1, 1, Sex::Male) => "švagor".into(),
            (1, 1, Sex::Female) => "švagriná".into(),
            (0, 1, Sex::Male) => "nevlastný syn".into(),
            (0, 1, Sex::Female) => "nevlastná dcéra".into(),
            _ => {
                let full = blood_full(b);
                let gp = genitive(&partner_name(partner_kind, *partner_sex));
                match (gp, far(b.ga, b.gb, b.sex)) {
                    (Some(gp), Some(f)) => f.of_partner(&gp, side(b)),
                    (Some(gp), None) => format!("{full} {gp}"),
                    (None, _) => format!("{full} (príbuzný partnera)"),
                }
            }
        },
        RelName::RelativesPartner { rel: b, kind, sex } => {
            let q = b.sex;
            match (b.ga, b.gb, q, sex) {
                (0, 1, _, Sex::Male) => "zať".into(),
                (0, 1, _, Sex::Female) => "nevesta".into(),
                (1, 1, Sex::Male | Sex::Female, Sex::Male) => "švagor".into(),
                (1, 1, Sex::Male | Sex::Female, Sex::Female) => "švagriná".into(),
                (1, 0, Sex::Male | Sex::Female, Sex::Male) => "nevlastný otec".into(),
                (1, 0, Sex::Male | Sex::Female, Sex::Female) => "nevlastná matka".into(),
                _ => {
                    let partner = partner_name(kind, *sex);
                    if let Some(f) = far(b.ga, b.gb, q) {
                        return f.partner_of(&partner, side(b));
                    }
                    let base = blood_name(b.ga, b.gb, q, b.half, b.side);
                    match genitive(&base) {
                        Some(gb) => format!("{partner} {gb}{}", side(b)),
                        None => format!("{partner} príbuzného ({})", blood_full(b)),
                    }
                }
            }
        }
        RelName::Distant => "vzdialený príbuzný cez sobáše".into(),
    }
}

pub(super) fn link(link: Link) -> String {
    match link {
        Link::Parent(sex) => pick(sex, "otec", "matka", "rodič"),
        Link::Child(sex) => pick(sex, "syn", "dcéra", "dieťa"),
        Link::Partner(kind, sex) => partner_name(kind, sex),
    }
}

/// „jeho matka“, „jej syn“: krok na ceste s privlastnením predchádzajúcej osobe.
pub(super) fn owned(label: &str, owner: Sex) -> String {
    match owner {
        Sex::Male => format!("jeho {label}"),
        Sex::Female => format!("jej {label}"),
        Sex::Unknown => label.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(ga: u32, gb: u32, sex: Sex, side: Option<Sex>) -> BloodRel {
        BloodRel {
            ga,
            gb,
            sex,
            half: false,
            side,
        }
    }

    #[test]
    fn names() {
        assert_eq!(blood_name(2, 2, Sex::Male, false, None), "bratranec");
        assert_eq!(
            blood_name(3, 3, Sex::Female, false, None),
            "sesternica 2. stupňa"
        );
        assert_eq!(blood_name(0, 4, Sex::Male, false, None), "prapravnuk");
        assert_eq!(blood_name(3, 0, Sex::Female, false, None), "prastará mama");
        assert_eq!(blood_name(2, 0, Sex::Male, false, None), "starý otec");
        assert_eq!(blood_name(1, 1, Sex::Male, true, None), "nevlastný brat");
        assert_eq!(
            blood_name(2, 3, Sex::Male, false, None),
            "bratranec o generáciu mladší"
        );
        // strýko z otcovej strany, ujo z matkinej
        assert_eq!(
            name(&RelName::Blood(rel(2, 1, Sex::Male, Some(Sex::Male)))),
            "strýko"
        );
        assert_eq!(
            name(&RelName::Blood(rel(2, 1, Sex::Male, Some(Sex::Female)))),
            "ujo"
        );
        assert_eq!(
            name(&RelName::Blood(rel(3, 1, Sex::Male, Some(Sex::Female)))),
            "praujo"
        );
        assert_eq!(
            name(&RelName::Blood(rel(2, 1, Sex::Female, Some(Sex::Female)))),
            "teta z matkinej strany"
        );
        assert_eq!(
            genitive("prastarý otec").as_deref(),
            Some("prastarého otca")
        );
        assert_eq!(
            genitive("nevlastná sestra").as_deref(),
            Some("nevlastnej sestry")
        );
        assert_eq!(
            name(&RelName::RelativesPartner {
                rel: rel(2, 1, Sex::Male, Some(Sex::Female)),
                kind: "married".into(),
                sex: Sex::Female
            }),
            "manželka uja"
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
        assert_eq!(blood(rel(6, 0, M, None)), "praprapraprastarý otec");
        assert_eq!(
            blood(rel(7, 0, F, Some(F))),
            "predok v 7. generácii z matkinej strany"
        );
        assert_eq!(blood(rel(0, 7, M, None)), "potomok v 7. generácii");
        assert_eq!(
            blood(rel(7, 1, M, Some(F))),
            "brat predka v 6. generácii z matkinej strany"
        );
        assert_eq!(
            blood(rel(1, 7, F, None)),
            "potomok súrodenca v 6. generácii"
        );
        assert_eq!(
            name(&RelName::PartnersRelative {
                rel: rel(7, 0, F, Some(F)),
                partner_kind: "married".into(),
                partner_sex: F
            }),
            "predok manželky v 7. generácii z matkinej strany"
        );
        assert_eq!(
            name(&RelName::RelativesPartner {
                rel: rel(7, 0, M, Some(M)),
                kind: "married".into(),
                sex: F
            }),
            "manželka predka v 7. generácii z otcovej strany"
        );
    }
}
