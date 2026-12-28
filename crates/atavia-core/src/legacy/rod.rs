//! Čtení textového formátu `.rod` (Ancestry 1.0.17 až 1.0.20). Ještě starší tvar
//! čte modul `rod_tags`, posunuté znaky verzí 1.0.17 a 1.0.18 vrátí `rod_shifted`.
//!
//! Soubor je posloupnost řádků: klíč v hranatých závorkách (`[jmeno]`) a za ním
//! hodnota, u seznamů nejdřív počet položek. `<osoba>` a `<svatba>` začínají nový
//! záznam. Neznámé řádky se přeskakují stejně jako ve staré verzi.

use super::text::clean;
use super::{
    LegacyGroup, LegacyMedia, LegacyMediaKind, LegacyPartnership, LegacyPeriod, LegacyPerson,
    LegacyTree,
};

struct Lines<'a> {
    lines: std::vec::IntoIter<&'a str>,
}

impl Lines<'_> {
    fn next(&mut self) -> Option<String> {
        self.lines.next().map(|l| clean(l.trim_end_matches('\r')))
    }

    fn value(&mut self) -> String {
        self.next().unwrap_or_default()
    }

    fn int(&mut self) -> i64 {
        self.value().trim().parse().unwrap_or(0)
    }

    fn flag(&mut self) -> bool {
        self.value().trim() == "1"
    }

    fn list(&mut self) -> Vec<String> {
        let n = self.int().max(0);
        (0..n).map(|_| self.value()).collect()
    }
}

/// Staré uložení data po složkách (`[narozDen]`, `[narozMesic]`, `[narozRok]`, `[narozAsi]`).
#[derive(Default)]
struct DateParts {
    day: String,
    month: String,
    year: String,
    about: bool,
}

impl DateParts {
    fn to_text(&self) -> String {
        // Ancestry 1 ukládalo neznámou složku jako „?“.
        fn part(s: &str) -> &str {
            let s = s.trim();
            if s == "?" { "" } else { s }
        }
        let core = match (part(&self.day), part(&self.month), part(&self.year)) {
            (_, _, "") => return String::new(),
            ("", "", y) => y.to_string(),
            ("", m, y) => format!("{m}.{y}"),
            (d, m, y) => format!("{d}.{m}.{y}"),
        };
        if self.about {
            format!("okolo {core}")
        } else {
            core
        }
    }
}

fn read_media(l: &mut Lines, kind: LegacyMediaKind, tree: &mut LegacyTree) {
    let count = l.int().max(0);
    for _ in 0..count {
        let mut first = l.value();
        let mut link = None;
        if first.trim().parse::<i64>().is_err() {
            // "ext" + cesta + číslo
            link = Some(l.value());
            first = l.value();
        }
        let number = first.trim().parse().unwrap_or(-1);
        let name = l.value();
        let year = l.value();
        let file_type = if kind == LegacyMediaKind::File {
            l.value()
        } else {
            "jpg".to_string()
        };
        let comment = l.list();
        tree.media.push(LegacyMedia {
            kind,
            number,
            name,
            year,
            comment,
            file_type,
            linked_path: link,
            data: None,
            archive_path: None,
        });
    }
}

fn numbers(l: &mut Lines) -> Vec<i64> {
    l.list()
        .iter()
        .filter_map(|s| s.trim().parse().ok())
        .collect()
}

fn period(l: &mut Lines) -> LegacyPeriod {
    LegacyPeriod {
        text: l.value(),
        from: l.value(),
        to: l.value(),
        primary: false,
        coords: None,
    }
}

