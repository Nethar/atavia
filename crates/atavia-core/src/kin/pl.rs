//! Pojmenování příbuzenských vztahů polsky (ojciec, stryj, kuzyn drugiego stopnia,
//! żona kuzyna ze strony ojca …).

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

/// Řadová číslovka ve 2. pádě („drugiego stopnia“).
fn ordinal_genitive(n: u32) -> String {
    match n {
        2 => "drugiego".into(),
        3 => "trzeciego".into(),
        4 => "czwartego".into(),
        5 => "piątego".into(),
        6 => "szóstego".into(),
        7 => "siódmego".into(),
        8 => "ósmego".into(),
        9 => "dziewiątego".into(),
        _ => format!("{n}."),
    }
}

/// „o pokolenie“, „o 2 pokolenia“, „o 5 pokoleń“.
fn by_generations(n: u32) -> String {
    if n == 1 {
        "o pokolenie".into()
    } else if (2..=4).contains(&(n % 10)) && !(12..=14).contains(&(n % 100)) {
        format!("o {n} pokolenia")
    } else {
        format!("o {n} pokoleń")
    }
}

/// „ ze strony ojca“ (jen u vzdálenějších příbuzných, kde je strana jasná).
fn side(rel: &BloodRel) -> &'static str {
    match rel.side {
        Some(Sex::Male) => " ze strony ojca",
        Some(Sex::Female) => " ze strony matki",
        _ => "",
    }
}

/// Pokrevní vztah se stranou. Polština rozlišuje strýce podle strany
/// (stryj = otcův bratr, wuj = matčin bratr), tam se strana nepřidává.
fn blood_full(b: &BloodRel) -> String {
    if (b.ga, b.gb, b.sex) == (2, 1, Sex::Male) {
        return match b.side {
            Some(Sex::Male) => "stryj".into(),
            Some(Sex::Female) => "wuj".into(),
            _ => "stryj/wuj".into(),
        };
    }
    format!("{}{}", blood_name(b.ga, b.gb, b.sex, b.half), side(b))
}

/// Vzdálení příbuzní, u kterých by se „pra“ opakovalo víc než čtyřikrát („przodek w 7. pokoleniu“).
fn far(ga: u32, gb: u32, sex: Sex) -> Option<FarName> {
    let (kind, n) = far_kin(ga, gb, 3)?;
    let (head, genitive) = match kind {
        FarKin::Ancestor => ("przodek".to_string(), "przodka".to_string()),
        FarKin::Descendant => ("potomek".to_string(), "potomka".to_string()),
        FarKin::SiblingOfAncestor => (
            pick(sex, "brat przodka", "siostra przodka", "rodzeństwo przodka"),
            pick(
                sex,
                "brata przodka",
                "siostry przodka",
                "rodzeństwa przodka",
            ),
        ),
        FarKin::DescendantOfSibling => (
            "potomek rodzeństwa".to_string(),
            "potomka rodzeństwa".to_string(),
        ),
    };
    Some(FarName {
        head,
        genitive,
        tail: format!(" w {n}. pokoleniu"),
    })
}

/// Pokrevní vztah bez strany („kuzyn“, „prababcia“).
fn blood_name(ga: u32, gb: u32, sex: Sex, half: bool) -> String {
    if let Some(f) = far(ga, gb, sex) {
        return f.nominative();
    }
    match (ga, gb) {
        (0, 0) => "ta sama osoba".into(),
        (0, 1) => pick(sex, "syn", "córka", "dziecko"),
        (0, g) => {
            let p = pra(g - 2);
            pick(
                sex,
                &format!("{p}wnuk"),
                &format!("{p}wnuczka"),
                &format!("{p}wnuk/{p}wnuczka"),
            )
        }
        (1, 0) => pick(sex, "ojciec", "matka", "rodzic"),
        (g, 0) => {
            let p = pra(g - 2);
            pick(
                sex,
                &format!("{p}dziadek"),
                &format!("{p}babcia"),
                &format!("{p}dziadek/{p}babcia"),
            )
        }
        (1, 1) => {
            if half {
                pick(
                    sex,
                    "brat przyrodni",
                    "siostra przyrodnia",
                    "przyrodnie rodzeństwo",
                )
            } else {
                pick(sex, "brat", "siostra", "rodzeństwo")
            }
        }
        // bratanek = syn bratra, siostrzeniec = syn sestry; který sourozenec to je,
        // popis vztahu neříká
        (1, 2) => pick(
            sex,
            "bratanek/siostrzeniec",
            "bratanica/siostrzenica",
            "dziecko rodzeństwa",
        ),
        (1, g) => {
            let p = pra(g - 3);
            pick(
                sex,
                &format!("{p}wnuk rodzeństwa"),
                &format!("{p}wnuczka rodzeństwa"),
                &format!("{p}wnuk/{p}wnuczka rodzeństwa"),
            )
        }
        (2, 1) => pick(sex, "stryj/wuj", "ciotka", "stryj/wuj/ciotka"),
        (g, 1) => {
            let p = pra(g - 3);
            let of = format!("{p}dziadka/{p}babci");
            pick(
                sex,
                &format!("brat {of}"),
                &format!("siostra {of}"),
                &format!("rodzeństwo {of}"),
            )
        }
        (a, b) => {
            let cousin = pick(sex, "kuzyn", "kuzynka", "kuzyn/kuzynka");
            let n = a.min(b) - 1;
            let degree = if n == 1 {
                String::new()
            } else {
                format!(" {} stopnia", ordinal_genitive(n))
            };
            if a == b {
                return format!("{cousin}{degree}");
            }
            let dir = match (a > b, sex) {
                (true, Sex::Female) => "starsza",
                (true, _) => "starszy",
                (false, Sex::Female) => "młodsza",
                (false, _) => "młodszy",
            };
            format!("{cousin}{degree} {} {dir}", by_generations(a.abs_diff(b)))
        }
    }
}

