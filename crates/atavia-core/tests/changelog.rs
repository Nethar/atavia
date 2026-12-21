//! Deník změn uložený v souboru: dřívější změny jsou vidět i po novém otevření.

use atavia_core::{Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store};

fn person(given: &str, surname: &str, sex: Sex) -> PersonData {
    PersonData {
        sex: Some(sex),
        living: true,
        names: vec![Name {
            given: given.into(),
            surname: surname.into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn temp_file(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("atavia-log-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("strom.atavia")
}

#[test]
fn earlier_changes_survive_reopening() {
    let path = temp_file("reopen");
    let (jan, marie) = {
        let mut s = Store::open(&path).unwrap();
        let jan = s.create_person(&person("Jan", "Novák", Sex::Male)).unwrap();
        let marie = s
            .add_relative(
                jan,
                Relative::Partner,
                &RelativeSource::New(person("Marie", "Nováková", Sex::Female)),
            )
            .unwrap();
        // úpravy od otevření jsou kroky Zpět, ne dřívější změny
        let h = s.history_list();
        assert_eq!(h.done.len(), 2);
        assert!(h.earlier.is_empty());
        (jan, marie)
    };
    let mut s = Store::open(&path).unwrap();
    let h = s.history_list();
    assert!(h.done.is_empty());
    assert_eq!(h.earlier.len(), 2);
    // od nejnovější
    assert!(
        h.earlier[0].label.contains("Marie Nováková"),
        "{:?}",
        h.earlier
    );
    assert_eq!(h.earlier[0].person, Some(marie));
    assert!(h.earlier[1].label.contains("Jan Novák"));
    assert_eq!(h.earlier[1].person, Some(jan));
    assert!(h.earlier[0].at.ends_with('Z'));

    // nová úprava se přidá, po Zpět ze deníku zmizí a po Znovu se vrátí
    s.update_person(jan, &person("Jan", "Dvořák", Sex::Male))
        .unwrap();
    s.undo().unwrap();
    s.redo().unwrap();
    s.undo().unwrap();
    drop(s);
    let mut s = Store::open(&path).unwrap();
    assert_eq!(s.history_list().earlier.len(), 2);

    // smazaná osoba v záznamu zůstane, jen bez odkazu na kartu
    s.delete_person(marie).unwrap();
    drop(s);
    let s = Store::open(&path).unwrap();
    let h = s.history_list();
    assert_eq!(h.earlier.len(), 3);
    assert!(h.earlier.iter().all(|e| e.person != Some(marie)));
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn log_keeps_only_latest_entries() {
    let mut s = Store::in_memory().unwrap();
    let id = s.create_person(&person("Jan", "Novák", Sex::Male)).unwrap();
    let limit = atavia_core::changelog::LOG_LIMIT as usize;
    for i in 0..limit + 20 {
        let given = format!("Jan{i}");
        s.update_person(id, &person(&given, "Novák", Sex::Male))
            .unwrap();
    }
    let h = s.history_list();
    // kroků Zpět je nejvýš 500, deník drží posledních LOG_LIMIT
    assert_eq!(h.done.len() + h.earlier.len(), limit);
}

/// Starší verze programu tabulku deníku neznají: soubor se otevře beze změny čísla schématu.
#[test]
fn log_table_does_not_change_schema_version() {
    let path = temp_file("compat");
    let version = {
        let mut s = Store::open(&path).unwrap();
        s.create_person(&person("Jan", "Novák", Sex::Male)).unwrap();
        drop(s);
        let conn = rusqlite::Connection::open(&path).unwrap();
        let v: i64 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        // soubor bez deníku (jako ze starší verze) se otevře a deník se doplní
        conn.execute_batch("DROP TABLE change_log").unwrap();
        v
    };
    let mut s = Store::open(&path).unwrap();
    assert!(s.history_list().earlier.is_empty());
    s.create_person(&person("Eva", "Nová", Sex::Female))
        .unwrap();
    drop(s);
    let conn = rusqlite::Connection::open(&path).unwrap();
    let v: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, version);
    let n: i64 = conn
        .query_row("SELECT count(*) FROM change_log", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}
