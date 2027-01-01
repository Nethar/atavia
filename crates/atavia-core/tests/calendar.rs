//! Výročí, kalendář, statistika, četnosti jmen a seznam po generacích na syntetickém rodokmenu.

use atavia_core::calendar::anniversaries::AnniversaryScope;
use atavia_core::calendar::doc::{Block, PdfDocument, document_pdf};
use atavia_core::calendar::names::{FrequencyOptions, NameField, SexFilter};
use atavia_core::calendar::{AnniversaryFilter, AnniversaryKind, IcsOptions, ListOrder, Ymd};
use atavia_core::{
    EventData, Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store, UnionKind,
};

fn person(given: &str, surname: &str, sex: Sex, birth: &str, death: &str) -> PersonData {
    let mut events = Vec::new();
    for (kind, date) in [("birth", birth), ("death", death)] {
        if !date.is_empty() {
            events.push(EventData {
                kind: kind.into(),
                date: date.into(),
                place: "Brno".into(),
                ..Default::default()
            });
        }
    }
    PersonData {
        sex: Some(sex),
        living: death.is_empty(),
        names: vec![Name {
            given: given.into(),
            surname: surname.into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events,
        ..Default::default()
    }
}

fn d(y: i32, m: u8, day: u8) -> Ymd {
    Ymd::new(y, m, day).unwrap()
}

struct Tree {
    store: Store,
    josef: i64,
    jan: i64,
    eva: i64,
}

/// Prarodiče Josef a Anna, syn Jan s manželkou Marií, vnučka Eva.
fn tree() -> Tree {
    let mut s = Store::in_memory().unwrap();
    let jan = s
        .create_person(&person("Jan", "Novák", Sex::Male, "17.12.1950", ""))
        .unwrap();
    let josef = s
        .add_relative(
            jan,
            Relative::Parent,
            &RelativeSource::New(person("Josef", "Novák", Sex::Male, "3.1.1920", "29.2.1980")),
        )
        .unwrap();
    let anna = s
        .add_relative(
            jan,
            Relative::Parent,
            &RelativeSource::New(person(
                "Anna",
                "Nováková",
                Sex::Female,
                "20.12.1925",
                "5.5.2010",
            )),
        )
        .unwrap();
    let marie = s
        .add_relative(
            jan,
            Relative::Partner,
            &RelativeSource::New(person("Marie", "Nováková", Sex::Female, "1.6.1952", "")),
        )
        .unwrap();
    let mut marie_data = person("Marie", "Nováková", Sex::Female, "1.6.1952", "");
    marie_data.names.push(Name {
        surname: "Dvořáková".into(),
        kind: NameKind::Birth,
        ..Default::default()
    });
    s.update_person(marie, &marie_data).unwrap();
    let card = s.person_card(jan).unwrap().unwrap();
    let family = card.unions[0].family_id;
    let marriage = |date: &str| {
        vec![EventData {
            kind: "marriage".into(),
            date: date.into(),
            ..Default::default()
        }]
    };
    s.update_family(family, UnionKind::Married, &marriage("19.12.1976"))
        .unwrap();
    let parents = s.person_card(josef).unwrap().unwrap().unions[0].family_id;
    s.update_family(parents, UnionKind::Married, &marriage("12.1949"))
        .unwrap();
    let eva = s
        .add_relative(
            jan,
            Relative::Child {
                family: Some(family),
            },
            &RelativeSource::New(person("Eva", "Nováková", Sex::Female, "24.12.1980", "")),
        )
        .unwrap();
    let _ = anna;
    // osoba mimo rodinu a bez dat
    s.create_person(&person("Jan Nepomuk", "Svoboda", Sex::Male, "", ""))
        .unwrap();
    Tree {
        store: s,
        josef,
        jan,
        eva,
    }
}

#[test]
fn anniversaries_for_day_month_and_upcoming() {
    let t = tree();
    let all = AnniversaryFilter::default();
    // dnešek: Janovy 76. narozeniny
    let today = t
        .store
        .anniversaries(d(2026, 12, 17), AnniversaryScope::Day, &all)
        .unwrap();
    assert_eq!(today.len(), 1);
    assert_eq!(today[0].label, "76. narozeniny");
    assert_eq!(today[0].persons[0].id, t.jan);
    assert!(today[0].living);

    // prosinec: narozeniny, výročí narození Anny, svatby (i s neznámým dnem)
    let month = t
        .store
        .anniversaries(d(2026, 12, 1), AnniversaryScope::Month, &all)
        .unwrap();
    let labels: Vec<&str> = month.iter().map(|a| a.label.as_str()).collect();
    assert!(labels.contains(&"50. výročí svatby – zlatá svatba"));
    assert!(labels.contains(&"77. výročí svatby"));
    assert!(labels.contains(&"101. výročí narození"));
    assert!(labels.contains(&"46. narozeniny"));
    let wedding = month
        .iter()
        .find(|a| a.kind == AnniversaryKind::Wedding && a.years == 50)
        .unwrap();
    assert_eq!(
        wedding
            .persons
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        ["Jan Novák", "Marie Nováková (roz. Dvořáková)"]
    );
    assert!(wedding.round && wedding.living);
    // svatba Josefa a Anny nemá den: je v měsíci, ale ne v nejbližších dnech
    assert!(month.iter().any(|a| a.day.is_none()));

    // nejbližší výročí přes Nový rok
    let upcoming = t
        .store
        .upcoming_anniversaries(d(2026, 12, 17), 20, &all)
        .unwrap();
    let days: Vec<(i64, &str)> = upcoming
        .iter()
        .map(|a| (a.days_until.unwrap(), a.label.as_str()))
        .collect();
    assert_eq!(
        days,
        [
            (0, "76. narozeniny"),
            (2, "50. výročí svatby – zlatá svatba"),
            (3, "101. výročí narození"),
            (7, "46. narozeniny"),
            (17, "107. výročí narození"),
        ]
    );

    // jen žijící
    let living = AnniversaryFilter {
        births_deceased: false,
        deaths: false,
        weddings_deceased: false,
        ..all
    };
    let only = t
        .store
        .upcoming_anniversaries(d(2026, 12, 17), 20, &living)
        .unwrap();
    assert_eq!(only.len(), 3);

    // úmrtí 29. 2. se v nepřestupném roce připomíná 28. 2.
    let feb = t
        .store
        .anniversaries(d(2027, 2, 28), AnniversaryScope::Day, &all)
        .unwrap();
    assert_eq!(feb.len(), 1);
    assert_eq!(feb[0].label, "47. výročí úmrtí");
    assert_eq!(feb[0].persons[0].id, t.josef);
}

#[test]
fn calendar_ics() {
    let t = tree();
    let ics = t
        .store
        .anniversaries_ics(
            &IcsOptions {
                from_year: 2027,
                remind_days: Some(1),
                ..Default::default()
            },
            "20261217T120000Z",
        )
        .unwrap();
    assert!(ics.starts_with("BEGIN:VCALENDAR\r\n"));
    assert!(ics.ends_with("END:VCALENDAR\r\n"));
    assert!(ics.contains("SUMMARY:Narozeniny: Jan Novák (narozen(a) 1950)"));
    assert!(ics.contains("DTSTART;VALUE=DATE:20271217"));
    // 29. 2. jako poslední den února
    assert!(ics.contains("DTSTART;VALUE=DATE:20270228\r\nDTEND;VALUE=DATE:20270301\r\nRRULE:FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=-1"));
    assert!(ics.contains("TRIGGER:-P1D"));
    // svatba bez dne do kalendáře nepatří
    assert_eq!(ics.matches("BEGIN:VEVENT").count(), 8);
}

#[test]
fn statistics() {
    let t = tree();
    let s = t.store.tree_statistics(d(2026, 12, 17)).unwrap();
    assert_eq!(s.people, 6);
    assert_eq!((s.men, s.women, s.unknown_sex), (3, 3, 0));
    assert_eq!(s.living, 4);
    assert_eq!(s.generations, 3);
    assert_eq!(s.marriages, 2);
    let all = &s.groups[2];
    assert_eq!(all.label, "Všichni");
    assert_eq!(
        all.oldest_deceased.as_ref().unwrap().person.name,
        "Anna Nováková"
    );
    assert_eq!(all.youngest_living.as_ref().unwrap().person.id, t.eva);
    assert_eq!(all.oldest_living.as_ref().unwrap().person.id, t.jan);
    assert_eq!(all.lifespan_count, 2);
    let lifespan = all.avg_lifespan.unwrap();
    assert!((lifespan - 72.2).abs() < 0.5, "{lifespan}");
    let men = &s.groups[0];
    assert_eq!(men.common_names, ["Jan", "Jan Nepomuk", "Josef"]);
    let records = || s.highlights.family_records.iter().flat_map(|g| &g.records);
    let rec = |l: &str| records().find(|r| r.label == l).unwrap();
    assert_eq!(
        rec("Nejmladší nevěsta").persons[0].name,
        "Marie Nováková (roz. Dvořáková)"
    );
    // obě nevěsty měly 24 let, úplné datum svatby má přednost
    let starts = |l: &str, value: &str| {
        let r = rec(l);
        assert!(r.value.starts_with(value), "{l}: {}", r.value);
    };
    starts("Nejstarší otec", "30 let 11 měsíců 14 dní (11");
    starts("Nejdelší manželství", "49 let 11 měsíců");
    // Eva se narodila po Josefově smrti (děda se nepočítá), Anně bylo 55 let
    assert!(!records().any(|r| r.label == "Nejmladší děda"));
    starts("Nejstarší babička", "55 let 4 dny");
    // jediné skončené manželství: Josef a Anna do Josefovy smrti
    assert_eq!(rec("Nejkratší manželství").value, "30 ±1 rok");
    // prosinec: narození Jana, Anny a Evy
    assert_eq!(s.months[11][0], 3);
    assert_eq!(s.months[11][2], 2);
    assert!(
        s.trivia
            .iter()
            .any(|t| t == "Nejvíce lidí se narodilo v prosinci (3).")
    );
    assert_eq!(s.centuries.len(), 1);
    assert_eq!(s.centuries[0].label, "20. století");
}

#[test]
fn name_frequencies() {
    let t = tree();
    let given = t
        .store
        .name_frequencies(&FrequencyOptions {
            split_given: true,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(given.rows[0].name, "Jan");
    assert_eq!(given.rows[0].count, 2);
    assert_eq!(given.total, 6);
    let surnames = t
        .store
        .name_frequencies(&FrequencyOptions {
            field: NameField::Surname,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(surnames.rows[0].name, "Novák");
    assert_eq!((surnames.rows[0].men, surnames.rows[0].women), (2, 3));
    let birth = t
        .store
        .name_frequencies(&FrequencyOptions {
            field: NameField::BirthSurname,
            sex: SexFilter::Female,
            merge_female_forms: false,
            ..Default::default()
        })
        .unwrap();
    let names: Vec<&str> = birth.rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Nováková", "Dvořáková"]);
}

#[test]
fn person_list_by_generations() {
    let t = tree();
    let list = t
        .store
        .person_list(Some(t.jan), ListOrder::Generations)
        .unwrap();
    let labels: Vec<&str> = list.groups.iter().map(|g| g.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Generace rodičů",
            "Generace hlavní osoby",
            "Generace dětí",
            "Osoby mimo linii"
        ]
    );
    assert_eq!(list.groups[1].persons.len(), 2);
    assert_eq!(list.groups[0].persons[0].death, "29.2.1980");
    assert_eq!(list.groups[0].persons[0].death_sort, Some(19_800_229));
    let all = t.store.person_list(None, ListOrder::Alphabetical).unwrap();
    assert_eq!(all.groups.len(), 1);
    // nejstarší datum narození má Josef, někdo ho nemá vůbec
    let oldest = all.groups[0]
        .persons
        .iter()
        .filter(|p| p.birth_sort.is_some())
        .min_by_key(|p| p.birth_sort);
    assert_eq!(oldest.map(|p| p.id), Some(t.josef));
    assert!(all.groups[0].persons.iter().any(|p| p.birth_sort.is_none()));

    // PDF ze seznamu
    let doc = PdfDocument {
        title: "Seznam osob".into(),
        blocks: list
            .groups
            .iter()
            .flat_map(|g| {
                [
                    Block::Heading {
                        text: g.label.clone(),
                    },
                    Block::Table {
                        columns: vec![],
                        rows: g.persons.iter().map(|p| vec![p.name.clone()]).collect(),
                    },
                ]
            })
            .collect(),
        ..Default::default()
    };
    assert!(document_pdf(&doc).unwrap().starts_with(b"%PDF"));
}
