//! Osoby u narození, křtu, úmrtí a pohřbu: porodní bába, kdo křtil, zaopatřil
//! a pohřbil (shrnutí, životopis, hledání, GEDCOM). Data jsou syntetická.

use atavia_core::biography::BiographyOptions;
use atavia_core::card::EventDetail;
use atavia_core::gedcom::{self, GedcomExportOptions, GedcomImportOptions, GedcomVersion};
use atavia_core::search::{DetailQuery, SearchResult, TextField};
use atavia_core::{EventData, Name, NameKind, PersonData, Sex, Store};

fn detail(kind: &str, value: &str) -> EventDetail {
    EventDetail {
        kind: kind.into(),
        value: value.into(),
        person: None,
    }
}

fn event(kind: &str, date: &str, details: Vec<EventDetail>) -> EventData {
    EventData {
        kind: kind.into(),
        date: date.into(),
        details,
        ..Default::default()
    }
}

fn person() -> PersonData {
    PersonData {
        sex: Some(Sex::Male),
        names: vec![Name {
            given: "Vavřinec".into(),
            surname: "Zkušební".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events: vec![
            event("birth", "1.2.1850", vec![detail("midwife", "Anna Babická")]),
            event(
                "baptism",
                "2.2.1850",
                vec![detail("officiant", "P. Kryštof Křtitel")],
            ),
            event(
                "death",
                "3.3.1910",
                vec![detail("last_rites", "P. Zikmund Zaopatřil")],
            ),
            event(
                "burial",
                "5.3.1910",
                vec![detail("officiant", "P. Bonifác Hrobník")],
            ),
        ],
        ..Default::default()
    }
}

fn details(s: &Store, id: i64) -> Vec<(String, String, String)> {
    let card = s.person_card(id).unwrap().unwrap();
    let mut out: Vec<_> = card
        .events
        .iter()
        .flat_map(|e| {
            e.details
                .iter()
                .map(|d| (e.kind.clone(), d.kind.clone(), d.value.clone()))
        })
        .collect();
    out.sort();
    out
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
fn roles_on_life_events_in_summary_biography_and_search() {
    let mut s = Store::in_memory().unwrap();
    let id = s.create_person(&person()).unwrap();

    let text = s.person_summary_text(id).unwrap().unwrap();
    assert!(text.contains("porodní bába: Anna Babická"), "{text}");
    assert!(text.contains("křtil: P. Kryštof Křtitel"), "{text}");
    assert!(text.contains("zaopatřil: P. Zikmund Zaopatřil"), "{text}");
    assert!(text.contains("pohřbil: P. Bonifác Hrobník"), "{text}");
    assert!(!text.contains("oddávající"), "{text}");

    let bio = s
        .biography(id, &BiographyOptions::default())
        .unwrap()
        .unwrap()
        .paragraphs
        .join("\n");
    for name in [
        "Anna Babická",
        "P. Kryštof Křtitel",
        "P. Zikmund Zaopatřil",
        "P. Bonifác Hrobník",
    ] {
        assert!(bio.contains(name), "{name}: {bio}");
    }

    let q = |text: &str, field: TextField| search(&s, text, Some(field), false).hits.len();
    assert_eq!(q("babicka", TextField::Midwife), 1);
    assert_eq!(q("krystof", TextField::BaptizedBy), 1);
    assert_eq!(q("hrobnik", TextField::BaptizedBy), 0);
    assert_eq!(q("zikmund", TextField::LastRites), 1);
    assert_eq!(q("hrobnik", TextField::BuriedBy), 1);
    // oddávající u sňatku se u křtu a pohřbu nehledá
    assert_eq!(q("krystof", TextField::Officiant), 0);
}

#[test]
fn roles_on_life_events_survive_gedcom() {
    let mut s = Store::in_memory().unwrap();
    let id = s.create_person(&person()).unwrap();
    // porodní bába propojená s osobou rodokmenu
    let midwife = s
        .create_person(&PersonData {
            sex: Some(Sex::Female),
            names: vec![Name {
                given: "Anna".into(),
                surname: "Babická".into(),
                kind: NameKind::Primary,
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap();
    let mut data = person();
    data.events[0].details[0].person = Some(midwife);
    s.update_person(id, &data).unwrap();
    let expected = details(&s, id);
    assert_eq!(expected.len(), 4);

    let dir = std::env::temp_dir().join(format!("atavia-roles-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let export = s
            .export_gedcom(&GedcomExportOptions {
                version,
                ..Default::default()
            })
            .unwrap();
        let path = dir.join(format!("{version:?}.ged"));
        std::fs::write(&path, &export.text).unwrap();
        let (copy, _) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
        let copy_id = copy
            .person_ids()
            .unwrap()
            .into_iter()
            .find(|&p| copy.person_card(p).unwrap().unwrap().events.len() == 4)
            .unwrap();
        assert_eq!(
            details(&copy, copy_id),
            expected,
            "{version:?}\n{}",
            export.text
        );
        // propojení s osobou zůstane
        let card = copy.person_card(copy_id).unwrap().unwrap();
        let linked = card.events[0].details[0].person;
        assert!(linked.is_some(), "{version:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
