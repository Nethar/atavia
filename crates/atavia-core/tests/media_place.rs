//! Přesun fotek a souborů z rodokmenu do složky, zpátky a hledání přesunuté složky.
//! Jen vymyšlená data.

use std::path::{Path, PathBuf};

use atavia_core::media::place::{FolderState, suggested_folder};
use atavia_core::media::{NewMedia, PortraitChange};
use atavia_core::sources::{Citation, SourceData};
use atavia_core::{EventData, Name, NameKind, PersonData, Store};

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("atavia-place-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(dir.join("vstup")).unwrap();
        Self(dir)
    }
    fn file(&self, name: &str) -> String {
        let path = self.0.join("vstup").join(name);
        std::fs::write(&path, format!("obsah {name}")).unwrap();
        path.to_string_lossy().into_owned()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn person(s: &mut Store, given: &str) -> i64 {
    s.create_person(&PersonData {
        names: vec![Name {
            kind: NameKind::Birth,
            given: given.into(),
            surname: "Novák".into(),
            ..Default::default()
        }],
        ..Default::default()
    })
    .unwrap()
}

fn media(path: String) -> NewMedia {
    NewMedia {
        path,
        ..Default::default()
    }
}

/// Rodokmen s fotkou osoby, společnou fotkou, nepřiřazeným souborem, výřezem u pramene
/// a portrétem.
fn tree(dir: &Dir) -> Store {
    let mut s = Store::open(dir.0.join("Novákovi.atavia")).unwrap();
    let (jan, eva) = (person(&mut s, "Jan"), person(&mut s, "Eva"));
    s.add_media(Some(jan), &[media(dir.file("dum.jpg"))])
        .unwrap();
    let both = s
        .add_media(Some(jan), &[media(dir.file("svatba.jpg"))])
        .unwrap();
    s.assign_media(&both, &[eva]).unwrap();
    s.add_media(None, &[media(dir.file("dopis.pdf"))]).unwrap();
    s.set_portrait(
        jan,
        &PortraitChange::File {
            path: dir.file("jan.jpg"),
            link: false,
            shrink: false,
        },
    )
    .unwrap();
    let image = s
        .add_citation_image("Matrika", "jpg", b"obsah matriky")
        .unwrap();
    let source = s
        .create_source(&SourceData {
            title: "Matrika N Zhoř".into(),
            ..Default::default()
        })
        .unwrap();
    s.create_person(&PersonData {
        events: vec![EventData {
            kind: "birth".into(),
            citations: Some(vec![Citation {
                source,
                images: vec![image],
                ..Default::default()
            }]),
            ..Default::default()
        }],
        ..Default::default()
    })
    .unwrap();
    s
}

/// Obsah všech médií, ať jsou uložená kdekoli.
fn contents(s: &Store) -> Vec<Vec<u8>> {
    let mut out: Vec<_> = s
        .all_media()
        .unwrap()
        .iter()
        .map(|m| match &m.linked_path {
            Some(p) => std::fs::read(p).unwrap(),
            None => s.media_content(m.id).unwrap().unwrap().data,
        })
        .collect();
    out.sort();
    out
}

fn embedded(s: &Store) -> usize {
    s.all_media().unwrap().iter().filter(|m| m.embedded).count()
}

#[test]
fn out_and_back() {
    let dir = Dir::new("out");
    let mut s = tree(&dir);
    let before = contents(&s);
    let out = suggested_folder(&s, &dir.0, "Novákovi");
    assert_eq!(out, dir.0.join("Novákovi – soubory"));

    let c = s.media_out_counts(true).unwrap();
    assert_eq!((c.sources, c.people, c.shared, c.other), (1, 1, 1, 1));
    let all = s.media_out_counts(false).unwrap();
    assert_eq!(all.people, 2);

    assert_eq!(s.move_media_out(&out, true).unwrap(), 4);
    assert_eq!(embedded(&s), 1, "portrét zůstává uvnitř");
    assert_eq!(contents(&s), before);
    assert!(out.join("Osoby/Novák Jan/dum.jpg").is_file());
    assert!(out.join("Společné fotky/svatba.jpg").is_file());
    assert!(out.join("Ostatní soubory/dopis.pdf").is_file());
    assert_eq!(
        s.media_places().unwrap().folder.as_deref(),
        Some(&*out.to_string_lossy())
    );

    // další fotka se přidá do stejné složky a nic nepřepíše
    let input = dir.0.join("jiny");
    std::fs::create_dir_all(&input).unwrap();
    std::fs::write(input.join("dopis.pdf"), "jiný dopis").unwrap();
    s.add_media(
        None,
        &[media(
            input.join("dopis.pdf").to_string_lossy().into_owned(),
        )],
    )
    .unwrap();
    assert_eq!(s.media_folder_state(&out).unwrap(), FolderState::Ours);
    assert_eq!(s.move_media_out(&out, true).unwrap(), 1);
    assert_eq!(
        std::fs::read(out.join("Ostatní soubory/dopis (2).pdf")).unwrap(),
        "jiný dopis".as_bytes()
    );
    assert_eq!(
        std::fs::read(out.join("Ostatní soubory/dopis.pdf")).unwrap(),
        "obsah dopis.pdf".as_bytes()
    );

    // Zpět vrátí obsah do rodokmenu, soubory ve složce zůstanou
    s.undo().unwrap();
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(embedded(&s), 5);
    assert_eq!(contents(&s), before);
    assert!(out.join("Společné fotky/svatba.jpg").is_file());
    // cizí (už neodkazovaná) složka se podruhé nepoužije
    assert_eq!(s.media_folder_state(&out).unwrap(), FolderState::Used);
    assert!(s.move_media_out(&out, true).is_err());
    assert_eq!(
        suggested_folder(&s, &dir.0, "Novákovi"),
        dir.0.join("Novákovi – soubory 2")
    );

    s.redo().unwrap();
    std::fs::remove_file(out.join("Společné fotky/svatba.jpg")).unwrap();
    assert_eq!(s.missing_media().unwrap(), ["svatba.jpg"]);
    assert_eq!(s.move_media_in().unwrap(), 3);
    assert_eq!(embedded(&s), 4);
    assert!(out.join("Osoby/Novák Jan/dum.jpg").is_file());
    s.compact().unwrap();
}

#[test]
fn used_folder_and_failed_write_change_nothing() {
    let dir = Dir::new("used");
    let mut s = tree(&dir);
    let input = dir.0.join("vstup");
    assert_eq!(s.media_folder_state(&input).unwrap(), FolderState::Used);
    assert!(s.move_media_out(&input, false).is_err());
    // místo složky je v cestě soubor
    assert!(s.move_media_out(&input.join("dum.jpg/sem"), false).is_err());
    assert_eq!(embedded(&s), 5);

    // složka jen se systémovým souborem je prázdná
    let empty = dir.0.join("prazdna");
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::write(empty.join(".DS_Store"), "x").unwrap();
    assert_eq!(s.media_folder_state(&empty).unwrap(), FolderState::Empty);
}

fn move_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for name in ["Novákovi.atavia", "Novákovi – soubory"] {
        std::fs::rename(from.join(name), to.join(name)).unwrap();
    }
}

