//! Svatby a rodiče: rekordy v rodině v programu i na webu, na vymyšlených osobách.

use std::sync::atomic::{AtomicUsize, Ordering};

use atavia_core::calendar::{RecordGroup, TreeStatistics, Ymd};
use atavia_core::gedcom::{GedcomImportOptions, import_file};
use atavia_core::web::site::{Field, FieldRule, Hide, Profile};
use atavia_core::web::{SiteOptions, generate};
use atavia_core::{EventData, Name, NameKind, PersonData, Sex, Store};

/// Osoba: jméno, pohlaví, narození, úmrtí („“ = bez údaje, „?“ = zemřelá bez data).
type P<'a> = (&'a str, char, &'a str, &'a str);
/// Rodina: muž, žena, svatba, rozvod, děti (s „!“ adoptované).
type F<'a> = (usize, usize, &'a str, &'a str, &'a [&'a str]);

fn tree(people: &[P], families: &[F]) -> Store {
    let mut ged = String::from("0 HEAD\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n");
    let index = |name: &str| people.iter().position(|p| p.0 == name).unwrap() + 1;
    for (i, (name, sex, born, died)) in people.iter().enumerate() {
        ged += &format!(
            "0 @I{}@ INDI\n1 NAME {name} /Zkušební/\n1 SEX {sex}\n",
            i + 1
        );
        if !born.is_empty() {
            ged += &format!("1 BIRT\n2 DATE {born}\n");
        }
        match *died {
            "" => {}
            "?" => ged += "1 DEAT Y\n",
            d => ged += &format!("1 DEAT\n2 DATE {d}\n"),
        }
        for (n, f) in families.iter().enumerate() {
            for c in f.4 {
                if index(c.trim_start_matches('!')) == i + 1 {
                    ged += &format!("1 FAMC @F{}@\n", n + 1);
                    if c.starts_with('!') {
                        ged += "2 PEDI adopted\n";
                    }
                }
            }
        }
    }
    for (n, (man, woman, wedding, divorce, children)) in families.iter().enumerate() {
        ged += &format!("0 @F{}@ FAM\n1 HUSB @I{man}@\n1 WIFE @I{woman}@\n", n + 1);
        if !wedding.is_empty() {
            ged += &format!("1 MARR\n2 DATE {wedding}\n");
        }
        if !divorce.is_empty() {
            ged += &format!("1 DIV\n2 DATE {divorce}\n");
        }
        for c in *children {
            ged += &format!("1 CHIL @I{}@\n", index(c.trim_start_matches('!')));
        }
    }
    ged += "0 TRLR\n";
    // testy běží souběžně, každý strom má vlastní soubor
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "atavia-family-records-{}-{}.ged",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, ged).unwrap();
    let (store, _) = import_file(&path, &GedcomImportOptions::default()).unwrap();
    std::fs::remove_file(&path).unwrap();
    store
}

fn stats(s: &Store) -> TreeStatistics {
    s.tree_statistics(Ymd::new(2026, 12, 21).unwrap()).unwrap()
}

/// „Jan Zkušební: 30 let …“, nebo prázdný text, když rekord není.
fn rec(groups: &[RecordGroup], label: &str) -> String {
    groups
        .iter()
        .flat_map(|g| &g.records)
        .find(|r| r.label == label)
        .map(|r| {
            let who: Vec<&str> = r
                .persons
                .iter()
                .map(|p| p.name.split(' ').next().unwrap())
                .collect();
            format!("{}: {}", who.join("+"), r.value.replace('\u{a0}', " "))
        })
        .unwrap_or_default()
}

fn page(s: &Store, options: &SiteOptions) -> String {
    let site = generate(s, options).unwrap();
    let f = site.files.iter().find(|f| f.path == "statistika.html");
    String::from_utf8(f.unwrap().data.clone()).unwrap()
}

/// Čtyři generace: Adam a Berta, Cyril a Dora, Emil a Fany, Gustav.
fn four_generations() -> Store {
    tree(
        &[
            ("Adam", 'M', "1 JAN 1800", "1 JAN 1845"),
            ("Berta", 'F', "1805", "1 JAN 1890"),
            ("Cyril", 'M', "1 JAN 1830", "?"),
            ("Dora", 'F', "13 MAR 1832", "1 JUN 1900"),
            ("Emil", 'M', "1 JUL 1850", "1 JAN 1920"),
            ("Fany", 'F', "1 JAN 1855", "1 JAN 1930"),
            ("Gustav", 'M', "5 MAY 1880", "1 JAN 1881"),
            ("Adopt", 'M', "1 JAN 1840", "1 JAN 1841"),
        ],
        &[
            (1, 2, "1 FEB 1825", "", &["Cyril", "!Adopt"]),
            (3, 4, "1 FEB 1849", "", &["Emil"]),
            (5, 6, "1 FEB 1879", "2 FEB 1880", &["Gustav"]),
        ],
    )
}

#[test]
fn weddings_and_marriages() {
    let g = stats(&four_generations()).highlights.family_records;
    assert_eq!(
        rec(&g, "Nejmladší nevěsta"),
        "Dora: 16 let 10 měsíců 19 dní (6 169 dní)"
    );
    assert_eq!(
        rec(&g, "Nejstarší nevěsta"),
        "Fany: 24 let 1 měsíc (8 797 dní)"
    );
    // rozvod ukončí manželství dřív než úmrtí; Cyrilovo úmrtí nemá datum, délka není známa
    assert_eq!(
        rec(&g, "Nejkratší manželství"),
        "Emil+Fany: 1 rok 1 den (366 dní)"
    );
    assert!(rec(&g, "Nejdelší manželství").starts_with("Adam+Berta: 19 let 11 měsíců"));
}

