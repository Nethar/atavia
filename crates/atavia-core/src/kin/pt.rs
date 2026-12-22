//! Pojmenování příbuzenských vztahů portugalsky (evropská portugalština: bisavô,
//! tio-avô, primo direito, mulher do primo do lado paterno …).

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

/// Předpony předků: avô, bisavô, trisavô, tetravô … (od prarodičů).
const ANCESTOR: [&str; 9] = [
    "", "bis", "tris", "tetr", "pent", "hex", "hept", "oct", "ene",
];
/// Předpony potomků: neto, bisneto, trineto, tetraneto … (od vnuků).
const DESCENDANT: [&str; 9] = [
    "", "bis", "tri", "tetra", "penta", "hexa", "hepta", "octa", "enea",
];

/// Předek o `g` generací výš (g ≥ 2): avô, bisavô …; dál „antepassado da 12.ª geração“.
fn ancestor(g: u32, sex: Sex) -> String {
    match ANCESTOR.get(g as usize - 2) {
        Some(p) => pick(
            sex,
            &format!("{p}avô"),
            &format!("{p}avó"),
            &format!("{p}avô/{p}avó"),
        ),
        None => format!(
            "{} da {g}.ª geração",
            pick(sex, "antepassado", "antepassada", "antepassado")
        ),
    }
}

/// Potomek o `g` generací níž (g ≥ 2): neto, bisneto …
fn descendant(g: u32, sex: Sex) -> String {
    match DESCENDANT.get(g as usize - 2) {
        Some(p) => pick(
            sex,
            &format!("{p}neto"),
            &format!("{p}neta"),
            &format!("{p}neto/{p}neta"),
        ),
        None => format!("descendente da {g}.ª geração"),
    }
}

/// Řadová číslovka mužského rodu („primo em segundo grau“).
fn ordinal(n: u32) -> String {
    match n {
        2 => "segundo".into(),
        3 => "terceiro".into(),
        4 => "quarto".into(),
        5 => "quinto".into(),
        6 => "sexto".into(),
        7 => "sétimo".into(),
        8 => "oitavo".into(),
        9 => "nono".into(),
        _ => format!("{n}.º"),
    }
}

/// Pokrevní vztah bez strany („primo direito“, „bisavó“).
fn blood_name(ga: u32, gb: u32, sex: Sex, half: bool) -> String {
    match (ga, gb) {
        (0, 0) => "a própria pessoa".into(),
        (0, 1) => pick(sex, "filho", "filha", "filho/filha"),
        (0, g) => descendant(g, sex),
        (1, 0) => pick(sex, "pai", "mãe", "progenitor"),
        (g, 0) => ancestor(g, sex),
        (1, 1) => {
            if half {
                pick(sex, "meio-irmão", "meia-irmã", "meio-irmão/meia-irmã")
            } else {
                pick(sex, "irmão", "irmã", "irmão/irmã")
            }
        }
        (1, 2) => pick(sex, "sobrinho", "sobrinha", "sobrinho/sobrinha"),
        // dál už předpony nejsou: „descendente de um irmão ou irmã na 11.ª geração“
        (1, g) if g as usize > DESCENDANT.len() + 2 => {
            format!("descendente de um irmão ou irmã na {}.ª geração", g - 1)
        }
        // sobrinho-neto, sobrinha-bisneta …
        (1, g) => match sex {
            Sex::Male => format!("sobrinho-{}", descendant(g - 1, Sex::Male)),
            Sex::Female => format!("sobrinha-{}", descendant(g - 1, Sex::Female)),
            Sex::Unknown => format!(
                "sobrinho-{}/sobrinha-{}",
                descendant(g - 1, Sex::Male),
                descendant(g - 1, Sex::Female)
            ),
        },
        (2, 1) => pick(sex, "tio", "tia", "tio/tia"),
        (g, 1) if g as usize > ANCESTOR.len() + 2 => {
            let sibling = pick(sex, "irmão", "irmã", "irmão/irmã");
            format!("{sibling} de um antepassado da {}.ª geração", g - 1)
        }
        // tio-avô, tia-bisavó …
        (g, 1) => match sex {
            Sex::Male => format!("tio-{}", ancestor(g - 1, Sex::Male)),
            Sex::Female => format!("tia-{}", ancestor(g - 1, Sex::Female)),
            Sex::Unknown => format!(
                "tio-{}/tia-{}",
                ancestor(g - 1, Sex::Male),
                ancestor(g - 1, Sex::Female)
            ),
        },
        (a, b) => {
            let n = a.min(b) - 1;
            let cousin = if n == 1 {
                pick(
                    sex,
                    "primo direito",
                    "prima direita",
                    "primo/prima direito(a)",
                )
            } else {
                let base = pick(sex, "primo", "prima", "primo/prima");
                format!("{base} em {} grau", ordinal(n))
            };
            let diff = a.abs_diff(b);
            if diff == 0 {
                return cousin;
            }
            let dir = if a > b { "acima" } else { "abaixo" };
            if diff == 1 {
                format!("{cousin} (uma geração {dir})")
            } else {
                format!("{cousin} ({diff} gerações {dir})")
            }
        }
    }
}

