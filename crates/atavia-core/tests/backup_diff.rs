//! V čem se záloha liší od dnešního rodokmenu. Data jsou syntetická.

use std::path::{Path, PathBuf};

use atavia_core::backup_diff::{BackupDiff, Count, Snapshot};
use atavia_core::edit::{Relative, RelativeSource};
use atavia_core::media::NewMedia;
use atavia_core::safety::Backups;
use atavia_core::{EventData, Name, NameKind, PersonData, Sex, Store, StoreError};

fn person(given: &str, birth: &str) -> PersonData {
    PersonData {
        sex: Some(Sex::Male),
        names: vec![Name {
            given: given.into(),
            surname: "Záložní".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events: vec![EventData {
            kind: "birth".into(),
            date: birth.into(),
            place: "Lhota".into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("atavia-rozdil-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&d).ok();
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn backup(d: &Path, tree: &Path, password: Option<&str>) -> PathBuf {
    Backups::new(&d.join("zalohy"), tree)
        .set_aside(tree, password, "zkouška")
        .unwrap()
}

fn diff(s: &Store, backup: &Path) -> BackupDiff {
    let old = Snapshot::of_backup(backup, s.password()).unwrap();
    Snapshot::of(s).unwrap().compare(&old)
}

#[test]
fn counts_missing_extra_and_changed_people() {
    let d = dir("osoby");
    let tree = d.join("r.atavia");
    let mut s = Store::open(&tree).unwrap();
    let jan = s.create_person(&person("Jan", "1850")).unwrap();
    let petr = s.create_person(&person("Petr", "1852")).unwrap();
    let photo = d.join("dum.jpg");
    std::fs::write(&photo, [0xff, 0xd8, 0xff, 0xe0]).unwrap();
    let photo = NewMedia {
        path: photo.to_string_lossy().into_owned(),
        ..Default::default()
    };
    s.add_media(Some(jan), &[photo]).unwrap();
    let b = backup(&d, &tree, None);
    // obsah fotek má záloha zvlášť, rozdíl to není; naposledy zobrazená osoba také ne
    s.set_meta("active_person", "2").unwrap();
    assert_eq!(diff(&s, &b), BackupDiff::default());

    // nový otec není úprava syna
    let father = RelativeSource::New(person("Karel", "1820"));
    s.add_relative(jan, Relative::Parent, &father).unwrap();
    let only_new = BackupDiff {
        people: Count {
            missing: 1,
            extra: 0,
        },
        ..Default::default()
    };
    assert_eq!(diff(&s, &b), only_new);

    s.update_person(jan, &person("Jan", "1851")).unwrap();
    s.delete_person(petr).unwrap();
    let mixed = BackupDiff {
        people: Count {
            missing: 1,
            extra: 1,
        },
        changed: 1,
        ..Default::default()
    };
    assert_eq!(diff(&s, &b), mixed);

    // všechno vrácené zpět: zase žádný rozdíl
    while s.undo().unwrap().is_some() {
        if s.person_count().unwrap() == 2 && diff(&s, &b) == BackupDiff::default() {
            std::fs::remove_dir_all(&d).ok();
            return;
        }
    }
    panic!("po vrácení změn má být záloha stejná");
}

#[test]
fn linking_people_who_are_in_both_counts_as_change() {
    let d = dir("vztah");
    let tree = d.join("r.atavia");
    let mut s = Store::open(&tree).unwrap();
    let jan = s.create_person(&person("Jan", "1850")).unwrap();
    let karel = s.create_person(&person("Karel", "1820")).unwrap();
    let b = backup(&d, &tree, None);
    s.add_relative(jan, Relative::Parent, &RelativeSource::Existing(karel))
        .unwrap();
    assert_eq!(diff(&s, &b).changed, 1);
    assert_eq!(diff(&s, &b).people, Count::default());
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn tree_info_is_another_difference() {
    let d = dir("udaje");
    let tree = d.join("r.atavia");
    let mut s = Store::open(&tree).unwrap();
    s.create_person(&person("Jan", "1850")).unwrap();
    let b = backup(&d, &tree, None);
    s.set_tree_info(&atavia_core::info::TreeInfo {
        name: "Záložní".into(),
        ..Default::default()
    })
    .unwrap();
    let other = BackupDiff {
        other: true,
        ..Default::default()
    };
    assert_eq!(diff(&s, &b), other);
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn password_and_damaged_backup() {
    let d = dir("heslo");
    let tree = d.join("r.atavia");
    let mut s = Store::open(&tree).unwrap();
    s.create_person(&person("Jan", "1850")).unwrap();
    s.set_password(Some(&tree), Some("tajné")).unwrap();
    let b = backup(&d, &tree, Some("tajné"));
    assert_eq!(diff(&s, &b), BackupDiff::default());
    assert!(matches!(
        Snapshot::of_backup(&b, Some("jiné")),
        Err(StoreError::WrongPassword)
    ));
    assert!(matches!(
        Snapshot::of_backup(&b, None),
        Err(StoreError::PasswordRequired)
    ));
    std::fs::write(&b, b"SQLite format 3\0nic").unwrap();
    assert!(Snapshot::of_backup(&b, None).is_err());
    std::fs::remove_dir_all(&d).ok();
}

/// Záloha z verze, která některé tabulky a sloupce ještě neměla.
#[test]
fn backup_from_an_older_version() {
    let d = dir("starsi");
    let tree = d.join("r.atavia");
    let mut s = Store::open(&tree).unwrap();
    s.create_person(&person("Jan", "1850")).unwrap();
    let b = backup(&d, &tree, None);
    let conn = rusqlite::Connection::open(&b).unwrap();
    conn.execute_batch(
        "DROP TABLE source_search; DROP TABLE parent_unverified; DROP TABLE citation_image;
         ALTER TABLE event DROP COLUMN verify_note; ALTER TABLE event DROP COLUMN unverified;",
    )
    .unwrap();
    drop(conn);
    assert_eq!(diff(&s, &b), BackupDiff::default());
    std::fs::remove_dir_all(&d).ok();
}

/// Měření na velkém rodokmenu: GEDZIP=… cargo test --release --test backup_diff -- --ignored --nocapture
#[test]
#[ignore]
fn speed() {
    let file = std::env::var("GEDZIP").unwrap();
    let d = dir("rychlost");
    let tree = d.join("r.atavia");
    let (s, _) = atavia_core::gedcom::import_file(Path::new(&file), &Default::default()).unwrap();
    s.save_as(&tree).unwrap();
    let mut s = Store::open(&tree).unwrap();
    for password in [None, Some("tajné")] {
        s.set_password(Some(&tree), password).unwrap();
        let b = backup(&d, &tree, password);
        let t = std::time::Instant::now();
        let now = Snapshot::of(&s).unwrap();
        println!("dnešek {:?}", t.elapsed());
        let t = std::time::Instant::now();
        let old = Snapshot::of_backup(&b, password).unwrap();
        println!("záloha {:?}", t.elapsed());
        let t = std::time::Instant::now();
        assert_eq!(now.compare(&old), BackupDiff::default());
        println!("porovnání {:?}", t.elapsed());
    }
    std::fs::remove_dir_all(&d).ok();
}
