//! Životopis ve všech jazycích: věty bez zbylých parametrů a s místními tvary.

use atavia_core::biography::BiographyOptions;
use atavia_core::edit::{EventData, PersonData, Relative, RelativeSource};
use atavia_core::i18n::{Lang, set_language};
use atavia_core::{Name, NameKind, Sex, Store, UnionKind};

fn data(sex: Sex, given: &str, surname: &str, events: &[(&str, &str, &str)]) -> PersonData {
    PersonData {
        sex: Some(sex),
        names: vec![Name {
            kind: NameKind::Primary,
            given: given.into(),
            surname: surname.into(),
            prefix_title: String::new(),
            suffix_title: String::new(),
        }],
        events: events
            .iter()
            .map(|(kind, date, place)| EventData {
                kind: (*kind).into(),
                date: (*date).into(),
                place: (*place).into(),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

/// Jazyk jádra je společný celému procesu: testy, které ho mění, se střídají.
static LANGUAGE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn biography_in_every_language() {
    let _lock = LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = Store::in_memory().unwrap();
    let jan = s
        .create_person(&data(
            Sex::Male,
            "Jan",
            "Novák",
            &[
                ("birth", "3.3.1850", "Mirotice"),
                ("baptism", "okolo 1850", ""),
                ("death", "10.5.1922", "Písek"),
            ],
        ))
        .unwrap();
    s.add_relative(
        jan,
        Relative::Partner,
        &RelativeSource::New(data(Sex::Female, "Marie", "Dvořáková", &[])),
    )
    .unwrap();
    let family = s.person_card(jan).unwrap().unwrap().unions[0].family_id;
    s.update_family(
        family,
        UnionKind::Married,
        &[EventData {
            kind: "marriage".into(),
            date: "6.1875".into(),
            ..Default::default()
        }],
    )
    .unwrap();
    s.add_relative(
        jan,
        Relative::Child {
            family: Some(family),
        },
        &RelativeSource::New(data(
            Sex::Female,
            "Anna",
            "Nováková",
            &[("birth", "1876", "")],
        )),
    )
    .unwrap();

    let expected = [
        (
            Lang::Cs,
            "Jan Novák se narodil 3. března 1850 v místě Mirotice.",
        ),
        (
            Lang::Sk,
            "Jan Novák sa narodil 3. marca 1850 v mieste Mirotice.",
        ),
        (Lang::En, "Jan Novák was born on 3 March 1850 in Mirotice."),
        (
            Lang::De,
            "Jan Novák wurde am 3. März 1850 in Mirotice geboren.",
        ),
        (Lang::Fr, "Jan Novák est né le 3 mars 1850 à Mirotice."),
    ];
    let more = [
        (Lang::En, "He married Marie Dvořáková in June 1875."),
        (Lang::De, "Er heiratete im Juni 1875 Marie Dvořáková."),
        (Lang::Fr, "Il a épousé Marie Dvořáková en juin 1875."),
        (
            Lang::En,
            "He died on 10 May 1922 in Písek at the age of 72.",
        ),
        (
            Lang::De,
            "Er starb am 10. Mai 1922 in Písek im Alter von 72 Jahren.",
        ),
        (
            Lang::Fr,
            "Il est décédé le 10 mai 1922 à Písek à l’âge de 72 ans.",
        ),
        (Lang::Cs, "Pokřtěn byl přibližně roku 1850."),
        (Lang::En, "He was baptised about 1850."),
    ];
    for lang in Lang::ALL {
        set_language(lang);
        let bio = s
            .biography(jan, &BiographyOptions::default())
            .unwrap()
            .unwrap();
        let text = bio.paragraphs.join("\n");
        assert!(!text.contains('{'), "{lang:?}: {text}");
        for (l, sentence) in expected.iter().chain(more.iter()) {
            if *l == lang {
                assert!(text.contains(sentence), "{lang:?}: {text}");
            }
        }
        let book = s.family_book(jan, &Default::default()).unwrap().unwrap();
        assert!(!book.title.contains('{'));
    }
    set_language(Lang::Cs);
}

#[test]
fn ancestor_book_numbers_by_kekule_and_refers_repeated_ancestors() {
    use atavia_core::PersonId;
    use atavia_core::biography::BookOptions;
    use atavia_core::calendar::doc::Block;
    let _lock = LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
    set_language(Lang::Cs);
    let mut s = Store::in_memory().unwrap();
    fn union(s: &Store, a: PersonId) -> i64 {
        s.person_card(a).unwrap().unwrap().unions[0].family_id
    }
    fn partner(s: &mut Store, a: PersonId, data: PersonData) -> PersonId {
        s.add_relative(a, Relative::Partner, &RelativeSource::New(data))
            .unwrap()
    }
    fn child(s: &mut Store, parent: PersonId, data: PersonData) -> PersonId {
        let family = Some(union(s, parent));
        s.add_relative(
            parent,
            Relative::Child { family },
            &RelativeSource::New(data),
        )
        .unwrap()
    }
    // Děd a Babička → Syn, Dcera; jejich děti (bratranec a sestřenice) se vzali → Vnuk
    let ded = s
        .create_person(&data(
            Sex::Male,
            "Děd",
            "Zkušební",
            &[("birth", "1800", "")],
        ))
        .unwrap();
    let bab = partner(&mut s, ded, data(Sex::Female, "Babička", "Zkušební", &[]));
    let syn = child(&mut s, ded, data(Sex::Male, "Syn", "Zkušební", &[]));
    let dcera = child(&mut s, ded, data(Sex::Female, "Dcera", "Zkušební", &[]));
    let snacha = partner(&mut s, syn, data(Sex::Female, "Snacha", "Zkušební", &[]));
    let zet = partner(&mut s, dcera, data(Sex::Male, "Zeť", "Zkušební", &[]));
    let x = child(&mut s, syn, data(Sex::Male, "Bratranec", "Zkušební", &[]));
    let y = child(
        &mut s,
        dcera,
        data(Sex::Female, "Sestřenice", "Zkušební", &[]),
    );
    s.add_relative(x, Relative::Partner, &RelativeSource::Existing(y))
        .unwrap();
    let z = child(&mut s, x, data(Sex::Male, "Vnuk", "Zkušební", &[]));

    let levels = s.book_people(z, 10, true).unwrap();
    let got: Vec<Vec<(PersonId, String)>> = levels;
    let n = |v: &[(PersonId, &str)]| -> Vec<(PersonId, String)> {
        v.iter().map(|(p, n)| (*p, n.to_string())).collect()
    };
    assert_eq!(
        got,
        vec![
            n(&[(z, "1")]),
            n(&[(x, "2"), (y, "3")]),
            n(&[(syn, "4"), (snacha, "5"), (zet, "6"), (dcera, "7")]),
            n(&[(ded, "8"), (bab, "9"), (ded, "14"), (bab, "15")]),
        ]
    );
    // opakovaní předkové se počítají jednou
    assert_eq!(s.book_count(z, 10, true).unwrap(), 9);
    assert_eq!(s.book_count(z, 2, true).unwrap(), 3);
    // výchozí kniha zůstává kniha potomků
    assert_eq!(s.book_count(ded, 10, false).unwrap(), 6);

    let doc = s
        .family_book(
            z,
            &BookOptions {
                ancestors: true,
                ..Default::default()
            },
        )
        .unwrap()
        .unwrap();
    assert_eq!(doc.title, "Kniha předků – Vnuk Zkušební");
    let all: Vec<String> = doc
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Heading { text } | Block::Text { text } | Block::Note { text } => {
                Some(text.clone())
            }
            _ => None,
        })
        .collect();
    let all = all.join("\n");
    assert!(all.contains("4. generace"), "{all}");
    assert!(all.contains("8  Děd Zkušební"), "{all}");
    assert!(!all.contains("14  Děd Zkušební (* 1800)\n"), "{all}");
    assert!(
        all.contains("14  Děd Zkušební (* 1800) – tatáž osoba jako 8 (sňatek mezi příbuznými)"),
        "{all}"
    );
    // u rodičů odkaz na jejich číslo
    assert!(all.contains("Bratranec Zkušební (viz 2)"), "{all}");
    assert!(all.contains("Sestřenice Zkušební (viz 3)"), "{all}");
    // každý životopis jen jednou
    assert_eq!(all.matches("\n8  Děd").count(), 1, "{all}");
}

#[test]
fn book_follows_women_names_ids_and_generation_pages() {
    use atavia_core::biography::BookOptions;
    use atavia_core::calendar::doc::Block;
    let _lock = LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
    set_language(Lang::Cs);
    let mut s = Store::in_memory().unwrap();
    let jan = s
        .create_person(&data(Sex::Male, "Jan", "Novák", &[]))
        .unwrap();
    // manželka s rodným příjmením
    let mut marie = data(Sex::Female, "Marie", "Nováková", &[]);
    marie.names.push(Name {
        kind: NameKind::Birth,
        given: "Marie".into(),
        surname: "Dvořáková".into(),
        prefix_title: String::new(),
        suffix_title: String::new(),
    });
    let marie = s
        .add_relative(jan, Relative::Partner, &RelativeSource::New(marie))
        .unwrap();
    let family = s.person_card(jan).unwrap().unwrap().unions[0].family_id;
    let anna = s
        .add_relative(
            marie,
            Relative::Child {
                family: Some(family),
            },
            &RelativeSource::New(data(Sex::Female, "Anna", "Nováková", &[])),
        )
        .unwrap();
    s.set_identifier(anna, "A7").unwrap();

    let texts = |o: &BookOptions| -> (String, usize) {
        let doc = s.family_book(marie, o).unwrap().unwrap();
        let breaks = doc
            .blocks
            .iter()
            .filter(|b| matches!(b, Block::PageBreak))
            .count();
        let all: Vec<String> = doc
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Heading { text } | Block::Text { text } | Block::Note { text } => {
                    Some(text.clone())
                }
                _ => None,
            })
            .collect();
        (format!("{}\n{}", doc.title, all.join("\n")), breaks)
    };

    // výchozí: příjmení po sňatku, bez ID, každá generace na nové stránce
    let (all, breaks) = texts(&BookOptions::default());
    assert!(all.contains("1  Marie Nováková"), "{all}");
    assert!(!all.contains("Dvořáková\n"), "{all}");
    assert!(!all.contains("ID"), "{all}");
    assert_eq!(breaks, 1);

    // Jména žen › Rodné příjmení, ID jako v seznamu osob, generace za sebou
    let mut o = BookOptions {
        generation_pages: false,
        ids: true,
        ..Default::default()
    };
    o.biography.birth_surnames = true;
    let (all, breaks) = texts(&o);
    assert!(all.contains("Kniha rodu – Marie Dvořáková"), "{all}");
    assert!(all.contains("1  Marie Dvořáková  · ID "), "{all}");
    assert!(all.contains("1.1  Anna Nováková  · ID A7"), "{all}");
    assert!(all.contains("2. generace"), "{all}");
    assert_eq!(breaks, 0);
    // manžel v jejím životopisu bez změny, ona v jeho s rodným příjmením
    let bio = s.biography(jan, &o.biography).unwrap().unwrap();
    assert!(
        bio.paragraphs.join(" ").contains("Marie Dvořáková"),
        "{bio:?}"
    );
    assert!(
        !bio.paragraphs.join(" ").contains("Marie Nováková"),
        "{bio:?}"
    );
}