#[test]
fn folder_moved_with_tree_is_found() {
    let dir = Dir::new("moved");
    let mut s = tree(&dir);
    s.move_media_out(&dir.0.join("Novákovi – soubory"), true)
        .unwrap();
    let before = contents(&s);
    drop(s);
    let new = dir.0.join("jinde");
    move_all(&dir.0, &new);
    let mut s = Store::open(new.join("Novákovi.atavia")).unwrap();
    assert!(s.missing_media().unwrap().is_empty());
    assert_eq!(contents(&s), before);

    // i u zamčeného rodokmenu
    s.lock(None).unwrap();
    drop(s);
    let third = dir.0.join("treti");
    move_all(&new, &third);
    let s = Store::open(third.join("Novákovi.atavia")).unwrap();
    assert!(s.is_read_only());
    assert!(s.missing_media().unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn folder_moved_with_read_only_tree_is_found_without_writing() {
    use std::os::unix::fs::PermissionsExt;
    let dir = Dir::new("ro");
    let mut s = tree(&dir);
    s.move_media_out(&dir.0.join("Novákovi – soubory"), true)
        .unwrap();
    drop(s);
    let new = dir.0.join("jinde");
    move_all(&dir.0, &new);
    let file = new.join("Novákovi.atavia");
    let bytes = std::fs::read(&file).unwrap();
    let mode = |m| std::fs::set_permissions(&file, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o444);
    let s = Store::open(&file).unwrap();
    assert!(s.missing_media().unwrap().is_empty());
    // správce počítače smí zapisovat i do souboru jen pro čtení
    if s.is_read_only() {
        assert_eq!(std::fs::read(&file).unwrap(), bytes);
    }
    mode(0o644);
}

#[test]
fn chosen_folder_repairs_paths() {
    let dir = Dir::new("locate");
    let mut s = tree(&dir);
    let out = dir.0.join("Novákovi – soubory");
    s.move_media_out(&out, true).unwrap();
    let moved = dir.0.join("Přejmenovaná");
    std::fs::rename(&out, &moved).unwrap();
    assert_eq!(
        s.media_places().unwrap().missing_folder.as_deref(),
        Some(&*out.to_string_lossy())
    );
    assert_eq!(s.locate_media(&dir.0.join("vstup")).unwrap(), 3);
    s.undo().unwrap();
    assert_eq!(s.locate_media(&moved).unwrap(), 4);
    assert!(s.missing_media().unwrap().is_empty());
}
