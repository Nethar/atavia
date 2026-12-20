use atavia_core::{Name, NameKind, Sex, Store};

fn name(given: &str, surname: &str, kind: NameKind) -> Name {
    Name {
        given: given.into(),
        surname: surname.into(),
        kind,
        ..Default::default()
    }
}

#[test]
fn person_round_trips_through_file() {
    let dir = std::env::temp_dir().join(format!("atavia-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("test.atavia");
    let _ = std::fs::remove_file(&path);

    let id = {
        let mut store = Store::open(&path).unwrap();
        store
            .add_person(
                Sex::Female,
                &[
                    name("Marie", "Nováková", NameKind::Primary),
                    name("Marie", "Dvořáková", NameKind::Birth),
                ],
                false,
            )
            .unwrap()
    };

    let store = Store::open(&path).unwrap();
    let p = store.person(id).unwrap().expect("osoba existuje");
    assert_eq!(p.sex, Sex::Female);
    assert_eq!(p.display_name(), "Marie Nováková");
    assert_eq!(p.names[1].kind, NameKind::Birth);
    // bez příjmení se ukáže rodné
    let mut only_birth = p.clone();
    only_birth.names[0].surname.clear();
    assert_eq!(only_birth.display_name(), "Marie Dvořáková");
    assert_eq!(store.person_ids().unwrap(), vec![id]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn person_list_follows_czech_alphabet() {
    let mut store = Store::in_memory().unwrap();
    for surname in [
        "Žák", "Zelený", "Chalupa", "Hudec", "Čermák", "Cibulka", "Šimek", "Svoboda",
    ] {
        store
            .add_person(Sex::Male, &[name("Jan", surname, NameKind::Primary)], false)
            .unwrap();
    }
    let order: Vec<String> = store
        .person_summaries()
        .unwrap()
        .into_iter()
        .map(|p| p.surname)
        .collect();
    assert_eq!(
        order,
        [
            "Cibulka", "Čermák", "Hudec", "Chalupa", "Svoboda", "Šimek", "Zelený", "Žák"
        ]
    );
}

/// Indexy pro hledání podle osoby a fotky dostane i soubor ze starší verze (bez nich),
/// a to bez zvýšení verze souboru: starší verze programu ho dál otevře.
#[test]
fn older_file_gets_lookup_indexes() {
    let dir = std::env::temp_dir().join(format!("atavia-test-idx-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("strom.atavia");
    let mut s = Store::in_memory().unwrap();
    s.add_person(Sex::Male, &[name("Jan", "Novák", NameKind::Primary)], false)
        .unwrap();
    s.save_as(&path).unwrap();
    drop(s);
    let indexes = |conn: &rusqlite::Connection| -> Vec<String> {
        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'index' AND name IN ('group_member_person', 'person_portrait_media', 'citation_media') ORDER BY name")
            .unwrap();
        stmt.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    let version = {
        // soubor, jak ho uložila verze bez těchto indexů
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "DROP INDEX group_member_person; DROP INDEX person_portrait_media; DROP INDEX citation_media;",
        )
        .unwrap();
        assert!(indexes(&conn).is_empty());
        conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap()
    };
    let s = Store::open(&path).unwrap();
    assert_eq!(s.person_summaries().unwrap().len(), 1);
    drop(s);
    let conn = rusqlite::Connection::open(&path).unwrap();
    assert_eq!(
        indexes(&conn),
        [
            "citation_media",
            "group_member_person",
            "person_portrait_media"
        ]
    );
    let after: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(after, version);
    std::fs::remove_dir_all(&dir).ok();
}
