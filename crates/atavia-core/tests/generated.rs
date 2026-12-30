//! Testy na velkých vygenerovaných rodokmenech: uložení a znovuotevření,
//! náhodné úpravy se Zpět/Znovu, stromy a rychlost. Data jsou syntetická,
//! vznikají v kódu z pevného semínka, takže každý běh je stejný.

use std::time::Instant;

use atavia_core::{
    AttributeData, EventData, Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store,
    TreeLine, TreeOptions, UnionKind,
};

/// Jednoduchý deterministický generátor náhodných čísel (xorshift64*).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len() as u64) as usize]
    }
}

const MALE: &[&str] = &[
    "Jan",
    "Josef",
    "František",
    "Karel",
    "Václav",
    "Antonín",
    "Jiří",
    "Petr",
    "Tomáš",
    "Ondřej",
];
const FEMALE: &[&str] = &[
    "Marie",
    "Anna",
    "Ludmila",
    "Božena",
    "Věra",
    "Eva",
    "Jana",
    "Kateřina",
    "Alžběta",
    "Zdeňka",
];
const SURNAMES: &[(&str, &str)] = &[
    ("Novák", "Nováková"),
    ("Svoboda", "Svobodová"),
    ("Dvořák", "Dvořáková"),
    ("Černý", "Černá"),
    ("Procházka", "Procházková"),
    ("Kučera", "Kučerová"),
    ("Veselý", "Veselá"),
    ("Horák", "Horáková"),
];
const PLACES: &[&str] = &[
    "Brno", "Praha", "Olomouc", "Jihlava", "Tábor", "Kolín", "Písek", "Zlín",
];
const JOBS: &[&str] = &[
    "rolník",
    "kovář",
    "učitel",
    "tkadlena",
    "mlynář",
    "švadlena",
    "úředník",
];

fn date(rng: &mut Rng, year: i32) -> String {
    match rng.below(10) {
        0 => format!("okolo {year}"),
        1 => format!("{year}"),
        2 => String::new(),
        3 => format!("mezi {year} a {}", year + 2),
        _ => format!("{}.{}.{year}", 1 + rng.below(28), 1 + rng.below(12)),
    }
}