/// Druhý pád pojmenování („żona kuzyna“, „mąż ciotki ze strony matki“).
/// Skloňuje se první slovo a přídavná jména za ním; ostatní slova už jsou v genitivu.
fn genitive(name: &str) -> Option<String> {
    const NOUNS: [(&str, &str); 24] = [
        ("ojciec", "ojca"),
        ("matka", "matki"),
        ("rodzic", "rodzica"),
        ("brat", "brata"),
        ("siostra", "siostry"),
        ("syn", "syna"),
        ("córka", "córki"),
        ("dziecko", "dziecka"),
        ("wnuk", "wnuka"),
        ("wnuczka", "wnuczki"),
        ("dziadek", "dziadka"),
        ("babcia", "babci"),
        ("stryj", "stryja"),
        ("bratanek/siostrzeniec", "bratanka/siostrzeńca"),
        ("bratanica/siostrzenica", "bratanicy/siostrzenicy"),
        ("wuj", "wuja"),
        ("ciotka", "ciotki"),
        ("kuzyn", "kuzyna"),
        ("kuzynka", "kuzynki"),
        ("mąż", "męża"),
        ("żona", "żony"),
        ("małżonek", "małżonka"),
        ("partner", "partnera"),
        ("partnerka", "partnerki"),
    ];
    const ADJECTIVES: [(&str, &str); 8] = [
        ("przyrodni", "przyrodniego"),
        ("przyrodnia", "przyrodniej"),
        ("starszy", "starszego"),
        ("starsza", "starszej"),
        ("młodszy", "młodszego"),
        ("młodsza", "młodszej"),
        ("były", "byłego"),
        ("była", "byłej"),
    ];
    let mut words = name.split(' ');
    let mut first = words.next()?;
    let mut out = Vec::new();
    // „były mąż“ → „byłego męża“
    if let Some((_, g)) = ADJECTIVES.iter().find(|(a, _)| *a == first) {
        out.push(g.to_string());
        first = words.next()?;
    }
    let stem = first.trim_start_matches("pra");
    let pras = &first[..first.len() - stem.len()];
    let (_, g) = NOUNS.iter().find(|(n, _)| *n == stem)?;
    out.push(format!("{pras}{g}"));
    for w in words {
        match ADJECTIVES.iter().find(|(a, _)| *a == w) {
            Some((_, g)) => out.push(g.to_string()),
            None => out.push(w.to_string()),
        }
    }
    Some(out.join(" "))
}

fn partner_name(kind: &str, sex: Sex) -> String {
    match kind {
        "married" => pick(sex, "mąż", "żona", "małżonek"),
        "divorced" => pick(sex, "były mąż", "była żona", "były małżonek"),
        _ => pick(sex, "partner", "partnerka", "partner/partnerka"),
    }
}

pub(super) fn name(rel: &RelName) -> String {
    match rel {
        RelName::Blood(b) => blood_full(b),
        RelName::Partner { kind, sex } => partner_name(kind, *sex),
        RelName::PartnersRelative {
            rel: b,
            partner_kind,
            partner_sex,
        } => match (b.ga, b.gb) {
            (1, 0) => pick(b.sex, "teść", "teściowa", "teść/teściowa"),
            (1, 1) => pick(b.sex, "szwagier", "szwagierka", "szwagier/szwagierka"),
            (0, 1) => pick(b.sex, "pasierb", "pasierbica", "pasierb/pasierbica"),
            _ => {
                let full = blood_full(b);
                let gp = genitive(&partner_name(partner_kind, *partner_sex));
                match (gp, far(b.ga, b.gb, b.sex)) {
                    (Some(gp), Some(f)) => f.of_partner(&gp, side(b)),
                    (Some(gp), None) => format!("{full} {gp}"),
                    (None, _) => format!("{full} (krewny partnera)"),
                }
            }
        },
        RelName::RelativesPartner { rel: b, kind, sex } => match (b.ga, b.gb) {
            (0, 1) => pick(*sex, "zięć", "synowa", "zięć/synowa"),
            (1, 1) => pick(*sex, "szwagier", "szwagierka", "szwagier/szwagierka"),
            (1, 0) => pick(*sex, "ojczym", "macocha", "ojczym/macocha"),
            // żona stryja = stryjenka, żona wuja = wujenka
            (2, 1) if b.sex == Sex::Male && *sex == Sex::Female && kind != "divorced" => {
                match b.side {
                    Some(Sex::Male) => "stryjenka".into(),
                    Some(Sex::Female) => "wujenka".into(),
                    _ => "stryjenka/wujenka".into(),
                }
            }
            _ => {
                let partner = partner_name(kind, *sex);
                if let Some(f) = far(b.ga, b.gb, b.sex) {
                    return f.partner_of(&partner, side(b));
                }
                let full = blood_full(b);
                match genitive(&full) {
                    Some(g) => format!("{partner} {g}"),
                    None => format!("{partner} krewnego ({full})"),
                }
            }
        },
        RelName::Distant => "daleki powinowaty (przez kilka małżeństw)".into(),
    }
}

