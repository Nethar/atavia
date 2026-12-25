//! Rodokmen chráněný heslem (SQLCipher): nastavení, změna, zrušení, zálohy,
//! obnovení a pád uprostřed změny hesla. Data jsou syntetická.

use std::path::{Path, PathBuf};

use atavia_core::safety::{Backups, is_encrypted, verify_file, verify_file_with};
use atavia_core::{Name, NameKind, PersonData, Sex, Store, StoreError};

struct TempDir(PathBuf);
impl TempDir {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("atavia-password-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn person(given: &str) -> PersonData {
    PersonData {
        sex: Some(Sex::Female),
        living: true,
        names: vec![Name {
            given: given.into(),
            surname: "Tajná".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn tree(path: &Path, people: &[&str]) -> Store {
    let mut s = Store::open(path).unwrap();
    for p in people {
        s.create_person(&person(p)).unwrap();
    }
    s
}

fn names(store: &Store) -> Vec<String> {
    store
        .person_summaries()
        .unwrap()
        .into_iter()
        .map(|p| format!("{} {}", p.given, p.surname))
        .collect()
}

/// Obsahuje soubor text čitelně (nezašifrovaně)?
fn contains_plain(path: &Path, text: &str) -> bool {
    let bytes = std::fs::read(path).unwrap();
    bytes.windows(text.len()).any(|w| w == text.as_bytes())
}

#[test]
fn set_change_and_remove_password() {
    let dir = TempDir::new("cycle");
    let path = dir.path("rodokmen.atavia");
    let mut store = tree(&path, &["Anežka", "Božena"]);
    assert!(!is_encrypted(&path));
    assert!(contains_plain(&path, "Anežka"));

    store
        .set_password(Some(&path), Some("tajné heslo's"))
        .unwrap();
    assert!(store.has_password());
    assert!(is_encrypted(&path));
    assert!(!contains_plain(&path, "Anežka"), "jména nesmí být čitelná");
    // dál se s ním normálně pracuje a úpravy jdou do zašifrovaného souboru
    store.create_person(&person("Cecílie")).unwrap();
    drop(store);

    assert!(matches!(
        Store::open(&path),
        Err(StoreError::PasswordRequired)
    ));
    assert!(matches!(
        Store::open_with_password(&path, Some("špatné")),
        Err(StoreError::WrongPassword)
    ));
    let mut store = Store::open_with_password(&path, Some("tajné heslo's")).unwrap();
    assert_eq!(names(&store).len(), 3);
    assert!(verify_file(&path).is_err());
    verify_file_with(&path, Some("tajné heslo's")).unwrap();

    store.set_password(Some(&path), Some("nové")).unwrap();
    drop(store);
    assert!(matches!(
        Store::open_with_password(&path, Some("tajné heslo's")),
        Err(StoreError::WrongPassword)
    ));
    let mut store = Store::open_with_password(&path, Some("nové")).unwrap();

    store.set_password(Some(&path), None).unwrap();
    assert!(!store.has_password());
    drop(store);
    assert!(!is_encrypted(&path));
    let store = Store::open(&path).unwrap();
    assert_eq!(names(&store).len(), 3);
    // heslo se u souboru bez hesla nepoužije
    Store::open_with_password(&path, Some("cokoli")).unwrap();
}

#[test]
fn empty_password_is_refused() {
    let dir = TempDir::new("empty");
    let path = dir.path("r.atavia");
    let mut store = tree(&path, &["Dana"]);
    assert!(matches!(
        store.set_password(Some(&path), Some("")),
        Err(StoreError::Invalid(_))
    ));
    assert!(!is_encrypted(&path));
}

#[test]
fn undo_history_survives_password_change() {
    let dir = TempDir::new("undo");
    let path = dir.path("r.atavia");
    let mut store = tree(&path, &["Eva", "Františka"]);
    store.set_password(Some(&path), Some("x")).unwrap();
    store.undo().unwrap();
    assert_eq!(names(&store).len(), 1);
    store.redo().unwrap();
    assert_eq!(names(&store).len(), 2);
}

#[test]
fn unsaved_tree_gets_password_on_save() {
    let dir = TempDir::new("unsaved");
    let mut store = Store::in_memory().unwrap();
    store.create_person(&person("Gabriela")).unwrap();
    store.set_password(None, Some("heslo")).unwrap();
    let path = dir.path("novy.atavia");
    store.save_as(&path).unwrap();
    assert!(is_encrypted(&path));
    assert!(!contains_plain(&path, "Gabriela"));
    let reopened = Store::open_with_password(&path, Some("heslo")).unwrap();
    assert_eq!(names(&reopened), ["Gabriela Tajná"]);
}

#[test]
fn backups_are_encrypted_and_need_password() {
    let dir = TempDir::new("backups");
    let path = dir.path("rodokmen.atavia");
    let backups = Backups::new(&dir.path("zalohy"), &path);
    let mut store = tree(&path, &["Hana"]);
    let plain_backup = backups.create(&store, 10, 30).unwrap();
    assert!(contains_plain(&plain_backup, "Hana"));

    store.set_password(Some(&path), Some("heslo")).unwrap();
    // stará záloha bez hesla se převede, aby v ní nezůstala čitelná data
    assert_eq!(backups.change_password(None, Some("heslo")).unwrap(), 1);
    assert!(!contains_plain(&plain_backup, "Hana"));
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let backup = backups.create(&store, 10, 30).unwrap();
    for b in [&plain_backup, &backup] {
        assert!(is_encrypted(b));
        assert!(matches!(verify_file(b), Err(StoreError::PasswordRequired)));
        assert!(matches!(
            verify_file_with(b, Some("jiné")),
            Err(StoreError::WrongPassword)
        ));
        assert!(matches!(Store::open(b), Err(StoreError::PasswordRequired)));
        verify_file_with(b, Some("heslo")).unwrap();
    }
    drop(store);

    // obnovení ze zálohy jen se správným heslem; soubor zůstane chráněný
    assert!(backups.restore(&backup, &path, None).is_err());
    assert!(backups.restore(&backup, &path, Some("jiné")).is_err());
    backups.restore(&backup, &path, Some("heslo")).unwrap();
    let restored = Store::open_with_password(&path, Some("heslo")).unwrap();
    assert_eq!(names(&restored), ["Hana Tajná"]);

    // po zrušení hesla se zálohy zase odemknou
    let mut restored = restored;
    restored.set_password(Some(&path), None).unwrap();
    assert!(backups.change_password(Some("heslo"), None).unwrap() >= 2);
    for b in backups.list() {
        verify_file(Path::new(&b.path)).unwrap();
    }
}

#[test]
fn save_as_keeps_password() {
    let dir = TempDir::new("saveas");
    let path = dir.path("a.atavia");
    let mut store = tree(&path, &["Ivana"]);
    store.set_password(Some(&path), Some("pw")).unwrap();
    let copy = dir.path("b.atavia");
    store.save_as(&copy).unwrap();
    assert!(matches!(
        Store::open(&copy),
        Err(StoreError::PasswordRequired)
    ));
    Store::open_with_password(&copy, Some("pw")).unwrap();
}

#[test]
fn merging_a_protected_tree_needs_password() {
    use atavia_core::ImportError;
    use atavia_core::media::merge::load_other;
    let dir = TempDir::new("merge");
    let path = dir.path("druhy.atavia");
    let mut store = tree(&path, &["Jitka"]);
    store.set_password(Some(&path), Some("heslo")).unwrap();
    drop(store);
    assert!(matches!(
        load_other(&path, None, false),
        Err(ImportError::Store(StoreError::PasswordRequired))
    ));
    assert!(matches!(
        load_other(&path, Some("jiné"), false),
        Err(ImportError::Store(StoreError::WrongPassword))
    ));
    let other = load_other(&path, Some("heslo"), false).unwrap();
    assert_eq!(names(&other.store), ["Jitka Tajná"]);
}

#[test]
fn extract_from_protected_tree() {
    let dir = TempDir::new("extract");
    let path = dir.path("r.atavia");
    let mut store = tree(&path, &["Klára", "Lucie"]);
    store.set_password(Some(&path), Some("heslo")).unwrap();
    let ids = store.person_ids().unwrap();
    let part = store.extract(&ids[..1]).unwrap();
    assert_eq!(names(&part).len(), 1);
    // oddělený rodokmen zůstane chráněný stejným heslem
    let out = dir.path("cast.atavia");
    part.save_as(&out).unwrap();
    assert!(is_encrypted(&out));
    Store::open_with_password(&out, Some("heslo")).unwrap();
}
