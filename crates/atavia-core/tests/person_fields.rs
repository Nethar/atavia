//! Období na kartě osoby (bydliště, vzdělání, povolání): ruční pořadí
//! a hlavní položka, převod starších souborů. Data jsou syntetická.

use atavia_core::gedcom::{self, GedcomExportOptions, GedcomImportOptions, GedcomVersion};
use atavia_core::{EventData, Name, NameKind, PersonData, Sex, Store};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("atavia-fields-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn residence(place: &str, date: &str, primary: bool) -> EventData {
    EventData {
        kind: "residence".into(),
        date: date.into(),
        place: place.into(),
        primary,
        ..Default::default()
    }
}

fn person(events: Vec<EventData>) -> PersonData {
    PersonData {
        sex: Some(Sex::Female),
        living: true,
        names: vec![Name {
            given: "Ludmila".into(),
            surname: "Bydlíková".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events,
        ..Default::default()
    }
}

/// Bydliště v pořadí na kartě: (místo, hlavní).
fn residences(s: &Store, id: i64) -> Vec<(String, bool)> {
    s.person_card(id)
        .unwrap()
        .unwrap()
        .events
        .into_iter()
        .filter(|e| e.kind == "residence")
        .map(|e| (e.place, e.primary))
        .collect()
}

fn owned(list: &[(&str, bool)]) -> Vec<(String, bool)> {
    list.iter().map(|(p, b)| (p.to_string(), *b)).collect()
}

#[test]
fn periods_keep_manual_order_and_marked_primary() {
    let mut s = Store::in_memory().unwrap();
    // pořadí schválně neodpovídá datům
    let id = s
        .create_person(&person(vec![
            EventData {
                kind: "birth".into(),
                date: "1.1.1950".into(),
                ..Default::default()
            },
            residence("Praha", "2000", false),
            residence("Brno", "1990", true),
            residence("Ostrava", "1995", false),
        ]))
        .unwrap();
    let expected = owned(&[("Praha", false), ("Brno", true), ("Ostrava", false)]);
    assert_eq!(residences(&s, id), expected);

    // bez označení je hlavní první položka
    let mut card = s.person_card(id).unwrap().unwrap();
    let mut data = person(Vec::new());
    data.events = card
        .events
        .drain(..)
        .map(|e| EventData {
            id: Some(e.id),
            kind: e.kind,
            date: e.date,
            place: e.place,
            description: e.description,
            details: e.details,
            primary: false,
            unverified: false,
            verify_note: String::new(),
            citations: None,
        })
        .collect();
    data.events.swap(1, 3); // Ostrava nahoru, Praha dolů
    s.update_person(id, &data).unwrap();
    assert_eq!(
        residences(&s, id),
        owned(&[("Ostrava", true), ("Brno", false), ("Praha", false)])
    );

    s.undo().unwrap();
    assert_eq!(residences(&s, id), expected);
    s.redo().unwrap();
    s.undo().unwrap();

    // pořadí i hlavní položka projdou exportem a importem GEDCOM
    let dir = temp_dir("gedcom");
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let export = s
            .export_gedcom(&GedcomExportOptions {
                version,
                ..Default::default()
            })
            .unwrap();
        // GEDCOM 5.5.1 značku nemá, hlavní položku mimo první místo označí poznámka
        let (prim, notes) = match version {
            GedcomVersion::V551 => (0, 1),
            GedcomVersion::V70 => (1, 0),
        };
        let count = |t: &str| export.text.matches(t).count();
        assert_eq!(count("_PRIM Y"), prim, "{version:?}");
        assert_eq!(count("2 NOTE ★ Hlavní bydliště"), notes, "{version:?}");
        let path = dir.join(format!("{version:?}.ged"));
        std::fs::write(&path, &export.text).unwrap();
        let (copy, _) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
        let cid = copy.person_ids().unwrap()[0];
        assert_eq!(residences(&copy, cid), expected, "{version:?}");
    }
    std::fs::remove_dir_all(dir).ok();
}

/// Soubory verze 1 a 2 se při otevření převedou na aktuální schéma.
#[test]
fn older_files_get_event_position() {
    let dir = temp_dir("migrate");
    for old in [1, 2] {
        let path = dir.join(format!("v{old}.atavia"));
        let id = {
            let mut s = Store::open(&path).unwrap();
            let id = s
                .create_person(&person(vec![
                    residence("Tábor", "1980", false),
                    residence("Písek", "1970", false),
                ]))
                .unwrap();
            s.save_as(&path).unwrap();
            id
        };
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.execute_batch(
                "ALTER TABLE event DROP COLUMN position; UPDATE event SET is_primary = 0",
            )
            .unwrap();
            if old == 1 {
                conn.execute_batch("DROP TABLE tree_view").unwrap();
            }
            conn.pragma_update(None, "user_version", old).unwrap();
        }
        let mut s = Store::open(&path).unwrap();
        let version: i64 = rusqlite::Connection::open(&path)
            .unwrap()
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, atavia_core::store::SCHEMA_VERSION, "v{old}");
        // bez ručního pořadí podle data
        assert_eq!(
            residences(&s, id),
            owned(&[("Písek", false), ("Tábor", false)]),
            "v{old}"
        );
        s.update_person(
            id,
            &person(vec![
                residence("Tábor", "1980", true),
                residence("Písek", "1970", false),
            ]),
        )
        .unwrap();
        assert_eq!(
            residences(&s, id),
            owned(&[("Tábor", true), ("Písek", false)]),
            "v{old}"
        );
        if old == 1 {
            s.save_view(None, "Nové", &serde_json::json!({})).unwrap();
        }
    }
    std::fs::remove_dir_all(dir).ok();
}

/// Názvy vlastních údajů platí pro celý rodokmen a jdou vrátit tlačítkem Zpět.
#[test]
fn custom_field_labels_with_undo() {
    let mut s = Store::in_memory().unwrap();
    assert_eq!(s.custom_labels().unwrap(), vec![String::new(); 5]);
    s.set_custom_label(2, "  Výška ").unwrap();
    assert_eq!(s.custom_labels().unwrap()[1], "Výška");
    assert_eq!(
        s.history_state().undo.as_deref(),
        Some("Název vlastního údaje 2: Výška")
    );
    // stejný název nevytvoří další krok
    s.set_custom_label(2, "Výška").unwrap();
    s.set_custom_label(2, "Číslo hrobu").unwrap();
    s.undo().unwrap();
    assert_eq!(s.custom_labels().unwrap()[1], "Výška");
    s.set_custom_label(2, "").unwrap();
    assert_eq!(s.custom_labels().unwrap()[1], "");
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(s.custom_labels().unwrap()[1], "");
    assert!(s.set_custom_label(6, "x").is_err());
    assert!(s.set_custom_label(0, "x").is_err());
}

/// Výchozí popisek „Uživ.def.:“ z Ancestry 1 (v jeho jazycích) neznamená název údaje.
#[test]
fn legacy_default_custom_labels_count_as_unnamed() {
    use atavia_core::person_fields::is_default_label;
    for l in [
        "Uživ.def.:",
        "Užív. def.:",
        "User def.:",
        "Anwendersdefinition:",
        "uživ.def.",
    ] {
        assert!(is_default_label(l), "{l}");
    }
    assert!(!is_default_label("Doklady"));
    let mut s = Store::in_memory().unwrap();
    s.set_custom_label(1, "Uživ.def.:").unwrap();
    s.set_custom_label(2, "Číslo hrobu").unwrap();
    let labels = s.custom_labels().unwrap();
    assert_eq!(labels[0], "");
    assert_eq!(labels[1], "Číslo hrobu");
}
