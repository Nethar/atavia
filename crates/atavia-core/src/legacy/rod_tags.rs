//! Čtení nejstaršího tvaru `.rod`, který ukládal program ve verzích 1.0.13 až 1.0.16.
//!
//! Na pátém řádku je název rodokmenu, údaje začínají za řádkem `<=start>`. Každý údaj
//! tvoří tři řádky: `<jmeno>`, hodnota a `</jmeno>`. Svatby má zapsané každý z partnerů
//! zvlášť. Fotky, dokumenty, zvuky a poznámky leží v adresářích `<název>/osoba<číslo>`
//! vedle souboru.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::text::{clean, decode};
use super::{
    LegacyMedia, LegacyMediaKind, LegacyPartnership, LegacyPeriod, LegacyPerson, LegacyTree,
    UNKNOWN_PERSON,
};
use crate::calendar::Ymd;

/// Verze programu z třetího řádku souboru (`verze 1.0.16`).
fn version(text: &str) -> Option<&str> {
    text.lines().nth(2)?.trim().strip_prefix("verze ")
}

/// Je to tvar se značkami na samostatných řádcích? Novější tvar má klíče v hranatých závorkách.
pub(super) fn detect(text: &str) -> bool {
    for line in text.lines().map(str::trim) {
        match line {
            "<=start>" | "<cislo>" => return true,
            "<obecne>" | "[cislo]" => return false,
            _ => {}
        }
    }
    false
}

/// Verze souboru, pokud je starší než 1.0.13 (takové soubory nenačetla ani Ancestry 1).
pub(super) fn too_old(text: &str) -> Option<String> {
    let version = version(text)?.trim();
    let release: u32 = version
        .strip_prefix("1.0.")?
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .ok()?;
    let newer_form = text.lines().any(|l| l.trim() == "[cislo]");
    (release <= 12 && !newer_form).then(|| version.to_string())
}

struct Lines<'a> {
    lines: std::iter::Peekable<std::str::Lines<'a>>,
}

impl Lines<'_> {
    fn next(&mut self) -> Option<String> {
        self.lines.next().map(clean)
    }

    /// Hodnota pod značkou `tag` a uzavírací řádek. Hodnota může chybět.
    fn value(&mut self, tag: &str) -> String {
        let end = tag.replacen('<', "</", 1);
        if self.lines.next_if(|l| l.trim() == end).is_some() {
            return String::new();
        }
        let value = self.next().unwrap_or_default();
        self.lines.next_if(|l| l.trim() == end);
        value
    }

    fn int(&mut self, tag: &str) -> Option<i64> {
        self.value(tag).trim().parse().ok()
    }

    fn period(&mut self, tag: &str) -> Option<LegacyPeriod> {
        let text = self.value(tag);
        (!text.trim().is_empty()).then(|| LegacyPeriod {
            text,
            ..Default::default()
        })
    }
}

/// Datum po složkách. `X` znamenalo, že událost nenastala (osoba žije, pár není oddán),
/// `?` neznámou složku.
#[derive(Default)]
struct DateParts {
    day: Option<String>,
    month: Option<String>,
    year: Option<String>,
}

impl DateParts {
    fn parts(&self) -> [&str; 3] {
        [&self.day, &self.month, &self.year].map(|p| p.as_deref().unwrap_or("").trim())
    }

    /// Je v souboru zapsaná aspoň jedna složka (třeba prázdná)?
    fn present(&self) -> bool {
        self.day.is_some() || self.month.is_some() || self.year.is_some()
    }

    fn crossed_out(&self) -> bool {
        self.parts().iter().any(|p| p.eq_ignore_ascii_case("x"))
    }

    /// Událost nastala: datum v souboru je a není přeškrtnuté.
    fn happened(&self) -> bool {
        self.present() && !self.crossed_out()
    }

