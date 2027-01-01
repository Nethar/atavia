//! Bezpečnost ukládání: pád uprostřed zápisu, přerušené „Uložit jako“ (plný
//! disk), uříznutý soubor a obnovení ze záloh. Data jsou syntetická.

use std::path::{Path, PathBuf};

use atavia_core::safety::{Backups, verify_file, write_atomic};
use atavia_core::{Name, NameKind, PersonData, Sex, Store, StoreError};

struct TempDir(PathBuf);
impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("atavia-safety-{name}-{}", std::process::id()));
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
        sex: Some(Sex::Male),
        living: true,
        names: vec![Name {
            given: given.into(),
            surname: "Bezpečný".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn tree_with(path: &Path, people: usize) {
    let mut s = Store::open(path).unwrap();
    for i in 0..people {
        s.create_person(&person(&format!("Osoba{i}"))).unwrap();
    }
}

fn count(path: &Path) -> i64 {
    Store::open(path).unwrap().stats().unwrap().people
}

#[test]
fn crash_in_the_middle_of_a_write_rolls_back() {
    let dir = TempDir::new("crash");
    let path = dir.path("strom.atavia");
    tree_with(&path, 50);

    // Rozepsaná úprava: malá mezipaměť donutí SQLite zapisovat do souboru
    // ještě před dokončením. Kopie souboru a žurnálu v tu chvíli = stav disku při pádu.
    let crash_db = dir.path("pad.atavia");
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.pragma_update(None, "cache_size", 1).unwrap();
        conn.execute_batch("BEGIN").unwrap();
        for i in 0..2000 {
            conn.execute(
                "INSERT INTO person (sex, living, legacy_id) VALUES ('M', 1, ?1)",
                [format!("nedokončeno {i} {}", "x".repeat(200))],
            )
            .unwrap();
        }
        let journal = PathBuf::from(format!("{}-journal", path.display()));
        assert!(journal.exists(), "žurnál musí během zápisu existovat");
        std::fs::copy(&path, &crash_db).unwrap();
        std::fs::copy(&journal, format!("{}-journal", crash_db.display())).unwrap();
        // spojení zanikne bez potvrzení (jako pád programu)
    }
    // po „pádu“ se soubor otevře v posledním dokončeném stavu
    assert_eq!(count(&crash_db), 50);
    verify_file(&crash_db).unwrap();
    assert_eq!(count(&path), 50);
}

#[test]
fn interrupted_save_as_keeps_the_old_file() {
    let dir = TempDir::new("save");
    let target = dir.path("cil.atavia");
    tree_with(&target, 10);

    // zápis selže v půlce (např. plný disk): cíl zůstane, dočasný soubor zmizí
    let err = write_atomic(&target, |tmp| {
        std::fs::write(tmp, b"SQLite format 3\0 jen kus")?;
        Err(StoreError::Io(std::io::Error::other("disk je plný")))
    });
    assert!(err.is_err());
    assert_eq!(count(&target), 10);
    let leftovers: Vec<_> = std::fs::read_dir(&dir.0)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "zůstal dočasný soubor");

    // povedené uložení cíl nahradí celé
    let mut other = Store::in_memory().unwrap();
    for i in 0..3 {
        other.create_person(&person(&format!("Nový{i}"))).unwrap();
    }
    other.save_as(&target).unwrap();
    assert_eq!(count(&target), 3);
}

/// Uložit kopii: v kopii je všechno i s fotkami, starší kopii nahradí a další úpravy jdou
/// jen do původního souboru.
#[test]
fn copy_is_complete_and_the_original_stays_in_use() {
    let dir = TempDir::new("kopie");
    let path = dir.path("rodina.atavia");
    let copy = dir.path("rodina 2026-12-24.atavia");
    let photo = dir.path("foto.jpg");
    let bytes: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
    std::fs::write(&photo, &bytes).unwrap();
    tree_with(&copy, 1); // starší kopie stejného jména

    let mut store = Store::open(&path).unwrap();
    let id = store.create_person(&person("Jan")).unwrap();
    store.create_person(&person("Petr")).unwrap();
    let new = atavia_core::media::NewMedia {
        path: photo.to_string_lossy().into_owned(),
        ..Default::default()
    };
    let media = store.add_media(Some(id), &[new]).unwrap();
    store.save_as(&copy).unwrap();
    store.create_person(&person("Pavel")).unwrap();
    assert_eq!(store.stats().unwrap().people, 3);

    verify_file(&copy).unwrap();
    // fotka je uvnitř kopie, ne jen odkaz na soubor na disku
    std::fs::remove_file(&photo).unwrap();
    let copied = Store::open(&copy).unwrap();
    assert_eq!(copied.stats().unwrap().people, 2);
    assert_eq!(copied.stored_media(&media).unwrap(), vec![bytes]);
    drop(store);
    assert_eq!(count(&path), 3);
}

