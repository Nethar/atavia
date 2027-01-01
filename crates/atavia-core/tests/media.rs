//! Fotky, dokumenty, soubory a portréty na syntetických datech.

use std::path::PathBuf;

use atavia_core::edit::EventData;
use atavia_core::media::{MediaEdit, NewMedia, PortraitChange};
use atavia_core::sources::Citation;
use atavia_core::{Name, NameKind, PersonData, Sex, Store};

fn person(given: &str) -> PersonData {
    PersonData {
        sex: Some(Sex::Male),
        living: true,
        names: vec![Name {
            given: given.into(),
            surname: "Testovací".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// Dočasná složka testu se syntetickými soubory.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("atavia-media-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    fn file(&self, rel: &str, content: &[u8]) -> String {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, content).unwrap();
        p.to_string_lossy().into_owned()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn new_media(path: &str, link: bool) -> NewMedia {
    NewMedia {
        path: path.into(),
        link,
        ..Default::default()
    }
}

#[test]
fn insert_edit_assign_remove_delete_with_undo() {
    let dir = TempDir::new("basic");
    let jpg = dir.file("svatba.jpg", b"JPEGDATA");
    let pdf = dir.file("matrika.pdf", b"%PDF-1.4");
    let mut s = Store::in_memory().unwrap();
    let jan = s.create_person(&person("Jan")).unwrap();
    let petr = s.create_person(&person("Petr")).unwrap();

    let ids = s
        .add_media(Some(jan), &[new_media(&jpg, false), new_media(&pdf, true)])
        .unwrap();
    assert_eq!(
        s.history_state().undo.as_deref(),
        Some("vložení 2 souborů k osobě Jan Testovací")
    );
    let list = s.person_media(jan).unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].kind, "photo");
    assert_eq!(list[0].title, "svatba");
    assert!(list[0].embedded);
    assert_eq!(list[0].size, Some(8));
    assert_eq!(list[1].kind, "file");
    assert_eq!(list[1].file_type, "pdf");
    assert_eq!(list[1].linked_path.as_deref(), Some(pdf.as_str()));
    assert!(!list[1].missing);
    assert_eq!(s.media_content(ids[0]).unwrap().unwrap().data, b"JPEGDATA");

    s.update_media(
        ids[0],
        &MediaEdit {
            kind: "document".into(),
            title: "Svatba 1920".into(),
            year: "1920".into(),
            comment: "Kostel sv. Jakuba".into(),
        },
    )
    .unwrap();
    assert_eq!(
        s.history_state().undo.as_deref(),
        Some("úprava dokumentu „Svatba 1920“")
    );
    let m = s.media_item(ids[0]).unwrap().unwrap();
    assert_eq!((m.kind.as_str(), m.year.as_str()), ("document", "1920"));

    // přiřazení další osobě a počet osob
    s.assign_media(&[ids[0]], &[petr]).unwrap();
    assert_eq!(s.media_item(ids[0]).unwrap().unwrap().persons, 2);
    let (linked, _) = s.media_people(ids[0]).unwrap();
    assert_eq!(linked.len(), 2);
    // opakované přiřazení nic nezdvojí
    s.assign_media(&[ids[0]], &[petr]).unwrap();
    assert_eq!(s.person_media(petr).unwrap().len(), 1);

    // pořadí
    s.reorder_media(jan, &[ids[1], ids[0]]).unwrap();
    let order: Vec<_> = s.person_media(jan).unwrap().iter().map(|m| m.id).collect();
    assert_eq!(order, vec![ids[1], ids[0]]);

    // odebrání od osoby: médium zůstává
    s.unassign_media(ids[0], petr).unwrap();
    assert!(s.person_media(petr).unwrap().is_empty());
    assert_eq!(s.media_item(ids[0]).unwrap().unwrap().persons, 1);

    // smazání úplně a vrácení
    s.delete_media(&[ids[0]]).unwrap();
    assert!(s.media_item(ids[0]).unwrap().is_none());
    assert_eq!(s.person_media(jan).unwrap().len(), 1);
    s.undo().unwrap();
    let m = s.media_item(ids[0]).unwrap().unwrap();
    assert_eq!(m.title, "Svatba 1920");
    assert_eq!(s.media_content(ids[0]).unwrap().unwrap().data, b"JPEGDATA");

    // vše zpět až k prázdnému rodokmenu médií
    while s
        .history_state()
        .undo
        .is_some_and(|l| !l.starts_with("přidání osoby"))
    {
        s.undo().unwrap();
    }
    assert!(s.all_media().unwrap().is_empty());
    // a znovu až po smazání
    s.history_go(20).unwrap();
    assert_eq!(s.all_media().unwrap().len(), 1);
}

#[test]
fn portrait_from_file_photo_and_removal() {
    let dir = TempDir::new("portrait");
    let img = dir.file("hlava.png", b"PNGDATA");
    let txt = dir.file("text.txt", b"x");
    let mut s = Store::in_memory().unwrap();
    let jan = s.create_person(&person("Jan")).unwrap();

    let mut data = person("Jan");
    data.portrait = Some(PortraitChange::File {
        path: txt,
        link: false,
        shrink: false,
    });
    assert!(
        s.update_person(jan, &data).is_err(),
        "portrét musí být obrázek"
    );

    data.portrait = Some(PortraitChange::File {
        path: img.clone(),
        link: false,
        shrink: false,
    });
    s.update_person(jan, &data).unwrap();
    let portrait = s.person_ref(jan).unwrap().unwrap().portrait.unwrap();
    assert_eq!(s.media_item(portrait).unwrap().unwrap().kind, "portrait");
    assert_eq!(s.media_item(portrait).unwrap().unwrap().portraits, 1);
    // samostatný portrét se nezobrazuje mezi fotkami osoby
    assert!(s.person_media(jan).unwrap().is_empty());

    // bez změny portrétu zůstává
    data.portrait = None;
    s.update_person(jan, &data).unwrap();
    assert_eq!(s.person_ref(jan).unwrap().unwrap().portrait, Some(portrait));

    // fotka osoby jako portrét: starý samostatný portrét zmizí
    let other = dir.file("jina.png", b"PNGDATA2");
    let photo = s.add_media(Some(jan), &[new_media(&other, false)]).unwrap()[0];
    data.portrait = Some(PortraitChange::Media(photo));
    s.update_person(jan, &data).unwrap();
    assert_eq!(s.person_ref(jan).unwrap().unwrap().portrait, Some(photo));
    assert!(s.media_item(portrait).unwrap().is_none());

    // odebrání portrétu fotku nesmaže
    data.portrait = Some(PortraitChange::Remove);
    s.update_person(jan, &data).unwrap();
    assert_eq!(s.person_ref(jan).unwrap().unwrap().portrait, None);
    assert!(s.media_item(photo).unwrap().is_some());

    // Zpět vrátí fotku jako portrét, další Zpět původní portrét
    s.undo().unwrap();
    assert_eq!(s.person_ref(jan).unwrap().unwrap().portrait, Some(photo));
    s.undo().unwrap();
    assert_eq!(s.person_ref(jan).unwrap().unwrap().portrait, Some(portrait));
    assert_eq!(s.media_content(portrait).unwrap().unwrap().data, b"PNGDATA");
}

/// Portrét z karty osoby (nabídka v záhlaví) jako samostatný krok, který jde vrátit.
#[test]
fn set_portrait_from_card_is_one_undoable_step() {
    let dir = TempDir::new("set-portrait");
    let img = dir.file("hlava.png", b"PNGDATA");
    let mut s = Store::in_memory().unwrap();
    let jan = s.create_person(&person("Jan")).unwrap();
    s.set_portrait(
        jan,
        &PortraitChange::File {
            path: img,
            link: false,
            shrink: false,
        },
    )
    .unwrap();
    let portrait = s.person_ref(jan).unwrap().unwrap().portrait;
    assert!(portrait.is_some());
    s.set_portrait(jan, &PortraitChange::Remove).unwrap();
    assert_eq!(s.person_ref(jan).unwrap().unwrap().portrait, None);
    s.undo().unwrap();
    assert_eq!(s.person_ref(jan).unwrap().unwrap().portrait, portrait);
}

/// Výřez z fotky: uloží se jako samostatný portrét, původní fotka zůstane beze změny.
#[test]
fn portrait_from_crop_is_stored_and_replaces_old_one() {
    let dir = TempDir::new("crop");
    let img = dir.file("rodina.png", b"PNGDATA");
    let mut s = Store::in_memory().unwrap();
    let jan = s.create_person(&person("Jan")).unwrap();
    let photo = s.add_media(Some(jan), &[new_media(&img, false)]).unwrap()[0];
    let crop = |data: &str| PortraitChange::Image {
        data: data.into(),
        title: "rodina".into(),
    };

    // FF D8 FF E0
    s.set_portrait(jan, &crop("/9j/4A==")).unwrap();
    let first = s.person_ref(jan).unwrap().unwrap().portrait.unwrap();
    let item = s.media_item(first).unwrap().unwrap();
    assert_eq!(
        (
            item.kind.as_str(),
            item.file_type.as_str(),
            item.title.as_str()
        ),
        ("portrait", "jpg", "rodina")
    );
    assert!(item.embedded);
    assert_eq!(
        s.media_content(first).unwrap().unwrap().data,
        [0xFF, 0xD8, 0xFF, 0xE0]
    );
    assert_eq!(s.media_content(photo).unwrap().unwrap().data, b"PNGDATA");
    assert_eq!(s.person_media(jan).unwrap().len(), 1);

    // nový výřez starý nahradí, Zpět ho vrátí
    s.set_portrait(jan, &crop("iVBORw==")).unwrap();
    let second = s.person_ref(jan).unwrap().unwrap().portrait.unwrap();
    assert_eq!(s.media_item(second).unwrap().unwrap().file_type, "png");
    assert!(s.media_item(first).unwrap().is_none());
    s.undo().unwrap();
    assert_eq!(s.person_ref(jan).unwrap().unwrap().portrait, Some(first));

    // jiná data než obrázek
    assert!(s.set_portrait(jan, &crop("aGVsbG8=")).is_err());
    assert!(s.set_portrait(jan, &crop("")).is_err());
}

#[test]
fn relink_missing_files_and_bulk_replace() {
    let dir = TempDir::new("relink");
    let old_root = dir.0.join("stara").to_string_lossy().into_owned();
    let a = dir.file("stara/fotky/a.jpg", b"A");
    let b = dir.file("stara/fotky/b.jpg", b"B");
    let c = dir.file("stara/jinde/c.jpg", b"C");
    let mut s = Store::in_memory().unwrap();
    let jan = s.create_person(&person("Jan")).unwrap();
    let ids = s
        .add_media(
            Some(jan),
            &[
                new_media(&a, true),
                new_media(&b, true),
                new_media(&c, true),
            ],
        )
        .unwrap();

    // složka se přesune: všechny soubory chybí
    let new_root = dir.0.join("nova").to_string_lossy().into_owned();
    std::fs::rename(&old_root, &new_root).unwrap();
    assert!(s.all_media().unwrap().iter().all(|m| m.missing));

    // uživatel najde jeden soubor, program navrhne opravit i ostatní
    let new_a = a.replace(&old_root, &new_root);
    s.relink_media(ids[0], &new_a).unwrap();
    assert!(!s.media_item(ids[0]).unwrap().unwrap().missing);
    let fix = s.suggest_path_fix(&a, &new_a).unwrap().unwrap();
    assert_eq!(fix.found, 2);
    assert_eq!(s.replace_media_paths(&fix.from, &fix.to).unwrap(), 2);
    assert!(s.all_media().unwrap().iter().all(|m| !m.missing));
    assert_eq!(
        s.history_state().undo.as_deref(),
        Some("záměna cest u 2 souborů")
    );
    s.undo().unwrap();
    assert_eq!(
        s.all_media().unwrap().iter().filter(|m| m.missing).count(),
        2
    );
    s.redo().unwrap();

    // odkazovaný soubor uložený do rodokmenu už disk nepotřebuje
    assert_eq!(s.embed_media(&[ids[1]]).unwrap(), 1);
    std::fs::remove_dir_all(&new_root).unwrap();
    let m = s.media_item(ids[1]).unwrap().unwrap();
    assert!(m.embedded && !m.missing && m.linked_path.is_none());
    assert_eq!(s.media_content(ids[1]).unwrap().unwrap().data, b"B");
    assert!(s.media_item(ids[2]).unwrap().unwrap().missing);
}

#[test]
fn file_media_survives_reopen() {
    let dir = TempDir::new("reopen");
    let img = dir.file("a.gif", b"GIF89a");
    let db = dir.0.join("strom.atavia");
    {
        let mut s = Store::open(&db).unwrap();
        let jan = s.create_person(&person("Jan")).unwrap();
        s.add_media(Some(jan), &[new_media(&img, false)]).unwrap();
    }
    let s = Store::open(&db).unwrap();
    let all = s.all_media().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].file_type, "gif");
    assert_eq!(s.media_content(all[0].id).unwrap().unwrap().data, b"GIF89a");
}