#[test]
fn only_own_children_and_living_grandparents() {
    let g = stats(&four_generations()).highlights.family_records;
    let titles: Vec<&str> = g.iter().map(|g| g.title.as_str()).collect();
    assert_eq!(titles, ["Svatby", "Rodiče", "Prarodiče", "Praprarodiče"]);
    // Adoptovi by bylo 40 let, ale není vlastní
    assert_eq!(rec(&g, "Nejstarší otec"), "Adam: 30 let (10 957 dní)");
    // Adam zemřel před narozením vnuka
    assert!(!rec(&g, "Nejmladší děda").contains("Adam"));
    // o Cyrilovi se neví, jestli se vnoučete dožil: nejstarší být nemůže
    assert!(rec(&g, "Nejmladší děda").starts_with("Cyril: 50 let"));
    assert_eq!(rec(&g, "Nejstarší děda"), "");
    // jen rok narození
    assert_eq!(rec(&g, "Nejmladší babička"), "Berta: 45 ±1 rok");
    assert_eq!(rec(&g, "Nejstarší prababička"), "Berta: 75 ±1 rok");
    assert_eq!(
        rec(&g, "Nejvyšší věk prababičky při prvním pravnoučeti"),
        "Berta: 75 ±1 rok"
    );
}

#[test]
fn year_only_and_forgotten_death() {
    let mut s = Store::in_memory().unwrap();
    for (given, living, born, died) in [
        ("Rok", true, "1923", ""),
        ("Presny", true, "14.12.1929", ""),
        // nejspíš jen nemá zapsané úmrtí
        ("Zapomenuty", true, "1850", ""),
        ("Mrtvy", false, "1801", "1900"),
        ("Stejny", false, "1.1.1801", "1.1.1900"),
    ] {
        let events = [("birth", born), ("death", died)]
            .into_iter()
            .filter(|(_, date)| !date.is_empty())
            .map(|(kind, date)| EventData {
                kind: kind.into(),
                date: date.into(),
                ..Default::default()
            })
            .collect();
        s.create_person(&PersonData {
            sex: Some(Sex::Male),
            living,
            names: vec![Name {
                given: given.into(),
                surname: "Zkušební".into(),
                kind: NameKind::Primary,
                ..Default::default()
            }],
            events,
            ..Default::default()
        })
        .unwrap();
    }
    let men = &stats(&s).groups[0];
    let show = |a: &Option<atavia_core::calendar::stats::PersonAge>| {
        let a = a.as_ref().unwrap();
        format!("{}: {}", a.person.name, a.age)
    };
    assert_eq!(show(&men.oldest_living), "Rok Zkušební: 103 ±1 rok");
    // při stejném věku má přednost přesné datum
    assert_eq!(show(&men.oldest_deceased), "Stejny Zkušební: 99 let");

    let html = page(&s, &SiteOptions::default());
    assert!(html.contains("<dt>Nejstarší žijící</dt><dd>"));
    let oldest = html.split("Nejstarší žijící</dt>").nth(1).unwrap();
    let oldest = oldest.split("</dd>").next().unwrap();
    assert!(
        oldest.contains("±1 rok") && oldest.contains("Rok Zkušební"),
        "{oldest}"
    );
    // na webu bez žijících se o nikom nepíše, že žije
    let mut privacy = Profile::Public.privacy();
    privacy.omit_living = true;
    let html = page(
        &s,
        &SiteOptions {
            privacy,
            ..Default::default()
        },
    );
    assert!(!html.contains("Nejstarší žijící"));
}

#[test]
fn web_follows_privacy() {
    let s = four_generations();
    let html = page(&s, &SiteOptions::default());
    let section = html.split("family-records").nth(1).unwrap();
    let section = section.split("</section>").next().unwrap();
    assert!(section.contains("Nejstarší prababička") && section.contains("75 ±1 rok"));
    let hide = |field: Field| {
        let mut privacy = Profile::Public.privacy();
        privacy.rules.retain(|r| r.field != field);
        privacy.rules.push(FieldRule {
            field,
            hide: Hide::Always,
        });
        page(
            &s,
            &SiteOptions {
                privacy,
                ..Default::default()
            },
        )
    };
    assert!(!hide(Field::Birth).contains("Nejmladší nevěsta"));
    let html = hide(Field::MarriageDate);
    assert!(!html.contains("Nejdelší manželství") && html.contains("Nejmladší matka"));
}

#[test]
fn impossible_ages_are_skipped() {
    let s = tree(
        &[
            // překlep v roce narození
            ("Adam", 'M', "20", "1 JAN 1866"),
            ("Berta", 'F', "1 JAN 1840", "1 JAN 1900"),
            ("Cyril", 'M', "1 JAN 1841", "1 JAN 1901"),
            ("Dora", 'F', "1 JAN 1820", "1 JAN 1880"),
        ],
        &[
            (1, 2, "1 JAN 1840", "", &["Cyril"]),
            (3, 4, "1 JAN 1863", "", &[]),
        ],
    );
    let stats = stats(&s);
    let g = &stats.highlights.family_records;
    assert!(rec(g, "Nejmladší nevěsta").starts_with("Dora: 43 let"));
    assert!(rec(g, "Nejstarší ženich").starts_with("Cyril: 22 let"));
    assert_eq!(rec(g, "Nejmladší matka") + &rec(g, "Nejstarší otec"), "");
    let oldest = stats.groups[0].oldest_deceased.as_ref().unwrap();
    assert_eq!(oldest.person.name, "Cyril Zkušební");
}