    fn to_text(&self) -> String {
        let [day, month, year] = self.parts().map(|p| {
            if p.eq_ignore_ascii_case("x") || p.is_empty() {
                "?"
            } else {
                p
            }
        });
        match (day, month, year) {
            ("?", "?", "?") => String::new(),
            ("?", "?", y) => y.to_string(),
            ("?", m, y) => format!("{m}.{y}"),
            (d, m, y) => format!("{d}.{m}.{y}"),
        }
    }
}

/// Datum vložení je počet dní od 30. 12. 1899 (třeba `38277,58`). Převede se na tvar
/// `17.10.2004 14:05:22`; nesmyslné hodnoty se vynechají.
fn insert_date(value: &str) -> String {
    let Ok(serial) = value.trim().replace(',', ".").parse::<f64>() else {
        return String::new();
    };
    // 1. 1. 1990 až 31. 12. 2099
    if !(32874.0..73051.0).contains(&serial) {
        return String::new();
    }
    let seconds = (serial * 86400.0).round() as i64;
    let (days, time) = (seconds / 86400, seconds % 86400);
    let Ymd { year, month, day } = Ymd::from_days(days - 25569);
    format!(
        "{day}.{month}.{year} {}:{:02}:{:02}",
        time / 3600,
        time / 60 % 60,
        time % 60
    )
}

/// Počty příloh osoby; samotné soubory jsou v jejím adresáři.
#[derive(Default)]
struct Attachments {
    photos: i64,
    documents: i64,
    sounds: i64,
}

/// Svatba zapsaná u jedné osoby.
struct Wedding {
    partner: Option<i64>,
    data: LegacyPartnership,
}

fn read_weddings(l: &mut Lines) -> Vec<Wedding> {
    #[derive(Default)]
    struct Raw {
        partner: Option<i64>,
        place: String,
        wedding: DateParts,
        divorce: DateParts,
    }
    let mut raw: Vec<Raw> = Vec::new();
    while let Some(line) = l.next() {
        let tag = line.trim();
        match tag {
            "</svatby>" => break,
            "<svatba>" => {
                raw.push(Raw::default());
                continue;
            }
            _ => {}
        }
        let Some(w) = raw.last_mut() else { continue };
        match tag {
            "<partner>" => w.partner = l.int(tag),
            "<sv_den>" => w.wedding.day = Some(l.value(tag)),
            "<sv_mesic>" => w.wedding.month = Some(l.value(tag)),
            "<sv_rok>" => w.wedding.year = Some(l.value(tag)),
            "<sv_misto>" => w.place = l.value(tag),
            "<sv_xden>" => w.divorce.day = Some(l.value(tag)),
            "<sv_xmesic>" => w.divorce.month = Some(l.value(tag)),
            "<sv_xrok>" => w.divorce.year = Some(l.value(tag)),
            _ => {}
        }
    }
    raw.into_iter()
        .map(|w| Wedding {
            partner: w.partner,
            data: LegacyPartnership {
                kind: if w.wedding.crossed_out() {
                    0
                } else if w.divorce.happened() {
                    2
                } else {
                    1
                },
                wedding_date: w.wedding.to_text(),
                wedding_place: w.place,
                divorce_date: w.divorce.to_text(),
                ..Default::default()
            },
        })
        .collect()
}

