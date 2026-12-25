//! Vzkaz pro AI a skripty v souboru rodokmenu: je v novém i starším souboru, nemění verzi
//! formátu a kvůli němu se nezapisuje do zamčeného, zaheslovaného ani chráněného souboru.

use std::path::{Path, PathBuf};

use atavia_core::notice::NOTICE_TABLE;
use atavia_core::safety::Backups;
use atavia_core::{Name, NameKind, PersonData, Store};
use rusqlite::Connection;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("atavia-notice-{name}-{}", std::process::id()));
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

fn person() -> PersonData {
    PersonData {
        names: vec![Name {
            given: "Jan".into(),
            surname: "Vzorný".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn new_tree(path: &Path) -> Store {
    let mut s = Store::open(path).unwrap();
    s.create_person(&person()).unwrap();
    s
}

/// Soubor, jaký zapsala starší verze programu: bez vzkazu.
fn remove_notice(path: &Path) {
    Connection::open(path)
        .unwrap()
        .execute_batch(&format!("DROP TABLE {NOTICE_TABLE}; VACUUM"))
        .unwrap();
}

/// Znění vzkazu česky, pokud v souboru je.
fn notice(path: &Path) -> Option<String> {
    Connection::open(path)
        .unwrap()
        .query_row(
            &format!("SELECT message FROM {NOTICE_TABLE} WHERE lang = 'cs'"),
            [],
            |r| r.get(0),
        )
        .ok()
}

fn version(path: &Path) -> i64 {
    Connection::open(path)
        .unwrap()
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap()
}

#[test]
fn new_file_shows_the_notice_first() {
    let dir = Dir::new("novy");
    let file = dir.file("Rodina.atavia");
    let copy = dir.file("Kopie.atavia");
    let s = new_tree(&file);
    s.save_as(&copy).unwrap();
    drop(s);
    for path in [&file, &copy] {
        let conn = Connection::open(path).unwrap();
        // ve výpisu tabulek podle abecedy i podle vzniku je první a schéma obsahuje celý vzkaz
        for order in ["name", "rowid"] {
            let (name, sql): (String, String) = conn
                .query_row(
                    &format!(
                        "SELECT name, sql FROM sqlite_master WHERE type = 'table' ORDER BY {order} LIMIT 1"
                    ),
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap();
            assert_eq!(name, NOTICE_TABLE);
            assert!(sql.contains("DO NOT WRITE"), "{sql}");
            assert!(sql.contains("NEZAPISUJ"), "{sql}");
        }
        let text = notice(path).unwrap();
        assert!(text.contains("https://atavia.nethar.cz/napoveda.html#gedcom-skript"));
        assert!(text.contains(concat!("atavia", "@", "nethar.cz")));
    }
}

#[test]
fn older_file_gets_the_notice_once() {
    let dir = Dir::new("starsi");
    let file = dir.file("Rodina.atavia");
    drop(new_tree(&file));
    let format = version(&file);
    remove_notice(&file);
    assert_eq!(notice(&file), None);

    let s = Store::open(&file).unwrap();
    // není to úprava: nejde vrátit a v Historii změn není
    assert_eq!(s.history_state().undo, None);
    assert_eq!(s.stats().unwrap().people, 1);
    drop(s);
    assert!(notice(&file).is_some());
    assert_eq!(version(&file), format);

    // další otevření už do souboru nezapíše nic
    let before = std::fs::read(&file).unwrap();
    drop(Store::open(&file).unwrap());
    assert!(std::fs::read(&file).unwrap() == before);
}

/// Starší znění se nahradí, novější (z novější verze programu) zůstane.
#[test]
fn only_older_wording_is_replaced() {
    let dir = Dir::new("zneni");
    let file = dir.file("Rodina.atavia");
    drop(new_tree(&file));
    for (version, stays) in [(0, false), (999, true)] {
        Connection::open(&file)
            .unwrap()
            .execute(
                &format!("UPDATE {NOTICE_TABLE} SET version = ?1, message = 'jiné'"),
                [version],
            )
            .unwrap();
        drop(Store::open(&file).unwrap());
        assert_eq!(notice(&file).unwrap() == "jiné", stays);
    }
}

#[test]
fn locked_file_is_not_changed() {
    let dir = Dir::new("zamek");
    let file = dir.file("Rodina.atavia");
    let mut s = new_tree(&file);
    s.lock(None).unwrap();
    drop(s);
    remove_notice(&file);
    let before = std::fs::read(&file).unwrap();
    let s = Store::open(&file).unwrap();
    assert!(s.is_tree_locked());
    drop(s);
    assert!(std::fs::read(&file).unwrap() == before);
}

#[test]
fn file_with_password_is_not_changed() {
    let dir = Dir::new("heslo");
    let file = dir.file("Rodina.atavia");
    drop(new_tree(&file));
    remove_notice(&file);
    // kopie s heslem ze souboru bez vzkazu, jakou zapsala starší verze programu
    let conn = Connection::open(&file).unwrap();
    let secret = dir.file("Heslo.atavia");
    conn.execute(
        "ATTACH DATABASE ?1 AS export KEY 'tajné'",
        [secret.to_string_lossy()],
    )
    .unwrap();
    conn.query_row("SELECT sqlcipher_export('export')", [], |_| Ok(()))
        .unwrap();
    conn.execute_batch(&format!(
        "PRAGMA export.user_version = {}; PRAGMA export.application_id = {}; DETACH DATABASE export",
        atavia_core::store::SCHEMA_VERSION,
        atavia_core::store::APPLICATION_ID,
    ))
    .unwrap();
    let before = std::fs::read(&secret).unwrap();
    let s = Store::open_with_password(&secret, Some("tajné")).unwrap();
    assert_eq!(s.stats().unwrap().people, 1);
    drop(s);
    assert!(std::fs::read(&secret).unwrap() == before);
}

/// Soubor jen pro čtení bez vzkazu se prohlíží přímo a nezmění se.
#[cfg(unix)]
#[test]
fn read_only_file_is_not_changed() {
    use std::os::unix::fs::PermissionsExt;
    let dir = Dir::new("cteni");
    let file = dir.file("Rodina.atavia");
    drop(new_tree(&file));
    remove_notice(&file);
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444)).unwrap();
    if atavia_core::safety::is_writable(&file) {
        eprintln!("přeskočeno: práva pro tento účet neplatí");
        return;
    }
    let before = std::fs::read(&file).unwrap();
    let s = Store::open(&file).unwrap();
    assert!(s.is_read_only());
    assert_eq!(s.stats().unwrap().people, 1);
    drop(s);
    assert!(std::fs::read(&file).unwrap() == before);
}

/// Záloha rodokmenu vzkaz obsahuje taky a jde obnovit.
#[test]
fn backup_carries_the_notice() {
    let dir = Dir::new("zaloha");
    let file = dir.file("Rodina.atavia");
    drop(new_tree(&file));
    let backups = Backups::new(&dir.file("Zálohy"), &file);
    let backup = backups.create_from_file(&file, None, 10, 30).unwrap();
    assert!(notice(&backup).is_some());
}
