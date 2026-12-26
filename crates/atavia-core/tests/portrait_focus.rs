//! Kam míří výřez portrétu: uložení nalezeného středu, přednost označeného obličeje,
//! neplatnost po změně fotky a web (syntetická data).

use atavia_core::media::PortraitChange;
use atavia_core::media::faces::FaceRect;
use atavia_core::media::focus::FoundFocus;
use atavia_core::web::{SiteOptions, generate};
use atavia_core::{Name, NameKind, PersonData, Sex, Store};

fn store() -> (Store, i64) {
    let mut s = Store::in_memory().unwrap();
    let p = s
        .create_person(&PersonData {
            sex: Some(Sex::Female),
            living: false,
            names: vec![Name {
                given: "Anna".into(),
                surname: "Portrétová".into(),
                kind: NameKind::Primary,
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap();
    (s, p)
}

/// Portrét z base64 začínající hlavičkou JPG.
fn portrait(s: &mut Store, person: i64, data: &str) {
    s.set_portrait(
        person,
        &PortraitChange::Image {
            data: data.into(),
            title: String::new(),
        },
    )
    .unwrap();
}

/// Uloží výsledek hledání pro jedinou čekající fotku.
fn found(s: &Store, ratio: f64, center: Option<(f64, f64)>) {
    let mut pending = s.portrait_focuses().unwrap().pending;
    assert_eq!(pending.len(), 1);
    let p = pending.remove(0);
    s.save_portrait_focuses(&[FoundFocus {
        media: p.media,
        stamp: p.stamp,
        ratio,
        center,
    }])
    .unwrap();
}

#[test]
fn focus_is_searched_once_and_outside_history() {
    let (mut s, p) = store();
    assert_eq!(s.portrait_focuses().unwrap(), Default::default());
    portrait(&mut s, p, "/9j/AAAA");
    let (undo, changes) = (s.history_state().undo, s.change_count());
    found(&s, 0.5, Some((0.4, 0.2)));
    let f = s.portrait_focuses().unwrap();
    assert!(f.pending.is_empty());
    assert_eq!(
        (f.done[0].person, f.done[0].x, f.done[0].y, f.done[0].ratio),
        (p, 0.4, 0.2, 0.5)
    );
    // není to úprava rodokmenu
    assert_eq!(s.history_state().undo, undo);
    assert_eq!(s.change_count(), changes);

    // číslo fotky se po Zpět znovu nepoužije, takže starý střed novou fotku nepotká
    let old = f.done[0].media;
    s.undo().unwrap();
    portrait(&mut s, p, "/9j/AAAAAAAA");
    let f = s.portrait_focuses().unwrap();
    assert!(f.done.is_empty());
    let new = f.pending[0].media;
    assert_ne!(new, old);
    // opožděný výsledek pro původní fotku, nebo pro dřívější obsah téže fotky, se zahodí
    for media in [old, new] {
        s.save_portrait_focuses(&[FoundFocus {
            media,
            stamp: "3".into(),
            ratio: 1.0,
            center: None,
        }])
        .unwrap();
        assert!(s.portrait_focuses().unwrap().done.is_empty());
    }
}

#[test]
fn without_face_tall_photo_aims_at_upper_third() {
    for (ratio, y) in [(0.75, 1.0 / 3.0), (1.5, 0.5)] {
        let (mut s, p) = store();
        portrait(&mut s, p, "/9j/AAAA");
        found(&s, ratio, None);
        let f = s.portrait_focuses().unwrap().done[0];
        assert_eq!((f.x, f.y), (0.5, y));
    }
}

#[test]
fn tagged_face_wins() {
    let (mut s, p) = store();
    portrait(&mut s, p, "/9j/AAAA");
    found(&s, 2.0, Some((0.2, 0.2)));
    let media = s.portrait_focuses().unwrap().done[0].media;
    let rect = FaceRect {
        x: 0.75,
        y: 0.25,
        w: 0.125,
        h: 0.5,
    };
    s.set_media_face(media, p, Some(rect)).unwrap();
    let f = s.portrait_focuses().unwrap().done[0];
    assert_eq!((f.x, f.y), (0.8125, 0.5));
}

#[test]
fn website_uses_focus() {
    let (mut s, p) = store();
    portrait(&mut s, p, "/9j/AAAA");
    let page = |s: &Store| {
        let files = generate(s, &SiteOptions::default()).unwrap();
        files
            .files
            .iter()
            .filter(|f| f.path.ends_with(".html") || f.path.ends_with(".js"))
            .map(|f| String::from_utf8_lossy(&f.data).into_owned())
            .collect::<String>()
    };
    assert!(!page(&s).contains("object-position:"));
    found(&s, 0.5, Some((0.5, 0.25)));
    let text = page(&s);
    assert!(text.contains(r#"style="object-position:50.0% 0.0%""#));
    assert!(text.contains(",[0.500,0.250,0.500],["));
}

/// Tabulka je jen navíc: soubor bez ní se otevře a verze formátu zůstane stejná.
#[test]
fn file_without_focus_table_opens() {
    let dir = std::env::temp_dir().join(format!("atavia-focus-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("starsi.atavia");
    let (mut s, p) = store();
    portrait(&mut s, p, "/9j/AAAA");
    s.save_as(&path).unwrap();
    drop(s);
    let version = |c: &rusqlite::Connection| -> i64 {
        c.pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap()
    };
    let before = {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.execute_batch("DROP TABLE media_focus").unwrap();
        version(&c)
    };
    let s = Store::open(&path).unwrap();
    found(&s, 0.8, None);
    drop(s);
    assert_eq!(
        Store::open(&path)
            .unwrap()
            .portrait_focuses()
            .unwrap()
            .done
            .len(),
        1
    );
    assert_eq!(version(&rusqlite::Connection::open(&path).unwrap()), before);
    let _ = std::fs::remove_dir_all(dir);
}
