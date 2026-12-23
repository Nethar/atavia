//! Zámek rodokmenu: zamčený jde jen prohlížet, odemčení platí do zavření, heslo je volitelné.

use std::path::{Path, PathBuf};

use atavia_core::lock::file_has_lock;
use atavia_core::{Name, NameKind, PersonData, Store, StoreError, TreeInfo};

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("atavia-lock-{name}-{}", std::process::id()));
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
            surname: "Zamčený".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn refused(s: &mut Store) {
    let people = s.stats().unwrap().people;
    let err = s.create_person(&person("Petr")).unwrap_err();
    assert!(matches!(err, StoreError::Locked), "{err}");
    assert!(matches!(s.undo(), Err(StoreError::Locked)));
    assert!(matches!(s.redo(), Err(StoreError::Locked)));
    assert!(matches!(s.lock(Some("jiné")), Err(StoreError::Locked)));
    assert!(matches!(
        s.set_password(None, Some("heslo")),
        Err(StoreError::Locked)
    ));
    // zápis mimo historii
    assert!(s.set_meta("active_person", "1").is_err());
    assert_eq!(s.history_state().undo, None);
    assert!(s.is_read_only());
    assert_eq!(s.stats().unwrap().people, people);
}

fn new_tree(path: &Path) -> Store {
    let mut s = Store::open(path).unwrap();
    s.create_person(&person("Jan")).unwrap();
    s
}

#[test]
fn locked_tree_is_only_for_viewing() {
    let dir = Dir::new("bez-hesla");
    let file = dir.file("Rodina.atavia");
    let mut s = new_tree(&file);
    assert!(!file_has_lock(&file));
    s.lock(None).unwrap();
    assert!(file_has_lock(&file));
    refused(&mut s);
    drop(s);

    let before = std::fs::read(&file).unwrap();
    let mut s = Store::open(&file).unwrap();
    let state = s.lock_state().unwrap();
    assert!(state.on && state.locked && !state.password);
    refused(&mut s);
    let id = s.person_ids().unwrap()[0];
    assert!(s.person_card(id).unwrap().is_some());
    assert!(std::fs::read(&file).unwrap() == before, "soubor se změnil");

    // odemčení platí do zavření
    s.unlock(None).unwrap();
    s.create_person(&person("Petr")).unwrap();
    let state = s.lock_state().unwrap();
    assert!(state.on && !state.locked);
    s.relock().unwrap();
    refused(&mut s);
    s.unlock(None).unwrap();
    // Zpět se po odemčení vrátí
    s.undo().unwrap().unwrap();
    drop(s);
    let mut s = Store::open(&file).unwrap();
    refused(&mut s);

    // vypnutí zámku je trvalé
    s.remove_lock(None).unwrap();
    s.create_person(&person("Pavel")).unwrap();
    drop(s);
    assert!(!file_has_lock(&file));
    let mut s = Store::open(&file).unwrap();
    assert_eq!(s.lock_state().unwrap(), Default::default());
    s.create_person(&person("Karel")).unwrap();
}

#[test]
fn lock_password() {
    let dir = Dir::new("heslo");
    let file = dir.file("Rodina.atavia");
    let mut s = new_tree(&file);
    s.lock(Some("tajné")).unwrap();
    drop(s);
    let bytes = std::fs::read(&file).unwrap();
    assert!(!bytes.windows(6).any(|w| w == "tajné".as_bytes()));

    let mut s = Store::open(&file).unwrap();
    assert!(s.lock_state().unwrap().password);
    for wrong in [None, Some(""), Some("jiné")] {
        assert!(matches!(s.unlock(wrong), Err(StoreError::WrongPassword)));
        assert!(matches!(
            s.remove_lock(wrong),
            Err(StoreError::WrongPassword)
        ));
        refused(&mut s);
    }
    s.unlock(Some("tajné")).unwrap();
    s.create_person(&person("Petr")).unwrap();
    // už odemčený se vypne bez dalšího zadání hesla
    s.remove_lock(None).unwrap();
    assert!(!s.lock_state().unwrap().on);
}

#[test]
fn copies_of_locked_tree() {
    let dir = Dir::new("kopie");
    let file = dir.file("Rodina.atavia");
    let mut s = new_tree(&file);
    s.lock(Some("tajné")).unwrap();

    // Uložit jako zámek zachová
    let copy = dir.file("Kopie.atavia");
    s.save_as(&copy).unwrap();
    let mut c = Store::open(&copy).unwrap();
    c.keep_unlocked_from(&s).unwrap();
    refused(&mut c);
    // zapomenuté heslo: kopie bez zámku
    c.drop_lock().unwrap();
    c.create_person(&person("Petr")).unwrap();
    drop(c);
    assert!(!file_has_lock(&copy));
    refused(&mut s);

    // odemčený rodokmen zůstane po Uložit jako odemčený, zámek v kopii ale je
    s.unlock(Some("tajné")).unwrap();
    let second = dir.file("Druhá.atavia");
    s.save_as(&second).unwrap();
    let mut c = Store::open(&second).unwrap();
    assert!(c.is_tree_locked());
    c.keep_unlocked_from(&s).unwrap();
    c.create_person(&person("Petr")).unwrap();
    assert!(file_has_lock(&second));
}

#[test]
fn new_tree_from_selection_is_not_locked() {
    let dir = Dir::new("vyber");
    let file = dir.file("Rodina.atavia");
    let mut s = new_tree(&file);
    s.lock(None).unwrap();
    let id = s.person_ids().unwrap()[0];
    let mut part = s.extract(&[id]).unwrap();
    assert!(!part.lock_state().unwrap().on);
    part.create_person(&person("Petr")).unwrap();
}

#[test]
fn encrypted_tree_can_be_locked_too() {
    let dir = Dir::new("sifra");
    let file = dir.file("Rodina.atavia");
    let mut s = new_tree(&file);
    s.set_password(Some(&file), Some("šifra")).unwrap();
    s.lock(Some("tajné")).unwrap();
    let copy = dir.file("Kopie.atavia");
    s.save_as(&copy).unwrap();
    drop(s);
    let mut s = Store::open_with_password(&copy, Some("šifra")).unwrap();
    refused(&mut s);
    s.unlock(Some("tajné")).unwrap();
    // změna hesla soubor znovu otevře; odemčení přitom vydrží
    s.set_password(Some(&copy), Some("nová")).unwrap();
    s.create_person(&person("Petr")).unwrap();
    assert!(s.lock_state().unwrap().on);
}

/// Zámek je jen řádek v `meta`: verze schématu se nemění, takže soubor otevřou i starší verze
/// programu (zámek neznají a neruší ho), a běžné úpravy ani Zpět se zámku nedotknou.
#[test]
fn lock_keeps_the_file_format() {
    let dir = Dir::new("format");
    let file = dir.file("Rodina.atavia");
    let version = |f: &Path| -> i64 {
        rusqlite::Connection::open(f)
            .unwrap()
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap()
    };
    let mut s = new_tree(&file);
    let before = version(&file);
    s.set_tree_info(&TreeInfo {
        name: "Rodina".into(),
        ..Default::default()
    })
    .unwrap();
    s.lock(None).unwrap();
    s.unlock(None).unwrap();
    s.undo().unwrap().unwrap();
    assert!(s.lock_state().unwrap().on);
    assert_eq!(version(&file), before);
}