fn read_person(l: &mut Lines) -> (LegacyPerson, Option<i64>, Attachments, Vec<Wedding>) {
    let mut p = LegacyPerson {
        male: true,
        ..Default::default()
    };
    let mut number = None;
    let mut files = Attachments::default();
    let mut weddings = Vec::new();
    let mut birth = DateParts::default();
    let mut death = DateParts::default();
    while let Some(line) = l.next() {
        let tag = line.trim();
        match tag {
            "</osoba>" => break,
            "<cislo>" => number = l.int(tag),
            "<pohlavi>" => p.male = l.value(tag).trim() == "1",
            "<jmeno>" => p.first_name = l.value(tag),
            "<prijm>" => p.last_name = l.value(tag),
            "<rodprijm>" => p.birth_name = l.value(tag),
            "<titulpred>" => p.prefix = l.value(tag),
            "<titulza>" => p.suffix = l.value(tag),
            "<naroz_den>" => birth.day = Some(l.value(tag)),
            "<naroz_mesic>" => birth.month = Some(l.value(tag)),
            "<naroz_rok>" => birth.year = Some(l.value(tag)),
            "<naroz_misto>" => p.birth_place = l.value(tag),
            "<smrt_den>" => death.day = Some(l.value(tag)),
            "<smrt_mesic>" => death.month = Some(l.value(tag)),
            "<smrt_rok>" => death.year = Some(l.value(tag)),
            "<smrt_misto>" => p.death_place = l.value(tag),
            "<smrt_pricina>" => p.death_cause = l.value(tag),
            "<pohreb>" => p.burial_place = l.value(tag),
            "<bydliste>" => p.residences.extend(l.period(tag)),
            "<vzdelani>" => p.educations.extend(l.period(tag)),
            "<povolani>" => p.occupations.extend(l.period(tag)),
            "<narodnost>" => p.nationality = l.value(tag),
            "<prislusnost>" => p.citizenship = l.value(tag),
            "<email>" => p.emails[0] = l.value(tag),
            "<telefon>" => p.phones[0] = l.value(tag),
            "<www>" => p.webs[0] = l.value(tag),
            "<vyznani>" => p.religion = l.value(tag),
            "<krest>" => p.christening = l.value(tag),
            "<kmotr1>" => p.godparent1 = l.value(tag),
            "<kmotr2>" => p.godparent2 = l.value(tag),
            "<user1>" => p.user[0] = l.value(tag),
            "<user2>" => p.user[1] = l.value(tag),
            "<user3>" => p.user[2] = l.value(tag),
            "<user4>" => p.user[3] = l.value(tag),
            "<user5>" => p.user[4] = l.value(tag),
            "<vlozeni>" => p.insert_date = insert_date(&l.value(tag)),
            "<otec>" => p.father = l.int(tag),
            "<matka>" => p.mother = l.int(tag),
            "<svatby>" => weddings = read_weddings(l),
            "<fotky>" => files.photos = l.int(tag).unwrap_or(0),
            "<dok>" => files.documents = l.int(tag).unwrap_or(0),
            "<zv>" => files.sounds = l.int(tag).unwrap_or(0),
            _ => {}
        }
    }
    p.birth_date = birth.to_text();
    p.death_date = death.to_text();
    p.living = !death.happened();
    (p, number, files, weddings)
}

/// Každý svazek je v souboru dvakrát, u obou partnerů. Spojí je do jednoho; co chybí
/// v prvním zápisu, doplní druhý.
fn join_weddings(
    weddings: Vec<(i64, Vec<Wedding>)>,
    known: &HashSet<i64>,
) -> Vec<LegacyPartnership> {
    let mut unions: Vec<LegacyPartnership> = Vec::new();
    // (osoba, partner, kolikátý svazek téže dvojice) → svazek
    let mut index: HashMap<(i64, i64, usize), usize> = HashMap::new();
    for (person, list) in weddings {
        let mut nth: HashMap<i64, usize> = HashMap::new();
        for (order, Wedding { partner, mut data }) in list.into_iter().enumerate() {
            let partner = partner.filter(|p| known.contains(p) || *p > 0);
            let Some(partner) = partner else {
                // svatba bez partnera se nechá, jen když o ní něco víme
                if !data.wedding_date.is_empty()
                    || !data.wedding_place.trim().is_empty()
                    || !data.divorce_date.is_empty()
                {
                    data.partner1 = person;
                    data.partner2 = UNKNOWN_PERSON;
                    data.order1 = order as i64;
                    unions.push(data);
                }
                continue;
            };
            let n = nth.entry(partner).or_default();
            let key = (partner, person, *n);
            *n += 1;
            if partner != person
                && let Some(&i) = index.get(&key)
            {
                let first = &mut unions[i];
                first.order2 = order as i64;
                first.kind = first.kind.max(data.kind);
                for (to, from) in [
                    (&mut first.wedding_date, data.wedding_date),
                    (&mut first.wedding_place, data.wedding_place),
                    (&mut first.divorce_date, data.divorce_date),
                ] {
                    if to.trim().is_empty() {
                        *to = from;
                    }
                }
                continue;
            }
            index.insert((person, partner, key.2), unions.len());
            data.partner1 = person;
            data.partner2 = partner;
            data.order1 = order as i64;
            unions.push(data);
        }
    }
    unions
}

