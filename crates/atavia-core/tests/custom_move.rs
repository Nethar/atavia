//! Převod vlastních údajů k událostem a pevné pořadí dalších údajů. Data jsou syntetická.

use atavia_core::biography::BiographyOptions;
use atavia_core::card::EventDetail;
use atavia_core::edit::AttributeData;
use atavia_core::gedcom::{self, GedcomExportOptions, GedcomImportOptions, GedcomVersion};
use atavia_core::person_fields::{CustomTarget, MoveStatus};
use atavia_core::search::{DetailQuery, SearchResult, TextField};
use atavia_core::{EventData, Name, NameKind, PersonData, Sex, Store};

fn attr(kind: &str, value: &str) -> AttributeData {
    AttributeData {
        kind: kind.into(),
        value: value.into(),
    }
}

fn event(kind: &str, description: &str, details: &[(&str, &str)]) -> EventData {
    EventData {
        kind: kind.into(),
        date: "1.2.1850".into(),
        description: description.into(),
        details: details
            .iter()
            .map(|(k, v)| EventDetail {
                kind: (*k).into(),
                value: (*v).into(),
                person: None,
            })
            .collect(),
        ..Default::default()
    }
}

fn add(s: &mut Store, given: &str, attrs: &[(&str, &str)], events: Vec<EventData>) -> i64 {
    s.create_person(&PersonData {
        sex: Some(Sex::Male),
        living: false,
        names: vec![Name {
            given: given.into(),
            surname: "Zkušební".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        attributes: attrs.iter().map(|(k, v)| attr(k, v)).collect(),
        events,
        ..Default::default()
    })
    .unwrap()
}

fn target(event: &str, detail: Option<&str>) -> CustomTarget {
    CustomTarget {
        event: event.into(),
        detail: detail.map(Into::into),
    }
}

fn attrs(s: &Store, id: i64) -> Vec<(String, String)> {
    let card = s.person_card(id).unwrap().unwrap();
    card.attributes
        .into_iter()
        .map(|a| (a.kind, a.value))
        .collect()
}

/// Události druhu `kind`: (datum, popis, údaje).
fn events(s: &Store, id: i64, kind: &str) -> Vec<(String, String, Vec<String>)> {
    let card = s.person_card(id).unwrap().unwrap();
    card.events
        .into_iter()
        .filter(|e| e.kind == kind)
        .map(|e| {
            let details = e
                .details
                .iter()
                .map(|d| format!("{}={}", d.kind, d.value))
                .collect();
            (e.date, e.description, details)
        })
        .collect()
}

/// Podrobné hledání bez omezení počtu.
fn search(s: &Store, text: &str, field: Option<TextField>, place_hierarchy: bool) -> SearchResult {
    let query = DetailQuery {
        text: text.into(),
        field,
        place_hierarchy,
        limit: 100,
        ..Default::default()
    };
    s.detail_search(&query, &|| false).unwrap().unwrap()
}

#[test]
fn attributes_have_fixed_order() {
    let mut s = Store::in_memory().unwrap();
    let id = add(
        &mut s,
        "Adam",
        &[
            ("web", "example.org"),
            ("custom2", "druhý"),
            ("email", "b@example.org"),
            ("religion", "evangelické"),
            ("email", "a@example.org"),
            ("custom1", "první"),
            ("phone", "123"),
            ("jine", "něco"),
            ("nationality", "česká"),
            ("citizenship", "rakouské"),
        ],
        vec![],
    );
    let order: Vec<String> = attrs(&s, id).into_iter().map(|(_, v)| v).collect();
    assert_eq!(
        order,
        [
            "rakouské",
            "česká",
            "evangelické",
            "něco",
            "první",
            "druhý",
            "b@example.org",
            "a@example.org",
            "123",
            "example.org"
        ]
    );
}

#[test]
fn moves_values_without_overwriting_and_undoes_in_one_step() {
    let mut s = Store::in_memory().unwrap();
    s.set_custom_label(2, "Pokřtil").unwrap();
    let has = add(
        &mut s,
        "Má křest",
        &[("custom2", "P. Jan"), ("religion", "katolické")],
        vec![event("baptism", "v kapli", &[("godparent", "Eva")])],
    );
    let none = add(&mut s, "Bez křtu", &[("custom2", "P. Karel")], vec![]);
    let same = add(
        &mut s,
        "Stejné",
        &[("custom2", "P.  JAN")],
        vec![event("baptism", "", &[("officiant", "P. Jan")])],
    );
    let other = add(
        &mut s,
        "Jiné",
        &[("custom2", "P. Petr")],
        vec![event("baptism", "", &[("officiant", "P. Pavel")])],
    );
    let t = target("baptism", Some("officiant"));

    let preview = s.custom_move_preview(2, &t).unwrap();
    let status = |id| preview.items.iter().find(|i| i.person == id).unwrap();
    assert_eq!(preview.items.len(), 4);
    assert_eq!(status(has).status, MoveStatus::Move);
    assert_eq!(status(none).status, MoveStatus::MoveNewEvent);
    assert_eq!(status(same).status, MoveStatus::Same);
    assert_eq!(status(other).status, MoveStatus::Conflict);
    assert_eq!(status(other).current, "P. Pavel");
    assert_eq!(status(other).name, "Jiné Zkušební");
    assert!(!preview.empties_field);
    // náhled nic nemění
    assert_eq!(attrs(&s, none), [("custom2".into(), "P. Karel".into())]);

    assert_eq!(s.move_custom_field(2, &t).unwrap(), preview);
    let one = |v: &str| vec![v.to_string()];
    assert_eq!(
        events(&s, has, "baptism"),
        [(
            "1.2.1850".into(),
            "v kapli".into(),
            vec!["godparent=Eva".to_string(), "officiant=P. Jan".to_string()]
        )]
    );
    assert_eq!(attrs(&s, has), [("religion".into(), "katolické".into())]);
    assert_eq!(
        events(&s, none, "baptism"),
        [(String::new(), String::new(), one("officiant=P. Karel"))]
    );
    assert!(attrs(&s, none).is_empty());
    assert_eq!(events(&s, same, "baptism")[0].2, one("officiant=P. Jan"));
    assert!(attrs(&s, same).is_empty());
    // jiná hodnota zůstává na obou místech
    assert_eq!(events(&s, other, "baptism")[0].2, one("officiant=P. Pavel"));
    assert_eq!(attrs(&s, other), [("custom2".into(), "P. Petr".into())]);
    assert_eq!(s.custom_labels().unwrap()[1], "Pokřtil");

    // jeden krok Zpět vrátí všechny osoby
    s.undo().unwrap();
    assert_eq!(attrs(&s, none), [("custom2".into(), "P. Karel".into())]);
    assert!(events(&s, none, "baptism").is_empty());
    assert_eq!(attrs(&s, has).len(), 2);
    assert_eq!(attrs(&s, same).len(), 1);
}

#[test]
fn moves_to_description_and_clears_name_of_empty_field() {
    let mut s = Store::in_memory().unwrap();
    s.set_custom_label(1, "Biřmovací jméno").unwrap();
    let id = add(&mut s, "Adam", &[("custom1", "Josef")], vec![]);
    let t = target("confirmation", None);
    assert!(s.custom_move_preview(1, &t).unwrap().empties_field);
    s.move_custom_field(1, &t).unwrap();
    assert_eq!(
        events(&s, id, "confirmation"),
        [(String::new(), "Josef".into(), vec![])]
    );
    assert_eq!(s.custom_labels().unwrap()[0], "");
    let text = s.person_summary_text(id).unwrap().unwrap();
    assert!(text.contains("Biřmování: Josef"), "{text}");
    s.undo().unwrap();
    assert_eq!(s.custom_labels().unwrap()[0], "Biřmovací jméno");
    assert_eq!(attrs(&s, id), [("custom1".into(), "Josef".into())]);
}

#[test]
fn godparents_are_added_to_existing_ones() {
    let mut s = Store::in_memory().unwrap();
    let id = add(
        &mut s,
        "Adam",
        &[("custom3", "Marie")],
        vec![event("baptism", "", &[("godparent", "Eva")])],
    );
    s.move_custom_field(3, &target("baptism", Some("godparent")))
        .unwrap();
    assert_eq!(
        events(&s, id, "baptism")[0].2,
        ["godparent=Eva", "godparent=Marie"]
    );
}

#[test]
fn locked_and_living_people_stay() {
    let mut s = Store::in_memory().unwrap();
    let person = |given: &str, living, locked| PersonData {
        living,
        locked,
        names: vec![Name {
            given: given.into(),
            surname: "Zkušební".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        attributes: vec![attr("custom1", "P. Jan")],
        ..Default::default()
    };
    let living = s.create_person(&person("Živý", true, false)).unwrap();
    let locked = s.create_person(&person("Uzamčený", false, true)).unwrap();
    let r = s
        .move_custom_field(1, &target("burial", Some("officiant")))
        .unwrap();
    let found: Vec<_> = r.items.iter().map(|i| (i.person, i.status)).collect();
    assert_eq!(
        found,
        [(living, MoveStatus::Living), (locked, MoveStatus::Locked)]
    );
    for id in [living, locked] {
        assert_eq!(attrs(&s, id).len(), 1);
        assert!(events(&s, id, "burial").is_empty());
    }
    assert!(s.person_card(living).unwrap().unwrap().person.living);
}

#[test]
fn unknown_target_is_refused() {
    let mut s = Store::in_memory().unwrap();
    for (i, t) in [
        (1, target("baptism", Some("cause"))),
        (1, target("residence", None)),
        (0, target("baptism", None)),
        (6, target("baptism", None)),
    ] {
        assert!(s.custom_move_preview(i, &t).is_err());
        assert!(s.move_custom_field(i, &t).is_err());
    }
}

#[test]
fn confirmation_in_texts_search_and_gedcom() {
    let mut s = Store::in_memory().unwrap();
    let mut e = event("confirmation", "Josef", &[("officiant", "Biskup Prokop")]);
    e.date = String::new();
    let id = add(&mut s, "Adam", &[], vec![e]);
    let text = s.person_summary_text(id).unwrap().unwrap();
    assert!(text.contains("biřmoval: Biskup Prokop"), "{text}");
    let bio = s
        .biography(id, &BiographyOptions::default())
        .unwrap()
        .unwrap()
        .paragraphs
        .join("\n");
    assert!(
        bio.contains("Biřmování (Josef). Biřmoval(a) Biskup Prokop."),
        "{bio}"
    );
    let q = |text: &str, field: TextField| search(&s, text, Some(field), false).hits.len();
    assert_eq!(q("prokop", TextField::ConfirmedBy), 1);
    assert_eq!(q("prokop", TextField::BaptizedBy), 0);
    assert_eq!(q("josef", TextField::EventNote), 1);

    // biřmování s popisem a biřmovatelem projde i GEDCOM
    let dir = std::env::temp_dir().join(format!("atavia-custom-move-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let options = GedcomExportOptions {
            version,
            ..Default::default()
        };
        let path = dir.join(format!("{version:?}.ged"));
        std::fs::write(&path, s.export_gedcom(&options).unwrap().text).unwrap();
        let (copy, _) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
        let copy_id = copy.person_ids().unwrap()[0];
        assert_eq!(
            events(&copy, copy_id, "confirmation"),
            events(&s, id, "confirmation"),
            "{version:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
