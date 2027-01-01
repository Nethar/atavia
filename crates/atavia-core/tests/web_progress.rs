//! Postup ukládání webu se snímky pramenů. Data jsou syntetická.

use std::cell::RefCell;

use atavia_core::edit::EventData;
use atavia_core::sources::{Citation, SourceData};
use atavia_core::web::site::{Progress, Step, generate_with};
use atavia_core::web::{SiteOptions, generate};
use atavia_core::{Name, NameKind, PersonData, Store};

/// Skvrnitý obrázek, `seed` mění obsah.
fn jpg(w: u16, h: u16, seed: u32) -> Vec<u8> {
    let mut x = seed * 7919 + 1;
    let pixels: Vec<u8> = (0..usize::from(w) * usize::from(h))
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            128 + (x % 32) as u8
        })
        .collect();
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 85)
        .encode(&pixels, w, h, jpeg_encoder::ColorType::Luma)
        .unwrap();
    out
}

/// Osoby, každá s křtem a vlastním snímkem matriky.
fn tree(people: u32, w: u16, h: u16) -> Store {
    let mut s = Store::in_memory().unwrap();
    let source = s
        .create_source(&SourceData {
            title: "Matrika narozených Tábor".into(),
            ..Default::default()
        })
        .unwrap();
    for n in 0..people {
        let image = s
            .add_citation_image(&format!("Strana {n}"), "jpg", &jpg(w, h, n))
            .unwrap();
        s.create_person(&PersonData {
            names: vec![Name {
                given: format!("Jan {n}"),
                surname: "Zkušební".into(),
                kind: NameKind::Primary,
                ..Default::default()
            }],
            events: vec![EventData {
                kind: "baptism".into(),
                date: "1 JAN 1800".into(),
                citations: Some(vec![Citation {
                    source,
                    page: format!("fol. {n}"),
                    images: vec![image],
                    ..Default::default()
                }]),
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap();
    }
    s
}

fn with_scans() -> SiteOptions {
    SiteOptions {
        source_scans: true,
        ..Default::default()
    }
}

#[test]
fn scans_move_the_progress_and_can_be_cancelled() {
    let s = tree(24, 60, 40);
    let steps = [Step::Media, Step::Pages, Step::Write];
    let seen = RefCell::new(Vec::new());
    let report = |step: Step, part: f64| {
        seen.borrow_mut().push((step, part));
        true
    };
    let site = generate_with(&s, &with_scans(), &Progress::new(&steps, &report)).unwrap();
    let scans = |f: &[atavia_core::web::site::SiteFile]| {
        f.iter().filter(|f| f.path.contains("zapis-")).count()
    };
    assert_eq!(scans(&site.files), 24);
    assert_eq!(scans(&generate(&s, &with_scans()).unwrap().files), 24);
    // příprava snímků ukazatelem hýbe
    let seen = seen.into_inner();
    let mut parts: Vec<f64> = seen
        .iter()
        .filter(|(step, _)| *step == Step::Media)
        .map(|(_, part)| *part)
        .collect();
    assert!(parts.is_sorted());
    parts.dedup();
    assert!(parts.len() > 4, "{parts:?}");

    // a jde při ní přestat
    let stop = |_: Step, part: f64| part == 0.0;
    assert!(generate_with(&s, &with_scans(), &Progress::new(&steps, &stop)).is_err());
}

#[test]
fn site_without_images_starts_from_zero() {
    let s = tree(24, 60, 40);
    let steps = [Step::Media, Step::Pages, Step::Write];
    let first = RefCell::new(None);
    let report = |step: Step, part: f64| {
        if step == Step::Pages {
            first.borrow_mut().get_or_insert(part);
        }
        true
    };
    let options = SiteOptions::default();
    generate_with(&s, &options, &Progress::new(&steps, &report)).unwrap();
    // krok bez fotek ukazatel neposune
    assert!(first.into_inner().unwrap() < 0.3);
}
