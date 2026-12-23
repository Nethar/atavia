//! Údaje k ověření: uložení, seznam, GEDCOM, spojení a starší soubory.

use atavia_core::gedcom::{self, GedcomExportOptions, GedcomImportOptions, GedcomVersion};
use atavia_core::media::merge::MergeChoices;
use atavia_core::sources::{Citation, SourceData};
use atavia_core::{EventData, Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("atavia-unverified-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn person(given: &str, surname: &str, sex: Sex, events: Vec<EventData>) -> PersonData {
    PersonData {
        sex: Some(sex),
        names: vec![Name {
            kind: NameKind::Primary,
            given: given.into(),
            surname: surname.into(),
            ..Default::default()
        }],
        events,
        ..Default::default()
    }
}

fn event(kind: &str, date: &str, unverified: bool) -> EventData {
    EventData {
        kind: kind.into(),
        date: date.into(),
        unverified,
        ..Default::default()
    }
}

/// Otec s neověřeným narozením (s pramenem) a ověřeným úmrtím, matka a neověřený sňatek.
fn sample() -> (Store, i64) {
    let mut s = Store::in_memory().unwrap();
    let source = s
        .create_source(&SourceData {
            title: "Matrika narozených".into(),
            ..Default::default()
        })
        .unwrap();
    let mut birth = event("birth", "20.1.1870", true);
    birth.verify_note = "datum: jen podle tety".into();
    birth.description = "doma".into();
    birth.citations = Some(vec![Citation {
        source,
        page: "fol. 7".into(),
        ..Default::default()
    }]);
    let father = s
        .create_person(&person(
            "Karel",
            "Zelený",
            Sex::Male,
            vec![birth, event("death", "1.2.1930", false)],
        ))
        .unwrap();
    s.add_relative(
        father,
        Relative::Partner,
        &RelativeSource::New(person("Marie", "Černá", Sex::Female, vec![])),
    )
    .unwrap();
    let family = s.person_card(father).unwrap().unwrap().unions[0].family_id;
    s.update_family(
        family,
        atavia_core::UnionKind::Married,
        &[event("marriage", "15.8.1893", true)],
    )
    .unwrap();
    (s, father)
}

#[test]
fn flag_is_saved_listed_and_cleared() {
    let (mut s, father) = sample();
    let card = s.person_card(father).unwrap().unwrap();
    assert!(card.events[0].unverified);
    assert!(!card.events[1].unverified);
    let list = s.unverified_events().unwrap();
    let kinds: Vec<&str> = list.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(kinds, ["birth", "marriage"]);
    assert_eq!(list[0].people.len(), 1);
    assert_eq!(list[1].people.len(), 2, "sňatek patří oběma partnerům");

    // po ověření se značka zruší a krok jde vrátit
    assert_eq!(list[0].note, "datum: jen podle tety");
    assert_eq!(list[1].note, "");
    let mut birth = event("birth", "20.1.1870", false);
    birth.verify_note = "datum: jen podle tety".into();
    birth.id = Some(card.events[0].id);
    let mut death = event("death", "1.2.1930", false);
    death.id = Some(card.events[1].id);
    s.update_person(
        father,
        &person("Karel", "Zelený", Sex::Male, vec![birth, death]),
    )
    .unwrap();
    assert_eq!(s.unverified_events().unwrap().len(), 1);
    let card = s.person_card(father).unwrap().unwrap();
    assert_eq!(card.events[0].verify_note, "", "ověřený údaj poznámku nemá");
    s.undo().unwrap();
    let list = s.unverified_events().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].note, "datum: jen podle tety");
}

#[test]
fn gedcom_keeps_flag_and_marks_source_quality() {
    let (s, _) = sample();
    let dir = temp_dir("gedcom");
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let path = dir.join("strom.ged");
        let text = s
            .export_gedcom(&GedcomExportOptions {
                version,
                ..Default::default()
            })
            .unwrap()
            .text;
        std::fs::write(&path, &text).unwrap();
        assert_eq!(text.matches("2 _UNVERIFIED Y").count(), 2, "{text}");
        assert_eq!(text.matches("3 QUAY 1").count(), 1, "{text}");
        let (copy, _) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
        let list = copy.unverified_events().unwrap();
        assert_eq!(list.len(), 2);
        // co ověřit je v souboru běžná poznámka a po načtení nepatří do popisu
        assert_eq!(
            text.matches("2 NOTE K ověření: datum: jen podle tety")
                .count(),
            1,
            "{text}"
        );
        assert_eq!(list[0].note, "datum: jen podle tety");
        assert_eq!(list[0].description, "doma");
        assert_eq!(list[1].note, "");
    }
}

