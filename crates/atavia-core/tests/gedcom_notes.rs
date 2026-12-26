//! GEDCOM 5.5.1: role u událostí a hlavní položky čitelné i pro jiné programy (poznámkou),
//! převod tam a zpět beze ztráty a zdvojení. Data jsou syntetická.

use std::sync::atomic::{AtomicUsize, Ordering};

use atavia_core::card::EventDetail;
use atavia_core::gedcom::{self, GedcomExportOptions, GedcomImportOptions};
use atavia_core::{EventData, Name, NameKind, PersonData, Sex, Store};

fn detail(kind: &str, value: &str, person: Option<i64>) -> EventDetail {
    EventDetail {
        kind: kind.into(),
        value: value.into(),
        person,
    }
}

fn event(kind: &str, date: &str, description: &str, details: Vec<EventDetail>) -> EventData {
    EventData {
        kind: kind.into(),
        date: date.into(),
        description: description.into(),
        details,
        ..Default::default()
    }
}

fn person(given: &str, events: Vec<EventData>) -> PersonData {
    PersonData {
        sex: Some(Sex::Male),
        names: vec![Name {
            given: given.into(),
            surname: "Zkušební".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events,
        ..Default::default()
    }
}

/// Událost pro porovnání: druh, popis, hlavní, údaje (druh, jméno, je propojený).
type Event = (String, String, bool, Vec<(String, String, bool)>);

fn events(s: &Store) -> Vec<Event> {
    let id = s.person_ids().unwrap()[0];
    let card = s.person_card(id).unwrap().unwrap();
    card.events
        .into_iter()
        .map(|e| {
            let details = e
                .details
                .into_iter()
                .map(|d| (d.kind, d.value, d.person.is_some()))
                .collect();
            (e.kind, e.description, e.primary, details)
        })
        .collect()
}

fn import(text: &str) -> Store {
    static N: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "atavia-notes-{}-{}.ged",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, text).unwrap();
    let (s, _) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
    std::fs::remove_file(path).ok();
    s
}

fn export(s: &Store) -> String {
    s.export_gedcom(&GedcomExportOptions::default())
        .unwrap()
        .text
}

fn file(events: &str) -> String {
    format!(
        "0 HEAD\n1 SOUR ATAVIA\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n0 @I1@ INDI\n1 NAME Jan /Zkušební/\n{events}0 TRLR\n"
    )
}

#[test]
fn roles_and_main_entries_round_trip() {
    let mut s = Store::in_memory().unwrap();
    let id = s.create_person(&person("Jan", Vec::new())).unwrap();
    let godfather = s.create_person(&person("Petr", Vec::new())).unwrap();
    let mut main = event("occupation", "1880", "kovář", Vec::new());
    main.primary = true;
    let list = vec![
        event(
            "birth",
            "1.2.1850",
            "",
            vec![detail("midwife", "Anna Babická", None)],
        ),
        event(
            "baptism",
            "2.2.1850",
            "Křtil: P. Jan Křtitel",
            vec![
                detail("godparent", "Petr Kmotr", Some(godfather)),
                detail("godparent", "Marie @ Kmotrová", None),
                detail("officiant", "P. Jan Křtitel", None),
                detail("witness", "Josef První", None),
                detail("witness", "Karel Druhý", None),
            ],
        ),
        event("occupation", "1870", "tovaryš", Vec::new()),
        main,
        event("occupation", "", "výměnkář", Vec::new()),
        event("residence", "1890", "první", Vec::new()),
        event("residence", "1895", "druhé", Vec::new()),
        event(
            "death",
            "3.3.1910",
            "",
            vec![detail("last_rites", "P. Zikmund", None)],
        ),
    ];
    s.update_person(id, &person("Jan", list)).unwrap();
    let expected = events(&s);

    let text = export(&s);
    assert!(!text.contains("_PRIM"), "{text}");
    assert!(
        text.contains(
            "2 NOTE Kmotr: Petr Kmotr\r\n3 CONT Kmotr: Marie @@ Kmotrová\r\n\
             3 CONT Křtil: P. Jan Křtitel\r\n3 CONT Svědci: Josef První, Karel Druhý\r\n"
        ),
        "{text}"
    );
    assert!(text.contains("2 NOTE Porodní bába: Anna Babická\r\n"));
    assert!(text.contains("2 NOTE Zaopatřil: P. Zikmund\r\n"));
    // jen povolání, u bydliště je hlavní první
    assert_eq!(text.matches("★ Hlavní").count(), 1, "{text}");
    assert!(text.contains("2 NOTE ★ Hlavní povolání\r\n"));

    let copy = import(&text);
    assert_eq!(events(&copy), expected, "{text}");
    let again = import(&export(&copy));
    assert_eq!(events(&again), expected);
}

/// Poznámky exportu se poznají i v souboru z programu v jiném jazyce.
#[test]
fn notes_in_other_languages_are_recognized() {
    let s = import(&file(
        "1 CHR\n2 NOTE Baptisé par : P. Jan\n2 _OFFI P. Jan\n\
         1 OCCU kovář\n1 OCCU mlynář\n2 NOTE ★ Hauptberuf\n",
    ));
    let list = events(&s);
    assert_eq!(list[0].1, "");
    assert_eq!(list[0].3.len(), 1);
    assert_eq!((list[1].1.as_str(), list[1].2), ("kovář", false));
    assert_eq!((list[2].1.as_str(), list[2].2), ("mlynář", true));
}

/// Starší soubory z Atavie: hlavní podle `_PRIM`, stejně znějící poznámka uživatele zůstane.
#[test]
fn older_files_keep_main_entry_and_user_notes() {
    let s = import(&file(
        "1 CHR\n2 _OFFI P. Jan\n2 NOTE Křtil: P. Jan\n\
         1 RESI\n2 PLAC Praha\n1 RESI\n2 _PRIM Y\n2 PLAC Brno\n",
    ));
    let list = events(&s);
    assert_eq!(list[0].1, "Křtil: P. Jan");
    assert_eq!(list[0].3.len(), 1);
    assert_eq!((list[1].2, list[2].2), (false, true));
}

/// Poznámka z jiného programu bez vlastní značky zůstane v popisu.
#[test]
fn role_note_without_tag_is_kept() {
    let s = import(&file("1 CHR\n2 NOTE Křtil: P. Jan\n"));
    assert_eq!(events(&s)[0].1, "Křtil: P. Jan");
}

/// Dva oddávající u sňatku projdou převodem oba.
#[test]
fn marriage_roles_round_trip() {
    let text = "0 HEAD\n1 SOUR ATAVIA\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n\
        0 @I1@ INDI\n1 NAME Jan /Zkušební/\n1 SEX M\n1 FAMS @F1@\n\
        0 @I2@ INDI\n1 NAME Marie /Zkušební/\n1 SEX F\n1 FAMS @F1@\n\
        0 @F1@ FAM\n1 HUSB @I1@\n1 WIFE @I2@\n1 MARR\n2 DATE 1 MAY 1880\n\
        2 _OFFI P. Jan\n2 _OFFI P. Karel\n2 _WITN Josef, rolník\n2 _WITN Alois\n2 NOTE Hezký den\n0 TRLR\n";
    let first = export(&import(text));
    let marriage = "2 NOTE Oddávající: P. Jan\r\n3 CONT Oddávající: P. Karel\r\n\
        3 CONT Svědci: Josef, rolník; Alois\r\n2 _OFFI P. Jan\r\n2 _OFFI P. Karel\r\n\
        2 _WITN Josef, rolník\r\n2 _WITN Alois\r\n2 NOTE Hezký den\r\n";
    assert!(first.contains(marriage), "{first}");
    let second = export(&import(&first));
    assert!(second.contains(marriage), "{second}");
}

/// Poznámka se svědky ze starší verze („Svědci: …“ i u jediného, lidé za čárkou) není popis.
#[test]
fn older_witness_notes_are_recognized() {
    for (note, witnesses) in [
        ("Svědci: Josef, rolník", "2 _WITN Josef, rolník\n"),
        ("Svědek: Josef, rolník", "2 _WITN Josef, rolník\n"),
        (
            "Svědci: Josef, rolník, Alois",
            "2 _WITN Josef, rolník\n2 _WITN Alois\n",
        ),
        ("Svědci: Josef, Alois", "2 _WITN Josef, Alois\n"),
    ] {
        let s = import(&file(&format!("1 CHR\n2 NOTE {note}\n{witnesses}")));
        assert_eq!(events(&s)[0].1, "", "{note}");
    }
}