/// Soubory v adresáři podle jména malými písmeny (Windows velikost písmen nerozlišují).
fn listing(dir: &Path) -> HashMap<String, PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return HashMap::new();
    };
    entries
        .flatten()
        .map(|e| (e.file_name().to_string_lossy().to_lowercase(), e.path()))
        .collect()
}

fn read_lines(path: Option<&PathBuf>) -> Vec<String> {
    path.and_then(|p| std::fs::read(p).ok())
        .map(|bytes| decode(&bytes).lines().map(clean).collect())
        .unwrap_or_default()
}

/// Načte fotky, dokumenty, zvuky, portrét a poznámky osoby.
fn attach(
    tree: &mut LegacyTree,
    person: &mut LegacyPerson,
    counts: &Attachments,
    dirs: &HashMap<String, PathBuf>,
) {
    let dir = format!("osoba{}", person.number);
    let files = dirs.get(&dir).map(|d| listing(d)).unwrap_or_default();
    for (kind, count, file, captions, ext) in [
        (
            LegacyMediaKind::Photo,
            counts.photos,
            "foto",
            "popisek",
            "jpg",
        ),
        (
            LegacyMediaKind::Document,
            counts.documents,
            "dok",
            "popisdok",
            "jpg",
        ),
        (
            LegacyMediaKind::File,
            counts.sounds,
            "zvuk",
            "popiszv",
            "wav",
        ),
    ] {
        // poškozený počet nesmí načítání zdržet
        for i in 1..=count.min(10_000) {
            let name = format!("{file}{i}.{ext}");
            let Some(data) = files.get(&name).and_then(|p| std::fs::read(p).ok()) else {
                let who = format!("{} {}", person.first_name, person.last_name);
                tree.warnings.push(tr!(
                    "legacy.missing_file",
                    path = format!("{dir}/{name}"),
                    name = who.trim()
                ));
                continue;
            };
            let mut caption = read_lines(files.get(&format!("{captions}1{i}.rdk"))).into_iter();
            let number = tree.media.len() as i64;
            tree.media.push(LegacyMedia {
                kind,
                number,
                name: caption.next().unwrap_or_default(),
                year: caption.next().unwrap_or_default(),
                comment: read_lines(files.get(&format!("{captions}2{i}.rdk"))),
                file_type: ext.to_string(),
                linked_path: None,
                data: Some(data),
                archive_path: None,
            });
            match kind {
                LegacyMediaKind::Photo => person.photos.push(number),
                LegacyMediaKind::Document => person.documents.push(number),
                LegacyMediaKind::File => person.files.push(number),
            }
        }
    }
    person.head = files.get("hlava.jpg").and_then(|p| std::fs::read(p).ok());
    person.additional_text = read_lines(files.get("texty.rdk"));
}