#[test]
fn unreliable_sources_from_other_programs() {
    let path = temp_dir("quay").join("cizi.ged");
    std::fs::write(
        &path,
        "0 HEAD\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n0 @I1@ INDI\n1 NAME Jan /Malý/\n\
         1 BIRT\n2 DATE 1850\n2 SOUR @S1@\n3 QUAY 0\n\
         1 CHR\n2 DATE 1851\n2 SOUR @S1@\n3 QUAY 0\n2 SOUR @S1@\n3 QUAY 3\n\
         1 DEAT\n2 DATE 1900\n2 SOUR @S1@\n\
         0 @S1@ SOUR\n1 TITL Kronika\n0 TRLR\n",
    )
    .unwrap();
    let (s, _) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
    let kinds: Vec<String> = s
        .unverified_events()
        .unwrap()
        .into_iter()
        .map(|e| e.kind)
        .collect();
    assert_eq!(
        kinds,
        ["birth"],
        "jen událost, která má samé nespolehlivé prameny"
    );
}

#[test]
fn file_from_older_version_opens_and_stays_readable() {
    let path = temp_dir("compat").join("strom.atavia");
    let (s, father) = sample();
    s.save_as(&path).unwrap();
    drop(s);
    let version = |conn: &rusqlite::Connection| -> i64 {
        conn.pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap()
    };
    let before = {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch("ALTER TABLE event DROP COLUMN unverified")
            .unwrap();
        version(&conn)
    };
    let s = Store::open(&path).unwrap();
    let card = s.person_card(father).unwrap().unwrap();
    assert_eq!(card.events[0].date, "20.1.1870");
    assert!(!card.events[0].unverified);
    drop(s);
    let conn = rusqlite::Connection::open(&path).unwrap();
    assert_eq!(version(&conn), before, "starší verze soubor dál otevře");
}

#[test]
fn merging_trees_takes_flag_with_the_date() {
    let tree = |date: &str, unverified: bool| {
        let mut s = Store::in_memory().unwrap();
        let birth = vec![event("birth", date, unverified)];
        let id = s
            .create_person(&person("Karel", "Zelený", Sex::Male, birth))
            .unwrap();
        (s, id)
    };
    // (můj rodokmen, druhý rodokmen, čeká po spojení na ověření?)
    for (mine, other, expected) in [
        (("20.1.1870", true), ("20.1.1870", false), true),
        (("20.1.1870", false), ("20.1.1870", true), false),
        (("", false), ("20.1.1870", true), true),
    ] {
        let (mut a, ida) = tree(mine.0, mine.1);
        let (b, idb) = tree(other.0, other.1);
        a.merge_from(&b, &[(idb, ida)].into(), &MergeChoices::new(), "x")
            .unwrap();
        let card = a.person_card(ida).unwrap().unwrap();
        assert_eq!(card.events[0].date, "20.1.1870");
        assert_eq!(card.events[0].unverified, expected, "{mine:?} {other:?}");
    }
}

#[test]
fn place_alone_and_note_survive_file_and_gedcom() {
    let mut s = Store::in_memory().unwrap();
    let mut birth = event("birth", "", true);
    birth.place = "Tábor".into();
    birth.verify_note = "místo, možná Písek".into();
    s.create_person(&person("Jan", "Malý", Sex::Male, vec![birth]))
        .unwrap();
    let path = temp_dir("place").join("strom.ged");
    std::fs::write(
        &path,
        s.export_gedcom(&GedcomExportOptions::default())
            .unwrap()
            .text,
    )
    .unwrap();
    let (copy, _) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
    for store in [&s, &copy] {
        let list = store.unverified_events().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].place, "Tábor");
        assert_eq!(list[0].date, "");
        assert_eq!(list[0].note, "místo, možná Písek");
    }
}

#[test]
fn merging_trees_joins_what_to_verify() {
    let tree = |date: &str, place: &str, note: &str| {
        let mut s = Store::in_memory().unwrap();
        let mut birth = event("birth", date, true);
        birth.place = place.into();
        birth.verify_note = note.into();
        let id = s
            .create_person(&person("Karel", "Zelený", Sex::Male, vec![birth]))
            .unwrap();
        (s, id)
    };
    let (mut a, ida) = tree("1870", "", "datum");
    let (b, idb) = tree("1870", "Tábor", "místo");
    a.merge_from(&b, &[(idb, ida)].into(), &MergeChoices::new(), "x")
        .unwrap();
    assert_eq!(a.unverified_events().unwrap()[0].note, "datum; místo");
}