fn person(rng: &mut Rng, sex: Sex, surname: usize, born: i32) -> PersonData {
    let (given, surname) = match sex {
        Sex::Female => (rng.pick(FEMALE), SURNAMES[surname].1),
        _ => (rng.pick(MALE), SURNAMES[surname].0),
    };
    let dead = born < 1940 || rng.chance(10);
    let mut events = vec![EventData {
        kind: "birth".into(),
        date: date(rng, born),
        place: if rng.chance(80) {
            rng.pick(PLACES).into()
        } else {
            String::new()
        },
        ..Default::default()
    }];
    if dead {
        events.push(EventData {
            kind: "death".into(),
            date: {
                let year = born + 20 + rng.below(70) as i32;
                date(rng, year)
            },
            place: rng.pick(PLACES).into(),
            ..Default::default()
        });
    }
    if rng.chance(40) {
        events.push(EventData {
            kind: "occupation".into(),
            description: rng.pick(JOBS).into(),
            ..Default::default()
        });
    }
    if rng.chance(30) {
        events.push(EventData {
            kind: "residence".into(),
            place: rng.pick(PLACES).into(),
            date: format!("{} - {}", born + 20, born + 40),
            ..Default::default()
        });
    }
    let mut attributes = Vec::new();
    if rng.chance(30) {
        attributes.push(AttributeData {
            kind: "religion".into(),
            value: "římskokatolické".into(),
        });
    }
    PersonData {
        sex: Some(sex),
        living: !dead,
        names: vec![Name {
            given: given.into(),
            surname: surname.into(),
            prefix_title: if rng.chance(5) {
                "Ing.".into()
            } else {
                String::new()
            },
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events,
        attributes,
        ..Default::default()
    }
}

/// Vygeneruje rodokmen zhruba o `target` osobách přes běžné úpravy (jako uživatel).
fn generate(seed: u64, target: usize) -> Store {
    let mut rng = Rng(seed);
    let mut s = Store::in_memory().unwrap();
    // (osoba, pohlaví, příjmení, rok narození)
    let mut people: Vec<(i64, Sex, usize, i32)> = Vec::new();
    for i in 0..4 {
        let sur = i % SURNAMES.len();
        let id = s
            .create_person(&person(&mut rng, Sex::Male, sur, 1750))
            .unwrap();
        people.push((id, Sex::Male, sur, 1750));
    }
    let mut cursor = 0;
    while people.len() < target && cursor < people.len() {
        let (id, sex, sur, born) = people[cursor];
        cursor += 1;
        if born > 1990 || rng.chance(15) {
            continue;
        }
        let marriages = if rng.chance(12) { 2 } else { 1 };
        for _ in 0..marriages {
            let psex = if sex == Sex::Male {
                Sex::Female
            } else {
                Sex::Male
            };
            let psur = rng.below(SURNAMES.len() as u64) as usize;
            let pborn = born + rng.below(7) as i32 - 3;
            let partner = s
                .add_relative(
                    id,
                    Relative::Partner,
                    &RelativeSource::New(person(&mut rng, psex, psur, pborn)),
                )
                .unwrap();
            let card = s.person_card(id).unwrap().unwrap();
            let family = card
                .unions
                .iter()
                .find(|u| u.partner.as_ref().map(|p| p.id) == Some(partner))
                .unwrap()
                .family_id;
            let married = date(&mut rng, born + 22);
            s.update_family(
                family,
                if rng.chance(5) {
                    UnionKind::Divorced
                } else {
                    UnionKind::Married
                },
                &[EventData {
                    kind: "marriage".into(),
                    date: married,
                    place: rng.pick(PLACES).into(),
                    ..Default::default()
                }],
            )
            .unwrap();
            let child_sur = if sex == Sex::Male { sur } else { psur };
            for k in 0..rng.below(6) {
                let csex = if rng.chance(50) {
                    Sex::Male
                } else {
                    Sex::Female
                };
                let cborn = born + 23 + 2 * k as i32 + rng.below(2) as i32;
                let child = s
                    .add_relative(
                        id,
                        Relative::Child {
                            family: Some(family),
                        },
                        &RelativeSource::New(person(&mut rng, csex, child_sur, cborn)),
                    )
                    .unwrap();
                people.push((child, csex, child_sur, cborn));
            }
        }
        // občas nevlastní sourozenec
        if rng.chance(3) {
            let card = s.person_card(id).unwrap().unwrap();
            if let Some(f) = card.parents.first().and_then(|f| f.father.as_ref()) {
                let half = s
                    .add_relative(
                        id,
                        Relative::HalfSibling { parent: f.id },
                        &RelativeSource::New(person(&mut rng, Sex::Female, sur, born + 3)),
                    )
                    .unwrap();
                people.push((half, Sex::Female, sur, born + 3));
            }
        }
    }
    s
}

/// Pozorovatelný stav celého rodokmenu (seznam a karty všech osob).
fn snapshot(s: &Store) -> String {
    let mut out = format!("{:?}\n", s.person_summaries().unwrap());
    for id in s.person_ids().unwrap() {
        let mut card = s.person_card(id).unwrap().unwrap();
        card.changed_at = None;
        out += &format!("{card:?}\n");
    }
    out
}

#[test]
#[ignore = "pomalý test, spouští se v CI jen v main (cargo test -- --ignored)"]
fn large_tree_survives_save_and_reopen() {
    let s = generate(42, 1500);
    let count = s.stats().unwrap().people;
    assert!(count >= 1000, "vygenerováno jen {count} osob");

    let dir = std::env::temp_dir().join(format!("atavia-gen-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("velky.atavia");
    std::fs::remove_file(&path).ok();
    s.save_as(&path).unwrap();
    let reopened = Store::open(&path).unwrap();
    assert_eq!(snapshot(&s), snapshot(&reopened));
    std::fs::remove_dir_all(&dir).ok();
}

/// Nejkratší ze tří běhů: sdílený stroj v CI občas na chvíli zpomalí a jeden pomalý běh
/// nemá shodit test. Skutečné zpomalení programu se projeví ve všech třech.
fn fastest(mut f: impl FnMut()) -> std::time::Duration {
    (0..3)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed()
        })
        .min()
        .unwrap()
}

#[test]
#[ignore = "pomalý test, spouští se v CI jen v main (cargo test -- --ignored)"]
fn large_tree_is_fast() {
    let s = generate(7, 3000);
    let n = s.stats().unwrap().people as usize;
    let list = s.person_summaries().unwrap();
    assert_eq!(list.len(), n);
    let list_time = fastest(|| {
        s.person_summaries().unwrap();
    });
    assert!(
        list_time.as_millis() < 1500,
        "seznam {n} osob trval {list_time:?}"
    );

    let ids: Vec<_> = s.person_ids().unwrap().into_iter().take(200).collect();
    let cards_time = fastest(|| {
        for &id in &ids {
            s.person_card(id).unwrap().unwrap();
            s.person_summary_text(id).unwrap().unwrap();
        }
    });
    assert!(
        cards_time.as_millis() < 3000,
        "200 karet trvalo {cards_time:?}"
    );

    let root = list[list.len() / 2].id;
    let trees_time = fastest(|| {
        for line in [TreeLine::All, TreeLine::Agnatic, TreeLine::Cognatic] {
            let g = s
                .tree_graph(
                    root,
                    30,
                    30,
                    &TreeOptions {
                        siblings: true,
                        line,
                        ..Default::default()
                    },
                )
                .unwrap()
                .unwrap();
            assert!(g.people.iter().any(|p| p.id == root));
        }
    });
    assert!(
        trees_time.as_millis() < 3000,
        "stromy trvaly {trees_time:?}"
    );

    let t = Instant::now();
    s.find_duplicates().unwrap();
    assert!(
        t.elapsed().as_millis() < 5000,
        "hledání duplicit trvalo {:?}",
        t.elapsed()
    );
}

#[test]
#[ignore = "pomalý test, spouští se v CI jen v main (cargo test -- --ignored)"]
fn random_edits_undo_to_original() {
    let mut s = generate(99, 300);
    let original = snapshot(&s);
    let mut rng = Rng(1234);
    let mut done = 0;
    for _ in 0..150 {
        let ids = s.person_ids().unwrap();
        let id = ids[rng.below(ids.len() as u64) as usize];
        let result = match rng.below(6) {
            0 => s
                .add_relative(
                    id,
                    Relative::Child { family: None },
                    &RelativeSource::New(person(&mut rng, Sex::Male, 0, 1900)),
                )
                .map(|_| ()),
            1 => s
                .add_relative(
                    id,
                    Relative::Sibling,
                    &RelativeSource::New(person(&mut rng, Sex::Female, 1, 1900)),
                )
                .map(|_| ()),
            2 => s.delete_person(id),
            3 => {
                let card = s.person_card(id).unwrap().unwrap();
                match card.unions.first() {
                    Some(u) => s.move_union(id, u.family_id, 1),
                    None => s.set_identifier(id, &format!("X{}", rng.below(1000))),
                }
            }
            4 => {
                let data = person(&mut rng, Sex::Male, 2, 1850);
                s.update_person(id, &data)
            }
            _ => s.set_identifier(id, &format!("G{}", rng.next())),
        };
        if result.is_ok() {
            done += 1;
        }
    }
    assert!(done > 100, "provedeno jen {done} úprav");
    let edited = snapshot(&s);
    assert_ne!(edited, original);
    let mut undone = 0;
    while snapshot(&s) != original {
        assert!(undone < done, "Zpět nevrátilo původní stav");
        s.undo().unwrap();
        undone += 1;
    }
    for _ in 0..undone {
        s.redo().unwrap();
    }
    assert_eq!(snapshot(&s), edited, "Znovu nevrátilo upravený stav");
}

/// Export do GEDCOM 5.5.1 i 7.0 a zpětný import zachová celý rodokmen.
#[test]
fn large_tree_roundtrips_through_gedcom() {
    use atavia_core::gedcom::{
        GedcomExportOptions, GedcomImportOptions, GedcomVersion, MediaSource, parse::parse,
    };
    let original = generate(7, 400);
    let expected = snapshot(&original);
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let export = original
            .export_gedcom(&GedcomExportOptions {
                version,
                ..Default::default()
            })
            .unwrap();
        let file = parse(export.text.as_bytes());
        assert!(file.warnings.is_empty(), "{:?}", file.warnings);
        let mut copy = Store::in_memory().unwrap();
        let report = copy
            .import_gedcom(
                &file,
                "kopie",
                MediaSource::None,
                &GedcomImportOptions {
                    keep_ids: false,
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(
            report.warnings.is_empty(),
            "{version:?}: {:?}",
            report.warnings
        );
        let mut got = without_event_ids(&snapshot(&copy));
        let mut expected = without_event_ids(&expected);
        if version == GedcomVersion::V551 {
            // GEDCOM 5.5.1 neumí u času pásmo UTC
            got = got.replace("Z\")", "\")");
            expected = expected.replace("Z\")", "\")");
        }
        if got != expected {
            let (e, g): (Vec<_>, Vec<_>) = (expected.lines().collect(), got.lines().collect());
            for (a, b) in e.iter().zip(g.iter()) {
                if a != b {
                    let i = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
                    let i = a.floor_char_boundary(i.saturating_sub(150));
                    let (a, b) = (&a[i..], &b[i..]);
                    let cut = |s: &str| s.chars().take(400).collect::<String>();
                    panic!(
                        "{version:?}\nočekáváno: …{}\nmáme:      …{}",
                        cut(a),
                        cut(b)
                    );
                }
            }
            panic!("{version:?}: jiný počet řádků");
        }
    }
}

/// Čísla událostí se při převodu mění; pro porovnání se vynechají.
fn without_event_ids(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("CardEvent { id: ") {
        let start = i + "CardEvent { id: ".len();
        out.push_str(&rest[..start]);
        rest = rest[start..].trim_start_matches(|c: char| c.is_ascii_digit());
        out.push('_');
    }
    out.push_str(rest);
    out
}

/// Po každé úpravě, Zpět i Znovu dá seznam změněných osob (a příznaky nabídek)
/// stejný výsledek jako načtení všeho znovu.
#[test]
fn edits_report_exact_changes() {
    use std::collections::BTreeMap;
    let mut s = generate(42, 200);
    let mut rng = Rng(777);
    let mut list: BTreeMap<_, _> = s
        .person_summaries()
        .unwrap()
        .into_iter()
        .map(|p| (p.id, p))
        .collect();
    let mut places = s.place_names().unwrap();
    let mut suggestions = s.suggestions().unwrap();
    let mut checked = 0;
    for round in 0..160 {
        let ids = s.person_ids().unwrap();
        let id = ids[rng.below(ids.len() as u64) as usize];
        let fam = rng.below(8) as usize;
        s.track_changes();
        let _ = match rng.below(11) {
            // jiný druh svazku nebo zapsaný sňatek mění „provd.“ obou partnerů
            n @ (9 | 10) => {
                let unions = s.person_card(id).unwrap().unwrap().unions;
                let Some(u) = unions.first() else { continue };
                let kind = if rng.below(2) == 0 {
                    UnionKind::Partners
                } else {
                    UnionKind::Married
                };
                let mut wedding = Vec::new();
                if n == 10 {
                    wedding.push(EventData {
                        kind: "marriage".into(),
                        date: "1.2.1880".into(),
                        ..Default::default()
                    });
                }
                s.update_family(u.family_id, kind, &wedding)
            }
            0 => s
                .add_relative(
                    id,
                    Relative::Child { family: None },
                    &RelativeSource::New(person(&mut rng, Sex::Male, fam, 1900)),
                )
                .map(|_| ()),
            1 => s
                .add_relative(
                    id,
                    Relative::Parent,
                    &RelativeSource::New(person(&mut rng, Sex::Female, 1, 1850)),
                )
                .map(|_| ()),
            2 => s.delete_person(id),
            3 => s.set_identifier(id, &format!("X{}", rng.below(1000))),
            4 => {
                let mut data = person(&mut rng, Sex::Male, fam, 1850);
                data.names[0].given = format!("Nové{}", rng.below(5));
                s.update_person(id, &data)
            }
            5 | 6 => s.undo().map(|_| ()),
            7 => s.redo().map(|_| ()),
            _ => {
                let other = ids[rng.below(ids.len() as u64) as usize];
                s.add_relative(id, Relative::Partner, &RelativeSource::Existing(other))
                    .map(|_| ())
            }
        };
        // neúspěšná úprava nebo prázdné Zpět: okno by načetlo vše znovu
        let Some(touched) = s.take_touched().unwrap() else {
            list = s
                .person_summaries()
                .unwrap()
                .into_iter()
                .map(|p| (p.id, p))
                .collect();
            places = s.place_names().unwrap();
            suggestions = s.suggestions().unwrap();
            continue;
        };
        checked += 1;
        let delta = s.people_delta(&touched.people).unwrap();
        for id in &delta.removed {
            list.remove(id);
        }
        for p in delta.changed {
            list.insert(p.id, p);
        }
        let full: BTreeMap<_, _> = s
            .person_summaries()
            .unwrap()
            .into_iter()
            .map(|p| (p.id, p))
            .collect();
        assert_eq!(list, full, "seznam osob po kroku {round}");
        let now_places = s.place_names().unwrap();
        let mut sorted_old = places.clone();
        let mut sorted_new = now_places.clone();
        sorted_old.sort();
        sorted_new.sort();
        if sorted_old != sorted_new {
            assert!(touched.places, "změna míst nehlášena v kroku {round}");
        }
        places = now_places;
        let now = s.suggestions().unwrap();
        let set = |v: &Vec<String>| v.iter().cloned().collect::<std::collections::BTreeSet<_>>();
        let changed = set(&now.given) != set(&suggestions.given)
            || set(&now.surnames) != set(&suggestions.surnames)
            || set(&now.prefix_titles) != set(&suggestions.prefix_titles)
            || set(&now.suffix_titles) != set(&suggestions.suffix_titles)
            || now.details.values().map(set).collect::<Vec<_>>()
                != suggestions.details.values().map(set).collect::<Vec<_>>()
            || now.attributes.values().map(set).collect::<Vec<_>>()
                != suggestions.attributes.values().map(set).collect::<Vec<_>>()
            || now.descriptions.values().map(set).collect::<Vec<_>>()
                != suggestions
                    .descriptions
                    .values()
                    .map(set)
                    .collect::<Vec<_>>();
        if changed {
            assert!(
                touched.suggestions,
                "změna nabídek nehlášena v kroku {round}"
            );
        }
        suggestions = now;
    }
    assert!(checked > 100, "ověřeno jen {checked} kroků");
}

/// Úprava jedné osoby ve velkém rodokmenu pošle do okna jen ji, v řádu milisekund.
#[test]
fn single_edit_delta_is_fast() {
    let mut s = generate(7, 3000);
    let id = s.person_ids().unwrap()[10];
    let mut data = person(&mut Rng(5), Sex::Male, 3, 1880);
    data.names[0].given = "Rychlý".into();
    s.track_changes();
    let _ = s.update_person(id, &data);
    let t = Instant::now();
    let touched = s.take_touched().unwrap().unwrap();
    let delta = s.people_delta(&touched.people).unwrap();
    let took = t.elapsed();
    assert!(
        delta
            .changed
            .iter()
            .any(|p| p.id == id && p.given == "Rychlý")
    );
    assert!(
        delta.changed.len() <= 5,
        "změněno {} osob",
        delta.changed.len()
    );
    assert!(took.as_millis() < 200, "zjištění změn trvalo {took:?}");
}
