//! Rodokmen, do kterého uživatel nemá právo zapisovat (soubor jen pro čtení, složka bez
//! práva zápisu): prohlížet jde celý, nic se nezapíše a úprava skončí srozumitelnou chybou.
//! Práva se nastavují jako na Unixu; Windows ověřují testy ovládání (`e2e/read-only.test.mjs`).
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use atavia_core::safety::{Backups, is_writable};
use atavia_core::{Name, NameKind, PersonData, Sex, Store, StoreError};

/// Složka s rodokmenem; práva se na konci vrátí, aby šla smazat.
struct Tree {
    dir: PathBuf,
    file: PathBuf,
}

impl Tree {
    fn new(name: &str, password: Option<&str>) -> Self {
        let dir = std::env::temp_dir().join(format!("atavia-ro-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join("sdilene")).unwrap();
        let file = dir.join("sdilene/Rodina.atavia");
        let mut s = Store::open(&file).unwrap();
        s.create_person(&person("Jan")).unwrap();
        if password.is_some() {
            s.set_password(Some(&file), password).unwrap();
        }
        Tree { dir, file }
    }

    fn folder(&self) -> &Path {
        self.file.parent().unwrap()
    }

    /// Obsah složky: názvy a bajty souborů.
    fn contents(&self) -> Vec<(String, Vec<u8>)> {
        let mut out: Vec<_> = std::fs::read_dir(self.folder())
            .unwrap()
            .map(|e| {
                let e = e.unwrap();
                (
                    e.file_name().to_string_lossy().into_owned(),
                    std::fs::read(e.path()).unwrap(),
                )
            })
            .collect();
        out.sort();
        out
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        chmod(self.folder(), 0o755);
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

fn chmod(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn person(given: &str) -> PersonData {
    PersonData {
        sex: Some(Sex::Male),
        living: true,
        names: vec![Name {
            given: given.into(),
            surname: "Čtenář".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// Prohlížení, pokus o úpravu, záloha a uložení jinam; soubor i složka zůstanou beze změny.
fn browse(tree: &Tree, password: Option<&str>) {
    // správce systému (root) smí zapisovat všude: pak není co ověřit
    if is_writable(&tree.file) {
        eprintln!("přeskočeno: práva pro tento účet neplatí");
        return;
    }
    let before = tree.contents();
    let mut s = Store::open_with_password(&tree.file, password).unwrap();
    assert!(s.is_read_only());
    let id = s.person_summaries().unwrap()[0].id;
    assert_eq!(s.person_card(id).unwrap().unwrap().names[0].given, "Jan");
    assert_eq!(s.stats().unwrap().people, 1);
    s.save_portrait_focuses(&[]).unwrap();

    // úprava: srozumitelná chyba a žádná změna ani v otevřeném rodokmenu
    let err = s.create_person(&person("Petr")).unwrap_err();
    assert!(matches!(err, StoreError::ReadOnly), "{err}");
    assert!(err.to_string().contains("jen pro čtení"), "{err}");
    assert!(err.to_string().contains("Uložit jako"), "{err}");
    assert!(s.set_meta("active_person", "1").is_err());
    assert!(matches!(
        s.set_password(Some(&tree.file), Some("nove")),
        Err(StoreError::ReadOnly)
    ));
    assert_eq!(s.stats().unwrap().people, 1);
    assert_eq!(s.history_state().undo, None);

    // záloha jde do složky programu
    Backups::new(&tree.dir.join("zalohy"), &tree.file)
        .create_from_file(&tree.file, password, 10, 30)
        .unwrap();

    // uložení jinam: nový soubor jde upravovat a heslo zůstane
    let copy = tree.dir.join("Kopie.atavia");
    s.save_as(&copy).unwrap();
    drop(s);
    assert_eq!(atavia_core::safety::is_encrypted(&copy), password.is_some());
    let mut c = Store::open_with_password(&copy, password).unwrap();
    assert!(!c.is_read_only());
    c.create_person(&person("Petr")).unwrap();
    assert_eq!(c.stats().unwrap().people, 2);

    assert!(tree.contents() == before, "složka s rodokmenem se změnila");
}

/// Soubor jako ze starší verze programu: chybí v něm doplňky schématu.
fn make_older(file: &Path) {
    let conn = rusqlite::Connection::open(file).unwrap();
    conn.execute_batch("DROP TABLE media_focus; ALTER TABLE source DROP COLUMN volume")
        .unwrap();
}

#[test]
fn folder_without_write_access() {
    let tree = Tree::new("slozka", None);
    chmod(tree.folder(), 0o555);
    browse(&tree, None);
}

#[test]
fn read_only_file_in_writable_folder() {
    let tree = Tree::new("soubor", None);
    chmod(&tree.file, 0o444);
    browse(&tree, None);
}

#[test]
fn older_file_opens_without_upgrading_it() {
    let tree = Tree::new("starsi", None);
    make_older(&tree.file);
    chmod(tree.folder(), 0o555);
    browse(&tree, None);
}

#[test]
fn password_protected_tree() {
    let tree = Tree::new("heslo", Some("tajne"));
    chmod(tree.folder(), 0o555);
    if !is_writable(&tree.file) {
        assert!(matches!(
            Store::open(&tree.file),
            Err(StoreError::PasswordRequired)
        ));
        assert!(matches!(
            Store::open_with_password(&tree.file, Some("jine")),
            Err(StoreError::WrongPassword)
        ));
    }
    browse(&tree, Some("tajne"));
}

#[test]
fn older_password_protected_tree() {
    let tree = Tree::new("starsi-heslo", None);
    make_older(&tree.file);
    // heslo se nastaví kopií, která starší podobu tabulek zachová
    let conn = rusqlite::Connection::open(&tree.file).unwrap();
    let locked = tree.folder().join("zamcene.atavia");
    conn.execute(
        "ATTACH DATABASE ?1 AS export KEY 'tajne'",
        [locked.to_string_lossy()],
    )
    .unwrap();
    conn.query_row("SELECT sqlcipher_export('export')", [], |_| Ok(()))
        .unwrap();
    for pragma in ["user_version", "application_id"] {
        let value: i64 = conn.pragma_query_value(None, pragma, |r| r.get(0)).unwrap();
        conn.pragma_update(Some("export"), pragma, value).unwrap();
    }
    drop(conn);
    std::fs::rename(&locked, &tree.file).unwrap();
    chmod(tree.folder(), 0o555);
    browse(&tree, Some("tajne"));
}