pub(super) fn link(link: Link) -> String {
    match link {
        Link::Parent(sex) => pick(sex, "ojciec", "matka", "rodzic"),
        Link::Child(sex) => pick(sex, "syn", "córka", "dziecko"),
        Link::Partner(kind, sex) => partner_name(kind, sex),
    }
}

/// „jego matka“, „jej syn“: krok na cestě s přivlastněním předchozí osobě.
pub(super) fn owned(label: &str, owner: Sex) -> String {
    match owner {
        Sex::Male => format!("jego {label}"),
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
        assert_eq!(blood_name(2, 2, Sex::Male, false), "kuzyn");
        assert_eq!(
            blood_name(3, 3, Sex::Female, false),
            "kuzynka drugiego stopnia"
        );
        assert_eq!(blood_name(0, 4, Sex::Male, false), "praprawnuk");
        assert_eq!(blood_name(3, 0, Sex::Female, false), "prababcia");
        assert_eq!(blood_name(3, 1, Sex::Male, false), "brat dziadka/babci");
        assert_eq!(blood_name(1, 1, Sex::Female, true), "siostra przyrodnia");
        assert_eq!(
            blood_name(2, 3, Sex::Male, false),
            "kuzyn o pokolenie młodszy"
        );
        assert_eq!(
            blood_name(5, 3, Sex::Female, false),
            "kuzynka drugiego stopnia o 2 pokolenia starsza"
        );
        assert_eq!(blood_full(&rel(2, 1, Sex::Male, Some(Sex::Male))), "stryj");
        assert_eq!(blood_full(&rel(2, 1, Sex::Male, Some(Sex::Female))), "wuj");
        assert_eq!(
            blood_full(&rel(2, 1, Sex::Female, Some(Sex::Female))),
            "ciotka ze strony matki"
        );
        assert_eq!(genitive("prababcia").as_deref(), Some("prababci"));
        assert_eq!(
            genitive("brat przyrodni").as_deref(),
            Some("brata przyrodniego")
        );
        assert_eq!(genitive("była żona").as_deref(), Some("byłej żony"));
    }

    #[test]
    fn in_laws() {
        assert_eq!(
            name(&RelName::RelativesPartner {
                rel: rel(2, 1, Sex::Male, Some(Sex::Female)),
                kind: "married".into(),
                sex: Sex::Female
            }),
            "wujenka"
        );
        assert_eq!(
            name(&RelName::RelativesPartner {
                rel: rel(2, 2, Sex::Male, Some(Sex::Male)),
                kind: "married".into(),
                sex: Sex::Female
            }),
            "żona kuzyna ze strony ojca"
        );
        assert_eq!(
            name(&RelName::PartnersRelative {
                rel: rel(2, 2, Sex::Female, None),
                partner_kind: "married".into(),
                partner_sex: Sex::Male
            }),
            "kuzynka męża"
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
        assert_eq!(blood(rel(6, 0, M, None)), "prapraprapradziadek");
        assert_eq!(
            blood(rel(7, 0, F, Some(F))),
            "przodek w 7. pokoleniu ze strony matki"
        );
        assert_eq!(blood(rel(0, 7, M, None)), "potomek w 7. pokoleniu");
        assert_eq!(
            blood(rel(8, 1, M, Some(M))),
            "brat przodka w 7. pokoleniu ze strony ojca"
        );
        assert_eq!(
            blood(rel(1, 8, F, None)),
            "potomek rodzeństwa w 7. pokoleniu"
        );
        assert_eq!(
            name(&RelName::PartnersRelative {
                rel: rel(7, 0, F, Some(F)),
                partner_kind: "married".into(),
                partner_sex: F
            }),
            "przodek żony w 7. pokoleniu ze strony matki"
        );
        assert_eq!(
            name(&RelName::RelativesPartner {
                rel: rel(7, 0, M, Some(M)),
                kind: "married".into(),
                sex: F
            }),
            "żona przodka w 7. pokoleniu ze strony ojca"
        );
    }
}