#[test]
fn damaged_file_is_detected_and_restored_from_backup() {
    let dir = TempDir::new("restore");
    let path = dir.path("rodina.atavia");
    tree_with(&path, 40);
    let backups = Backups::new(&dir.path("zalohy"), &path);
    let store = Store::open(&path).unwrap();
    let first = backups.create(&store, 10, 30).unwrap();
    verify_file(&first).unwrap();
    drop(store);

    // uříznutý soubor (přerušené kopírování, vadný disk)
    let bytes = std::fs::read(&path).unwrap();
    std::fs::write(&path, &bytes[..bytes.len() / 3]).unwrap();
    assert!(Store::open(&path).is_err());
    assert!(verify_file(&path).is_err());

    // přepsané stránky uprostřed souboru
    let mut garbled = bytes.clone();
    for b in garbled.iter_mut().skip(4096).take(8192) {
        *b = 0xA5;
    }
    std::fs::write(&path, &garbled).unwrap();
    assert!(
        Store::open(&path).and_then(|s| s.stats()).is_err() || verify_file(&path).is_err(),
        "poškození musí být poznat"
    );

    let list = backups.list();
    assert_eq!(list.len(), 1);
    backups
        .restore(Path::new(&list[0].path), &path, None)
        .unwrap();
    assert_eq!(count(&path), 40);
    // poškozený soubor je odložený mezi zálohami, nic se nemaže
    let aside = std::fs::read_dir(backups.dir())
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().contains("před obnovením"));
    assert!(aside);
    // odložený stav je v seznamu záloh, takže se obnovení dá vrátit
    let list = backups.list();
    assert_eq!(list.len(), 2, "{list:?}");
    assert_eq!(list.iter().filter(|b| b.before_restore).count(), 1);
}

#[test]
fn backups_rotate() {
    let dir = TempDir::new("rotate");
    let path = dir.path("rodina.atavia");
    tree_with(&path, 5);
    let store = Store::open(&path).unwrap();
    let backups = Backups::new(&dir.path("zalohy"), &path);
    // zálohy ze dřívějších dnů (jména podle času pořízení)
    std::fs::create_dir_all(backups.dir()).unwrap();
    for day in 1..=9 {
        for hour in [8, 12, 18] {
            let p = backups
                .dir()
                .join(format!("rodina 2026-11-0{day} {hour:02}-00-00.ancestry"));
            store.save_as(&p).unwrap();
        }
    }
    // stav odložený před obnovením (název v jazyce programu) se rotací nemaže
    let aside = backups
        .dir()
        .join("rodina before restore 2026-10-01 08-00-00.ancestry");
    store.save_as(&aside).unwrap();
    backups.create(&store, 3, 5).unwrap();
    assert!(aside.exists(), "odložený stav zůstane");
    let list: Vec<_> = backups
        .list()
        .into_iter()
        .filter(|b| !b.before_restore)
        .collect();
    assert_eq!(
        backups.list().iter().filter(|b| b.before_restore).count(),
        1
    );
    // 3 nejnovější + nejnovější z dalších dnů, celkem nejvýš 5 dnů
    let days: std::collections::BTreeSet<_> =
        list.iter().map(|b| b.created[..10].to_string()).collect();
    assert!(list.len() <= 3 + 5, "{list:?}");
    assert!(days.len() <= 5, "{days:?}");
    assert!(list[0].created.starts_with("20"));
    // jiný rodokmen se stejným jménem z jiné složky má vlastní zálohy
    let other = Backups::new(
        &dir.path("zalohy"),
        &dir.path("jinde").join("rodina.atavia"),
    );
    assert_ne!(other.dir(), backups.dir());
}

