//! Zápis jiného programu do souboru rodokmenu se pozná, vlastní zápisy Atavie ne;
//! vadné odkazy, které po sobě jiný program nechal, kontrola najde.

use std::io::Read;
use std::path::{Path, PathBuf};

use atavia_core::safety::Backups;
use atavia_core::{Name, NameKind, PersonData, Store};
use rusqlite::Connection;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("atavia-outside-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn person(given: &str) -> PersonData {
    PersonData {
        names: vec![Name {
            given: given.into(),
            surname: "Vzorný".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn counter(path: &Path) -> u32 {
    let mut head = [0; 28];
    std::fs::File::open(path)
        .unwrap()
        .read_exact(&mut head)
        .unwrap();
    u32::from_be_bytes(head[24..].try_into().unwrap())
}

fn stamp(path: &Path) -> Option<u32> {
    Connection::open(path)
        .unwrap()
        .query_row(
            "SELECT value FROM meta WHERE key = 'write_stamp'",
            [],
            |r| r.get::<_, String>(0),
        )
        .ok()
        .map(|v| v.split(' ').next().unwrap().parse().unwrap())
}

fn write_outside(path: &Path, sql: &str) {
    let conn = Connection::open(path).unwrap();
    conn.pragma_update(None, "foreign_keys", false).unwrap();
    conn.execute_batch(sql).unwrap();
}

/// Po každém zápisu Atavie poznámka sedí, i když se program hned nato ukončí.
#[test]
fn own_writes_keep_the_stamp() {
    let dir = Dir::new("vlastni");
    let file = dir.file("Rodina.atavia");
    let mut s = Store::open(&file).unwrap();
    let ok = |step: &str| assert_eq!(stamp(&file), Some(counter(&file)), "{step}");
    s.create_person(&person("Jan")).unwrap();
    ok("úprava");
    s.undo().unwrap();
    ok("zpět");
    s.redo().unwrap();
    ok("znovu");
    s.set_meta("active_person", "1").unwrap();
    ok("údaj mimo historii");
    s.discard_pending_uploads().unwrap();
    ok("úklid snímků");
    s.save_portrait_focuses(&[]).unwrap();
    ok("výřezy portrétů");
    s.compact().unwrap();
    ok("zmenšení souboru");
    s.lock(None).unwrap();
    ok("zámek");
    s.remove_lock(None).unwrap();
    ok("zrušení zámku");
    s.set_password(Some(&file), Some("heslo")).unwrap();
    s.create_person(&person("Eva")).unwrap();
    s.set_password(Some(&file), None).unwrap();
    s.create_person(&person("Ota")).unwrap();
    ok("úprava po zrušení hesla");
    drop(s);
    let s = Store::open(&file).unwrap();
    assert_eq!(s.outside_changes().unwrap(), []);
    assert_eq!(s.broken_links().unwrap(), []);
}

#[test]
fn outside_write_is_noted_once() {
    let dir = Dir::new("cizi");
    let file = dir.file("Rodina.atavia");
    let mut s = Store::open(&file).unwrap();
    s.create_person(&person("Jan")).unwrap();
    drop(s);
    write_outside(&file, "UPDATE person_name SET given = 'Petr'");
    for _ in 0..2 {
        let mut s = Store::open(&file).unwrap();
        let found = s.outside_changes().unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].sqlite, rusqlite::version());
        s.create_person(&person("Eva")).unwrap();
    }

    // jiný program může soubor nechat v režimu WAL, Atavia ho vrátí na běžný žurnál
    write_outside(
        &file,
        "PRAGMA journal_mode = WAL; UPDATE person_name SET given = 'Ivo'",
    );
    assert_eq!(
        Store::open(&file).unwrap().outside_changes().unwrap().len(),
        2
    );

    // jiný program zapíše do právě otevřeného rodokmenu
    let mut s = Store::open(&file).unwrap();
    write_outside(&file, "UPDATE person_name SET given = 'Karel'");
    s.create_person(&person("Ota")).unwrap();
    assert_eq!(s.outside_changes().unwrap().len(), 3);
    drop(s);
    let s = Store::open(&file).unwrap();
    assert_eq!(s.outside_changes().unwrap().len(), 3);
    // do rodokmenu z vybraných osob se zjištění nepřenáší
    let ids = s.person_ids().unwrap();
    let part = s.extract(&ids[..1]).unwrap();
    assert_eq!(part.outside_changes().unwrap(), []);
}

/// Starší verze programu si počítadlo nepoznamenává, úpravy ale zapisuje do deníku změn;
/// soubor bez poznámky (ze starší verze, kopie, záloha) se neposuzuje.
#[test]
fn older_versions_and_copies_are_not_reported() {
    let dir = Dir::new("starsi");
    let file = dir.file("Rodina.atavia");
    let copy = dir.file("Kopie.atavia");
    let mut s = Store::open(&file).unwrap();
    s.create_person(&person("Jan")).unwrap();
    s.save_as(&copy).unwrap();
    drop(s);
    Connection::open(&file)
        .unwrap()
        .execute_batch(
            "UPDATE person_name SET given = 'Petr';
             INSERT INTO change_log (at, label) VALUES ('2026-12-25T10:00:00Z', 'Úprava');",
        )
        .unwrap();
    assert_ne!(stamp(&file), Some(counter(&file)));
    assert_eq!(Store::open(&file).unwrap().outside_changes().unwrap(), []);

    let backups = Backups::new(&dir.file("Zálohy"), &file);
    let backup = backups.create_from_file(&file, None, 10, 30).unwrap();
    backups.restore(&backup, &file, None).unwrap();
    for path in [&copy, &backup, &file] {
        assert_eq!(stamp(path), None, "{}", path.display());
        write_outside(path, "UPDATE person_name SET given = 'Karel'");
        assert_eq!(Store::open(path).unwrap().outside_changes().unwrap(), []);
    }
}

/// Do zamčeného rodokmenu se nezapíše nic, zjištění se uloží až po odemčení.
#[test]
fn locked_tree_waits_for_unlock() {
    let dir = Dir::new("zamek");
    let file = dir.file("Rodina.atavia");
    let mut s = Store::open(&file).unwrap();
    s.create_person(&person("Jan")).unwrap();
    s.lock(None).unwrap();
    drop(s);
    write_outside(&file, "UPDATE person_name SET given = 'Petr'");
    let before = std::fs::read(&file).unwrap();
    let mut s = Store::open(&file).unwrap();
    assert_eq!(s.outside_changes().unwrap().len(), 1);
    assert!(std::fs::read(&file).unwrap() == before);
    s.unlock(None).unwrap();
    assert_eq!(s.outside_changes().unwrap().len(), 1);
    drop(s);
    let s = Store::open(&file).unwrap();
    assert_eq!(s.outside_changes().unwrap().len(), 1);
}

#[test]
fn broken_links_are_found() {
    let dir = Dir::new("odkazy");
    let file = dir.file("Rodina.atavia");
    let mut s = Store::open(&file).unwrap();
    s.create_person(&person("Jan")).unwrap();
    drop(s);
    write_outside(
        &file,
        "INSERT INTO event (id, kind, person_id) VALUES (71, 'birth', 999), (72, 'death', 999);
         INSERT INTO event (id, kind) VALUES (73, 'birth');",
    );
    let mut s = Store::open(&file).unwrap();
    let broken = s.broken_links().unwrap();
    let row = |b: &atavia_core::links::BrokenLink| {
        (b.table.clone(), b.target.clone(), b.count, b.rows.clone())
    };
    assert_eq!(
        broken.iter().map(row).collect::<Vec<_>>(),
        [
            ("event".into(), "person".into(), 2, vec![71, 72]),
            ("event".into(), String::new(), 1, vec![73]),
        ]
    );
    // rodokmen jde dál upravovat
    s.create_person(&person("Eva")).unwrap();
}