/// Rozebere text souboru `.rod`. Vrací rodokmen a čísla osob s portrétem v adresáři `hlavy`.
pub(super) fn parse(text: &str) -> (LegacyTree, Vec<i64>) {
    let mut tree = LegacyTree {
        format: "rod",
        ..Default::default()
    };
    let mut heads = Vec::new();
    let all: Vec<&str> = text.lines().collect();
    if let Some(v) = all.get(2).and_then(|l| l.trim().strip_prefix("verze ")) {
        tree.saved_by = v.trim().to_string();
    }
    let mut l = Lines {
        lines: all.into_iter(),
    };

    let mut person: Option<LegacyPerson> = None;
    let mut partnership: Option<LegacyPartnership> = None;
    let mut birth = DateParts::default();
    let mut death = DateParts::default();
    let mut wedding = DateParts::default();
    let mut divorce = DateParts::default();
    let mut head_flag = false;

    let finish_person = |p: &mut Option<LegacyPerson>,
                         tree: &mut LegacyTree,
                         heads: &mut Vec<i64>,
                         birth: &mut DateParts,
                         death: &mut DateParts,
                         head_flag: &mut bool| {
        if let Some(mut p) = p.take() {
            if p.birth_date.is_empty() {
                p.birth_date = birth.to_text();
            }
            if p.death_date.is_empty() {
                p.death_date = death.to_text();
            }
            if *head_flag && p.head_link.is_none() {
                heads.push(p.number);
            }
            tree.people.push(p);
        }
        *birth = DateParts::default();
        *death = DateParts::default();
        *head_flag = false;
    };
    let finish_partnership = |s: &mut Option<LegacyPartnership>,
                              tree: &mut LegacyTree,
                              wedding: &mut DateParts,
                              divorce: &mut DateParts| {
        if let Some(mut s) = s.take() {
            if s.wedding_date.is_empty() {
                s.wedding_date = wedding.to_text();
            }
            if s.divorce_date.is_empty() {
                s.divorce_date = divorce.to_text();
            }
            tree.partnerships.push(s);
        }
        *wedding = DateParts::default();
        *divorce = DateParts::default();
    };

    while let Some(word) = l.next() {
        let word = word.trim().to_string();
        // Záznamy osob a svateb
        match word.as_str() {
            "<osoba>" => {
                finish_person(
                    &mut person,
                    &mut tree,
                    &mut heads,
                    &mut birth,
                    &mut death,
                    &mut head_flag,
                );
                finish_partnership(&mut partnership, &mut tree, &mut wedding, &mut divorce);
                person = Some(LegacyPerson {
                    male: true,
                    ..Default::default()
                });
                continue;
            }
            "<svatba>" => {
                finish_person(
                    &mut person,
                    &mut tree,
                    &mut heads,
                    &mut birth,
                    &mut death,
                    &mut head_flag,
                );
                finish_partnership(&mut partnership, &mut tree, &mut wedding, &mut divorce);
                partnership = Some(LegacyPartnership::default());
                continue;
            }
            "<zobrazeni>" => {
                finish_person(
                    &mut person,
                    &mut tree,
                    &mut heads,
                    &mut birth,
                    &mut death,
                    &mut head_flag,
                );
                finish_partnership(&mut partnership, &mut tree, &mut wedding, &mut divorce);
                while let Some(w) = l.next() {
                    if w.trim() == "</zobrazeni>" {
                        break;
                    }
                }
                let warning = tr!("legacy.views_not_converted");
                if !tree.warnings.contains(&warning) {
                    tree.warnings.push(warning);
                }
                continue;
            }
            _ => {}
        }

        if let Some(s) = partnership.as_mut() {
            match word.as_str() {
                "[partner1]" => s.partner1 = l.int(),
                "[partner2]" => s.partner2 = l.int(),
                "[tag1]" => s.order1 = l.int(),
                "[tag2]" => s.order2 = l.int(),
                "[typ]" => s.kind = l.int().clamp(0, 2) as u8,
                "[obradText]" => s.wedding_date = l.value(),
                "[obradDen]" => wedding.day = l.value(),
                "[obradMesic]" => wedding.month = l.value(),
                "[obradRok]" => wedding.year = l.value(),
                "[obradAsi]" | "[svatbaAsi]" => wedding.about = l.flag(),
                "[svatbaMisto]" => s.wedding_place = l.value(),
                "[oddavajiciKnez]" => s.priest = l.value(),
                "[svedkove]" => s.witnesses = l.value(),
                "[rozvodText]" => s.divorce_date = l.value(),
                "[rozvodDen]" => divorce.day = l.value(),
                "[rozvodMesic]" => divorce.month = l.value(),
                "[rozvodRok]" => divorce.year = l.value(),
                "[rozvodAsi]" => divorce.about = l.flag(),
                _ => {}
            }
            continue;
        }

        if let Some(p) = person.as_mut() {
            match word.as_str() {
                "[cislo]" => p.number = l.int(),
                "[identifikator]" => p.id = l.value(),
                "[zamek]" => p.locked = l.flag(),
                "[jmeno]" => p.first_name = l.value(),
                "[prijmeni]" => p.last_name = l.value(),
                "[rodnePrijmeni]" => p.birth_name = l.value(),
                "[pohlavi]" => p.male = l.flag(),
                "[titulPred]" => p.prefix = l.value(),
                "[titulZa]" => p.suffix = l.value(),
                "[zije]" => p.living = l.flag(),
                "[narozText]" => p.birth_date = l.value(),
                "[narozDen]" => birth.day = l.value(),
                "[narozMesic]" => birth.month = l.value(),
                "[narozRok]" => birth.year = l.value(),
                "[narozAsi]" => birth.about = l.flag(),
                "[narozMisto]" => p.birth_place = l.value(),
                "[smrtText]" => p.death_date = l.value(),
                "[smrtDen]" => death.day = l.value(),
                "[smrtMesic]" => death.month = l.value(),
                "[smrtRok]" => death.year = l.value(),
                "[smrtAsi]" => death.about = l.flag(),
                "[smrtMisto]" => p.death_place = l.value(),
                "[smrtPohreb]" => p.burial_place = l.value(),
                "[smrtPricina]" => p.death_cause = l.value(),
                "[hlava]" => head_flag = l.flag(),
                "[hlavaOdkazem]" => {
                    if l.flag() {
                        head_flag = true;
                        p.head_link.get_or_insert_with(String::new);
                    }
                }
                "[hlavaOdkaz]" => p.head_link = Some(l.value()),
                "[otec]" => p.father = Some(l.int()),
                "[matka]" => p.mother = Some(l.int()),
                "[bydliste]" => p.residences.push(period(&mut l)),
                "[vzdelani]" => p.educations.push(period(&mut l)),
                "[povolani]" => p.occupations.push(period(&mut l)),
                "[vyznani]" => p.religion = l.value(),
                "[krest]" => p.christening = l.value(),
                "[kmotr1]" => p.godparent1 = l.value(),
                "[kmotr2]" => p.godparent2 = l.value(),
                "[narodnost]" => p.nationality = l.value(),
                "[statniPrislusnost]" => p.citizenship = l.value(),
                "[email1]" => p.emails[0] = l.value(),
                "[email2]" => p.emails[1] = l.value(),
                "[telefon1]" => p.phones[0] = l.value(),
                "[telefon2]" => p.phones[1] = l.value(),
                "[www1]" => p.webs[0] = l.value(),
                "[www2]" => p.webs[1] = l.value(),
                "[datumVlozeni]" => p.insert_date = l.value(),
                "[posledniZmena]" => p.last_change = l.value(),
                "[user1]" => p.user[0] = l.value(),
                "[user2]" => p.user[1] = l.value(),
                "[user3]" => p.user[2] = l.value(),
                "[user4]" => p.user[3] = l.value(),
                "[user5]" => p.user[4] = l.value(),
                "[doplnujiciTexty]" => p.additional_text = l.list(),
                "[matriky]" => p.registry_text = l.list(),
                "[foto]" => p.photos = numbers(&mut l),
                "[dokumenty]" => p.documents = numbers(&mut l),
                "[soubory]" => p.files = numbers(&mut l),
                _ => {}
            }
            continue;
        }

        // Údaje o rodokmenu (před první osobou)
        let g = &mut tree.general;
        match word.as_str() {
            "[aktivni]" => g.active_person = l.value().trim().parse().ok(),
            "[nazev]" => g.name = l.value(),
            "[autor]" => g.author = l.value(),
            "[vytvoreno]" => g.created = l.value(),
            "[spolupracovali]" => g.coworkers = l.value(),
            "[rodUser1]" => g.user_labels[0] = l.value(),
            "[rodUser2]" => g.user_labels[1] = l.value(),
            "[rodUser3]" => g.user_labels[2] = l.value(),
            "[rodUser4]" => g.user_labels[3] = l.value(),
            "[rodUser5]" => g.user_labels[4] = l.value(),
            "[dalsiUdaje]" => g.additional_info = l.list(),
            "[fotky]" => read_media(&mut l, LegacyMediaKind::Photo, &mut tree),
            "[dokumenty]" => read_media(&mut l, LegacyMediaKind::Document, &mut tree),
            "[soubory]" => read_media(&mut l, LegacyMediaKind::File, &mut tree),
            "[skupiny]" => {
                let count = l.int().max(0);
                for _ in 0..count {
                    let name = l.value();
                    let members = numbers(&mut l);
                    tree.groups.push(LegacyGroup { name, members });
                }
            }
            _ => {}
        }
    }
    finish_person(
        &mut person,
        &mut tree,
        &mut heads,
        &mut birth,
        &mut death,
        &mut head_flag,
    );
    finish_partnership(&mut partnership, &mut tree, &mut wedding, &mut divorce);
    (tree, heads)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "Ancestry - ulozeny stav - nemente! -  do not change this file!\r\n\
Autor\r\nverze 1.0.20\r\n\r\n<obecne>\r\n[aktivni]\r\n2\r\n[nazev]\r\nNovákovi\r\n[rodUser1]\r\nUživ.def.:\r\n\
[fotky]\r\n2\r\n0\r\nSvatba\r\n1920\r\n1\r\nkomentář\r\next\r\nC:\\foto.jpg\r\n1\r\nOdkaz\r\n\r\n0\r\n\
[skupiny]\r\n1\r\nRodina\r\n2\r\n1\r\n2\r\n\
<osoba>\r\n[cislo]\r\n1\r\n[identifikator]\r\n1\r\n[jmeno]\r\nJan\r\n[prijmeni]\r\nNovák\r\n[pohlavi]\r\n1\r\n[zije]\r\n0\r\n\
[narozDen]\r\n12\r\n[narozMesic]\r\n3\r\n[narozRok]\r\n1890\r\n[narozAsi]\r\n0\r\n[hlava]\r\n1\r\n\
[povolani]\r\npekař\r\n1910\r\n\r\n[doplnujiciTexty]\r\n1\r\nporodní asistentka\r\n[foto]\r\n1\r\n0\r\n\
<osoba>\r\n[cislo]\r\n2\r\n[jmeno]\r\nMarie\r\n[pohlavi]\r\n0\r\n[zije]\r\n1\r\n\
[smrtDen]\r\n?\r\n[smrtMesic]\r\n?\r\n[smrtRok]\r\n?\r\n[narozDen]\r\n?\r\n[narozMesic]\r\n?\r\n[narozRok]\r\n1895\r\n\
<osoba>\r\n[cislo]\r\n3\r\n[jmeno]\r\nPetr\r\n[pohlavi]\r\n1\r\n[otec]\r\n1\r\n[matka]\r\n2\r\n\
<svatba>\r\n[partner1]\r\n1\r\n[partner2]\r\n2\r\n[tag1]\r\n0\r\n[tag2]\r\n0\r\n[typ]\r\n1\r\n[obradText]\r\n5.5.1915\r\n[svedkove]\r\nPetr, Pavel\r\n\
<zobrazeni>\r\n[nazev]\r\nStrom\r\n[typ]\r\n2\r\n</zobrazeni>\r\n";

    #[test]
    fn parses_sample() {
        let (tree, heads) = parse(SAMPLE);
        assert_eq!(tree.saved_by, "1.0.20");
        assert_eq!(tree.general.name, "Novákovi");
        assert_eq!(tree.general.active_person, Some(2));
        assert_eq!(tree.media.len(), 2);
        assert_eq!(tree.media[0].comment, vec!["komentář"]);
        assert_eq!(tree.media[1].linked_path.as_deref(), Some("C:\\foto.jpg"));
        assert_eq!(tree.media[1].number, 1);
        assert_eq!(tree.groups[0].members, vec![1, 2]);
        assert_eq!(tree.people.len(), 3);
        let jan = &tree.people[0];
        assert_eq!(jan.birth_date, "12.3.1890");
        assert!(jan.male && !jan.living);
        assert_eq!(jan.occupations[0].text, "pekař");
        assert_eq!(jan.occupations[0].from, "1910");
        assert_eq!(jan.additional_text, vec!["porodní asistentka"]);
        assert_eq!(jan.photos, vec![0]);
        assert!(!tree.people[1].male);
        // neznámé složky data („?“) se nepřevádějí
        assert_eq!(tree.people[1].death_date, "");
        assert_eq!(tree.people[1].birth_date, "1895");
        assert_eq!(tree.people[2].mother, Some(2));
        assert_eq!(heads, vec![1]);
        assert_eq!(tree.partnerships.len(), 1);
        assert_eq!(tree.partnerships[0].witnesses, "Petr, Pavel");
        assert_eq!(tree.partnerships[0].kind, 1);
        assert_eq!(tree.warnings.len(), 1);
    }
}