#[test]
fn damaged_header_is_not_mistaken_for_password() {
    let dir = TempDir::new("header");
    // nuly na začátku (přerušený zápis, nedostažený soubor z cloudu)
    let zeros = dir.path("nuly.atavia");
    std::fs::write(&zeros, vec![0u8; 8192]).unwrap();
    assert!(!atavia_core::safety::is_encrypted(&zeros));
    assert!(matches!(Store::open(&zeros), Err(StoreError::Damaged(_))));
    // nesmysl s useknutou stránkou
    let junk = dir.path("nesmysl.atavia");
    std::fs::write(&junk, b"tohle neni rodokmen, jen text bez stranek").unwrap();
    assert!(matches!(Store::open(&junk), Err(StoreError::Damaged(_))));
    // skutečně zaheslovaný rodokmen se dál pozná podle hesla
    let locked = dir.path("heslo.atavia");
    {
        let mut s = Store::open(&locked).unwrap();
        s.create_person(&person("Jan")).unwrap();
        s.set_password(Some(&locked), Some("tajne")).unwrap();
    }
    assert!(atavia_core::safety::is_encrypted(&locked));
    assert!(matches!(
        Store::open(&locked),
        Err(StoreError::PasswordRequired)
    ));
}

#[test]
fn read_only_file_is_recognised_and_explained() {
    let dir = TempDir::new("readonly");
    let file = dir.path("rodokmen.atavia");
    {
        let mut s = Store::open(&file).unwrap();
        s.create_person(&person("Jan")).unwrap();
    }
    assert!(atavia_core::safety::is_writable(&file));
    let mut perms = std::fs::metadata(&file).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(true);
    std::fs::set_permissions(&file, perms.clone()).unwrap();
    // správce systému (root) smí zapisovat i do souboru jen pro čtení: pak není co ověřit
    let can_write_anyway = std::fs::OpenOptions::new().append(true).open(&file).is_ok();
    if !can_write_anyway {
        assert!(!atavia_core::safety::is_writable(&file));
        let mut s = Store::open(&file).unwrap();
        let err = s.create_person(&person("Petr")).unwrap_err().to_string();
        assert!(err.contains("jen pro čtení"), "{err}");
    }
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    std::fs::set_permissions(&file, perms).unwrap();
}

/// Zálohy rodokmenu, který už na svém místě není: najdou se i po smazání nebo přejmenování
/// a dají se vrátit na původní místo i jinam.
#[test]
fn backups_of_a_missing_tree_are_found_and_restored() {
    let dir = std::env::temp_dir().join(format!("atavia-missing-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    let root = dir.join("Zálohy");
    std::fs::create_dir_all(&root).unwrap();
    let old = dir.join("Novák-rod.atavia");
    drop(Store::open(&old).unwrap());
    let own = Backups::new(&root, &old);
    own.create_from_file(&old, None, 10, 30).unwrap();
    std::fs::create_dir_all(root.join("cizí složka")).unwrap();

    let renamed = dir.join("Novákovi.atavia");
    std::fs::rename(&old, &renamed).unwrap();
    assert!(Backups::new(&root, &renamed).list().is_empty());

    let all = Backups::all(&root, std::slice::from_ref(&renamed));
    assert_eq!(all.len(), 1);
    assert_eq!(
        all[0].name, "Novákovi",
        "zálohy jdou s přejmenovaným souborem"
    );
    assert_eq!(all[0].backups[0].former.as_deref(), Some("Novák-rod"));
    let all = Backups::all(&root, std::slice::from_ref(&old));
    assert_eq!(all[0].path.as_deref(), Some(old.to_string_lossy().as_ref()));
    assert!(!all[0].exists && all[0].folder);

    let source = Backups::from_dir(Path::new(&all[0].dir)).unwrap();
    let backup = Path::new(&all[0].backups[0].path);
    source.restore(backup, &old, None).unwrap();
    assert!(old.exists());
    assert_eq!(source.list().len(), 1, "nebylo co odkládat");

    // přes existující soubor: odloží se k jeho zálohám, ne k cizím
    let target = Backups::new(&root, &renamed);
    source.restore_as(&target, backup, &renamed, None).unwrap();
    assert_eq!(target.list().len(), 1);
    assert!(target.list()[0].before_restore);
    assert_eq!(source.list().len(), 1);
    std::fs::remove_dir_all(&dir).ok();
}