/// Rozebere text souboru. `dir` je adresář s přílohami vedle souboru.
pub(super) fn parse(text: &str, dir: &Path) -> LegacyTree {
    let mut tree = LegacyTree {
        format: "rod",
        saved_by: version(text).unwrap_or_default().trim().to_string(),
        ..Default::default()
    };
    if let Some(name) = text.lines().nth(4).filter(|l| !l.trim().starts_with('<')) {
        tree.general.name = clean(name.trim());
    }
    let mut l = Lines {
        lines: text.lines().peekable(),
    };
    let mut people = Vec::new();
    while let Some(line) = l.next() {
        let tag = line.trim();
        let g = &mut tree.general;
        match tag {
            "</osoby>" => break,
            "<autor>" => g.author = l.value(tag),
            "<vytvoreno>" => g.created = l.value(tag),
            "<spolupracovali>" => g.coworkers = l.value(tag),
            "<username1>" => g.user_labels[0] = l.value(tag),
            "<username2>" => g.user_labels[1] = l.value(tag),
            "<username3>" => g.user_labels[2] = l.value(tag),
            "<username4>" => g.user_labels[3] = l.value(tag),
            "<username5>" => g.user_labels[4] = l.value(tag),
            "<osoba>" => people.push(read_person(&mut l)),
            _ => {}
        }
    }

    let known: HashSet<i64> = people.iter().filter_map(|p| p.1).collect();
    let mut free = known.iter().max().map_or(1, |n| n.saturating_add(1));
    let dirs = listing(dir);
    let mut weddings = Vec::new();
    for (mut p, number, counts, list) in people {
        p.number = number.unwrap_or_else(|| {
            free += 1;
            free - 1
        });
        p.id = p.number.to_string();
        // 0 a záporná čísla mimo soubor znamenají „nezadán“
        let real = |n: &i64| known.contains(n) || *n > 0;
        p.father = p.father.filter(real);
        p.mother = p.mother.filter(real);
        attach(&mut tree, &mut p, &counts, &dirs);
        weddings.push((p.number, list));
        tree.people.push(p);
    }
    tree.partnerships = join_weddings(weddings, &known);
    if let Some(info) = dirs.get("obecne").map(|d| listing(d)) {
        tree.general.additional_info = read_lines(info.get("info.rdk"));
    }
    tree
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_the_form() {
        assert!(detect("a\r\nb\r\nverze 1.0.16\r\n\r\nRod\r\n<=start>\r\n"));
        assert!(!detect(
            "a\nb\nverze 1.0.20\n\n<obecne>\n<osoba>\n[cislo]\n1\n"
        ));
        assert_eq!(too_old("a\nb\nverze 1.0.12\n").as_deref(), Some("1.0.12"));
        assert_eq!(too_old("a\nb\nverze 1.0.09b\n").as_deref(), Some("1.0.09b"));
        assert_eq!(too_old("a\nb\nverze 1.0.13\n"), None);
        assert_eq!(too_old("a\nb\n"), None);
    }

    #[test]
    fn converts_insert_date() {
        assert_eq!(insert_date("38277,5"), "17.10.2004 12:00:00");
        assert_eq!(insert_date("38277.25"), "17.10.2004 6:00:00");
        assert_eq!(insert_date("3.8045e+004"), "28.2.2004 0:00:00");
        assert_eq!(insert_date("38046"), "29.2.2004 0:00:00");
        assert_eq!(insert_date("0"), "");
        assert_eq!(insert_date("včera"), "");
    }

    #[test]
    fn dates_from_parts() {
        let date = |d: &str, m: &str, y: &str| DateParts {
            day: Some(d.into()),
            month: Some(m.into()),
            year: Some(y.into()),
        };
        assert_eq!(date("12", "3", "1890").to_text(), "12.3.1890");
        assert_eq!(date("?", "3", "1890").to_text(), "3.1890");
        assert_eq!(date("?", "?", "1890").to_text(), "1890");
        assert_eq!(date("12", "3", "?").to_text(), "12.3.?");
        assert_eq!(date("?", "?", "?").to_text(), "");
        assert!(date("?", "?", "?").happened());
        assert_eq!(date("X", "X", "X").to_text(), "");
        assert!(!date("?", "?", "x").happened());
        assert!(!DateParts::default().happened());
    }
}