/// „ do lado paterno“ (jen u vzdálenějších příbuzných, kde je strana jasná).
fn side(rel: &BloodRel) -> &'static str {
    match rel.side {
        Some(Sex::Male) => " do lado paterno",
        Some(Sex::Female) => " do lado materno",
        _ => "",
    }
}

/// Předložka se členem podle rodu: „do tio“, „da tia“.
fn of(sex: Sex) -> &'static str {
    match sex {
        Sex::Female => "da",
        _ => "do",
    }
}

fn partner_name(kind: &str, sex: Sex) -> String {
    match kind {
        "married" => pick(sex, "marido", "mulher", "cônjuge"),
        "divorced" => pick(sex, "ex-marido", "ex-mulher", "ex-cônjuge"),
        _ => pick(sex, "companheiro", "companheira", "companheiro/companheira"),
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
            (1, 0) => pick(b.sex, "sogro", "sogra", "sogro/sogra"),
            (1, 1) => pick(b.sex, "cunhado", "cunhada", "cunhado/cunhada"),
            (0, 1) => pick(b.sex, "enteado", "enteada", "enteado/enteada"),
            _ => format!(
                "{} {} {}",
                name(&RelName::Blood(*b)),
                of(*partner_sex),
                partner_name(partner_kind, *partner_sex)
            ),
        },
        RelName::RelativesPartner { rel: b, kind, sex } => match (b.ga, b.gb) {
            (0, 1) => pick(*sex, "genro", "nora", "genro/nora"),
            (1, 1) => pick(*sex, "cunhado", "cunhada", "cunhado/cunhada"),
            (1, 0) => pick(*sex, "padrasto", "madrasta", "padrasto/madrasta"),
            _ => format!(
                "{} {} {}{}",
                partner_name(kind, *sex),
                of(b.sex),
                blood_name(b.ga, b.gb, b.sex, b.half),
                side(b)
            ),
        },
        RelName::Distant => "parente afastado por afinidade".into(),
    }
}

pub(super) fn link(link: Link) -> String {
    match link {
        Link::Parent(sex) => pick(sex, "pai", "mãe", "progenitor"),
        Link::Child(sex) => pick(sex, "filho", "filha", "filho/filha"),
        Link::Partner(kind, sex) => partner_name(kind, sex),
    }
}

/// „mãe dele“, „filho dela“: krok na cestě s přivlastněním předchozí osobě.
pub(super) fn owned(label: &str, owner: Sex) -> String {
    match owner {
        Sex::Male => format!("{label} dele"),
        Sex::Female => format!("{label} dela"),
        Sex::Unknown => label.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(blood_name(2, 2, Sex::Male, false), "primo direito");
        assert_eq!(
            blood_name(3, 3, Sex::Female, false),
            "prima em segundo grau"
        );
        assert_eq!(blood_name(0, 4, Sex::Male, false), "trineto");
        assert_eq!(blood_name(3, 0, Sex::Female, false), "bisavó");
        assert_eq!(blood_name(5, 0, Sex::Male, false), "tetravô");
        assert_eq!(blood_name(3, 1, Sex::Male, false), "tio-avô");
        assert_eq!(blood_name(4, 1, Sex::Female, false), "tia-bisavó");
        assert_eq!(blood_name(1, 3, Sex::Male, false), "sobrinho-neto");
        assert_eq!(blood_name(1, 1, Sex::Female, true), "meia-irmã");
        assert_eq!(
            blood_name(2, 3, Sex::Male, false),
            "primo direito (uma geração abaixo)"
        );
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
            "mulher do tio do lado paterno"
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
                partner_sex: Sex::Male
            }),
            "prima direita do marido"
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
        assert_eq!(blood(rel(10, 0, M, None)), "eneavô");
        assert_eq!(
            blood(rel(11, 0, F, Some(F))),
            "antepassada da 11.ª geração do lado materno"
        );
        assert_eq!(blood(rel(11, 1, M, None)), "tio-eneavô");
        assert_eq!(
            blood(rel(12, 1, M, None)),
            "irmão de um antepassado da 11.ª geração"
        );
        assert_eq!(
            blood(rel(1, 12, F, None)),
            "descendente de um irmão ou irmã na 11.ª geração"
        );
    }
}