#[test]
fn errors_are_reported() {
    let mut s = Store::in_memory().unwrap();
    let jan = s.create_person(&person("Jan")).unwrap();
    assert!(
        s.add_media(Some(jan), &[new_media("/neexistuje/x.jpg", false)])
            .is_err()
    );
    assert!(
        s.add_media(Some(jan), &[new_media("/neexistuje/x.jpg", true)])
            .is_err()
    );
    assert!(s.all_media().unwrap().is_empty());
    assert!(s.history_state().undo.unwrap().starts_with("přidání osoby"));
}

/// Stejný obsah se pozná i pod jiným názvem: použije se dosavadní médium i s popisem.
#[test]
fn same_file_is_not_stored_twice() {
    let dir = TempDir::new("same");
    let a = dir.file("svatba.jpg", b"JPEG svatba");
    let b = dir.file("kopie/IMG_1.jpeg", b"JPEG svatba");
    let other = dir.file("jina.jpg", b"JPEG jina!!");
    let mut s = Store::in_memory().unwrap();
    let jan = s.create_person(&person("Jan")).unwrap();
    let petr = s.create_person(&person("Petr")).unwrap();
    let id = s.add_media(Some(jan), &[new_media(&a, false)]).unwrap()[0];

    let check = s
        .check_files(&[b.clone(), other.clone()], false, Some(petr))
        .unwrap();
    let same = check[0].same.as_ref().unwrap();
    assert_eq!((same.item.id, same.persons[0].id), (id, jan));
    assert!(check[1].same.is_none(), "stejná velikost, jiný obsah");

    assert_eq!(
        s.add_media(Some(petr), &[new_media(&b, false)]).unwrap(),
        vec![id]
    );
    assert_eq!(s.person_media(petr).unwrap()[0].title, "svatba");
    assert_eq!(s.all_media().unwrap().len(), 1);
    // u jedné osoby odebraná, u druhé zůstane
    s.unassign_media(id, petr).unwrap();
    assert_eq!(s.person_media(jan).unwrap().len(), 1);
    // podruhé k téže osobě: nic se nezmění a nevznikne krok historie
    let step = s.history_state().undo;
    s.add_media(Some(jan), &[new_media(&b, false)]).unwrap();
    assert_eq!(s.person_media(jan).unwrap().len(), 1);
    assert_eq!(s.history_state().undo, step);

    // dva stejné soubory v jednom výběru
    let c = dir.file("jina kopie.jpg", b"JPEG jina!!");
    let check = s
        .check_files(&[other.clone(), c.clone()], false, None)
        .unwrap();
    assert_eq!((check[0].repeats, check[1].repeats), (None, Some(0)));
    s.add_media(None, &[new_media(&other, false), new_media(&c, false)])
        .unwrap();
    assert_eq!(s.all_media().unwrap().len(), 2);
}

