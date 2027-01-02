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

    // vrácená úprava v deníku zůstane označená, po Znovu zase platí
    s.update_person(jan, &person("Jan", "Dvořák", Sex::Male))
        .unwrap();
    s.undo().unwrap();
    s.redo().unwrap();
    s.undo().unwrap();
    drop(s);
    let mut s = Store::open(&path).unwrap();
    let h = s.history_list();
    assert_eq!(h.earlier.len(), 3);
    assert!(h.earlier[0].undone.as_ref().unwrap().ends_with('Z'));
    assert!(h.earlier[1..].iter().all(|e| e.undone.is_none()));

    // smazaná osoba v záznamu zůstane, jen bez odkazu na kartu
    s.delete_person(marie).unwrap();
    drop(s);
    let s = Store::open(&path).unwrap();
    let h = s.history_list();
    assert_eq!(h.earlier.len(), 4);
    assert!(h.earlier.iter().all(|e| e.person != Some(marie)));
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

/// Úpravy vrácené zpět, po kterých přišla nová, už nejdou provést znovu; stopa po nich zůstane.
#[test]
fn undone_changes_leave_a_trace() {
    let mut s = Store::in_memory().unwrap();
    let jan = s.create_person(&person("Jan", "Novák", Sex::Male)).unwrap();
    for given in ["Josef", "Karel"] {
        s.update_person(jan, &person(given, "Novák", Sex::Male))
            .unwrap();
    }
    s.history_go(-2).unwrap();
    // dokud jdou provést znovu, jsou jen mezi vrácenými kroky
    let h = s.history_list();
    assert_eq!((h.undone.len(), h.earlier.len()), (2, 0));
    s.create_person(&person("Eva", "Nová", Sex::Female))
        .unwrap();
    let h = s.history_list();
    assert_eq!((h.undone.len(), h.earlier.len()), (0, 2));
    assert!(h.earlier.iter().all(|e| e.undone.is_some()));
}

/// Deník z dřívější verze nemá sloupec s časem vrácení, doplní se při otevření.
#[test]
fn older_log_gets_the_undone_column() {
    let path = temp_file("column");
    let mut s = Store::open(&path).unwrap();
    s.create_person(&person("Jan", "Novák", Sex::Male)).unwrap();
    drop(s);
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch("ALTER TABLE change_log DROP COLUMN undone_at")
        .unwrap();
    drop(conn);
    let s = Store::open(&path).unwrap();
    let h = s.history_list();
    assert_eq!(h.earlier.len(), 1);
    assert_eq!(h.earlier[0].undone, None);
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

/// Stavů odložených před návratem v historii se drží jen několik, ostatní zálohy zůstanou.
#[test]
fn states_set_aside_before_undo_are_limited() {
    use atavia_core::safety::Backups;
    let path = temp_file("aside");
    let mut s = Store::open(&path).unwrap();
    s.create_person(&person("Jan", "Novák", Sex::Male)).unwrap();
    let backups = Backups::new(&path.with_file_name("zalohy"), &path);
    let other = backups.set_aside(&path, None, "před zmenšením").unwrap();
    for hour in 1..=3 {
        let new = backups.set_aside_before_undo(&path, None, 2).unwrap();
        // čas je v názvu, starší stavy ať mají jiný
        let name = new.file_name().unwrap().to_string_lossy().into_owned();
        let old = format!(
            "{}2020-01-01 0{hour}-00-00.atavia",
            &name[..name.len() - 26]
        );
        std::fs::rename(&new, new.with_file_name(old)).unwrap();
    }
    let last = backups.set_aside_before_undo(&path, None, 2).unwrap();
    let list = backups.list();
    let kept: Vec<_> = list
        .iter()
        .filter(|b| b.label.contains("vrácením"))
        .collect();
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0].path, last.to_string_lossy());
    assert!(kept[1].created.starts_with("2020-01-01 03"));
    assert!(other.exists());

    // odložený stav jde obnovit a úpravy v něm jsou
    s.undo().unwrap();
    drop(s);
    backups.restore(&last, &path, None).unwrap();
    assert_eq!(Store::open(&path).unwrap().person_count().unwrap(), 1);
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn recently_edited_people_come_once_and_newest_first() {
    let mut s = Store::open(temp_file("recent")).unwrap();
    assert!(s.recently_edited(10).is_empty());
    let jan = s.create_person(&person("Jan", "Novák", Sex::Male)).unwrap();
    let eva = s
        .create_person(&person("Eva", "Malá", Sex::Female))
        .unwrap();
    let petr = s
        .create_person(&person("Petr", "Horák", Sex::Male))
        .unwrap();
    s.update_person(jan, &person("Jan", "Nový", Sex::Male))
        .unwrap();
    assert_eq!(s.recently_edited(10), [jan, petr, eva]);
    assert_eq!(s.recently_edited(2), [jan, petr]);
    // vrácená úprava se nepočítá, smazaná osoba v seznamu není
    s.undo().unwrap();
    assert_eq!(s.recently_edited(10), [petr, eva, jan]);
    s.delete_person(petr).unwrap();
    assert_eq!(s.recently_edited(10), [eva, jan]);
}