/// Odkaz: tatáž cesta nebo stejný obsah. Uložení do rodokmenu odkaz nenahradí.
#[test]
fn same_linked_file() {
    let dir = TempDir::new("same-link");
    let a = dir.file("a.pdf", b"%PDF a");
    let mut s = Store::in_memory().unwrap();
    let linked = s.add_media(None, &[new_media(&a, true)]).unwrap()[0];
    assert_eq!(
        s.add_media(None, &[new_media(&a, true)]).unwrap(),
        vec![linked]
    );
    // stejný obsah odkazovaný z jiné cesty
    let copy = dir.file("kopie.pdf", b"%PDF a");
    assert_eq!(
        s.add_media(None, &[new_media(&copy, true)]).unwrap(),
        vec![linked]
    );
    let stored = s.add_media(None, &[new_media(&a, false)]).unwrap()[0];
    assert_ne!(stored, linked);
    let b = dir.file("b.pdf", b"%PDF a");
    assert_eq!(
        s.add_media(None, &[new_media(&b, true)]).unwrap(),
        vec![stored]
    );
}

#[test]
fn persons_of_all_media_for_gallery() {
    let dir = TempDir::new("gallery");
    let mut s = Store::in_memory().unwrap();
    let scan = s.add_citation_image("Zápis", "png", b"zapis").unwrap();
    let event = |kind: &str, date: &str| EventData {
        kind: kind.into(),
        date: date.into(),
        place: "Litomyšl".into(),
        citations: Some(vec![Citation {
            images: vec![scan],
            ..Default::default()
        }]),
        ..Default::default()
    };
    let mut data = person("Jan");
    data.events = vec![event("birth", "3. 4. 1885"), event("baptism", "1886")];
    let jan = s.create_person(&data).unwrap();
    let petr = s.create_person(&person("Petr")).unwrap();
    let photo = s
        .add_media(
            Some(petr),
            &[new_media(&dir.file("spolu.png", b"spolu"), false)],
        )
        .unwrap()[0];
    s.assign_media(&[photo, scan], &[jan]).unwrap();
    s.set_portrait(petr, &PortraitChange::Media(photo)).unwrap();
    s.add_media(None, &[new_media(&dir.file("nic.png", b"nic"), false)])
        .unwrap();

    let all = s.media_persons().unwrap();
    assert_eq!(all.len(), 2, "soubor u nikoho v seznamu není");
    let of = |id| all.iter().find(|m| m.id == id).unwrap();
    assert_eq!(of(scan).persons, [jan]);
    assert_eq!(of(scan).event_year, Some(1885));
    let events = of(scan).events.iter();
    assert_eq!(
        events
            .map(|e| (e.kind.as_str(), e.year, e.place.as_str()))
            .collect::<Vec<_>>(),
        [
            ("birth", Some(1885), "Litomyšl"),
            ("baptism", Some(1886), "Litomyšl")
        ]
    );
    assert!(of(photo).events.is_empty());
    assert_eq!(of(photo).persons, [petr, jan]);
    assert_eq!(of(photo).event_year, None);
}
