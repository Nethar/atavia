//! „Nechat jen výřez“ u zápisů z pramenů. Data jsou syntetická.

use atavia_core::edit::EventData;
use atavia_core::media::crop_only::{CropOrder, CropWay, ImageRole};
use atavia_core::sources::{Citation, ImageFrame, SourceData};
use atavia_core::{Name, NameKind, PersonData, Sex, Store};

/// Šedý obrázek: vlevo tmavý, vpravo světlý, `seed` mění obsah.
fn jpg(w: u16, h: u16, seed: u8) -> Vec<u8> {
    let pixels: Vec<u8> = (0..usize::from(w) * usize::from(h))
        .map(|i| {
            if i % usize::from(w) < usize::from(w) / 2 {
                seed
            } else {
                200 + seed
            }
        })
        .collect();
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 90)
        .encode(&pixels, w, h, jpeg_encoder::ColorType::Luma)
        .unwrap();
    out
}

struct Tree {
    s: Store,
    source: i64,
    next: u8,
}

impl Tree {
    fn new() -> Self {
        let mut s = Store::in_memory().unwrap();
        let source = s
            .create_source(&SourceData {
                title: "Matrika narozených Tábor".into(),
                ..Default::default()
            })
            .unwrap();
        Self { s, source, next: 0 }
    }

    fn image(&mut self, title: &str, w: u16, h: u16) -> i64 {
        self.next += 1;
        let data = jpg(w, h, self.next);
        self.s.add_citation_image(title, "jpg", &data).unwrap()
    }

    /// Osoba s křtem a zápisem.
    fn person(&mut self, given: &str, images: &[i64], frames: &[ImageFrame], locked: bool) -> i64 {
        self.s
            .create_person(&PersonData {
                sex: Some(Sex::Male),
                locked,
                names: vec![Name {
                    given: given.into(),
                    surname: "Zkušební".into(),
                    kind: NameKind::Primary,
                    ..Default::default()
                }],
                events: vec![EventData {
                    kind: "baptism".into(),
                    citations: Some(vec![Citation {
                        source: self.source,
                        page: "fol. 5".into(),
                        note: "Přepis".into(),
                        images: images.to_vec(),
                        frames: frames.to_vec(),
                        ..Default::default()
                    }]),
                    ..Default::default()
                }],
                ..Default::default()
            })
            .unwrap()
    }

    fn citation(&self, person: i64) -> Citation {
        self.s.person_card(person).unwrap().unwrap().events[0].citations[0].clone()
    }

    fn exists(&self, media: i64) -> bool {
        self.s.media_item(media).unwrap().is_some()
    }
}

fn frame(media: i64) -> ImageFrame {
    ImageFrame {
        media,
        left: 250_000,
        top: 100_000,
        width: 500_000,
        height: 100_000,
    }
}

#[test]
fn page_goes_and_crop_stays() {
    let mut t = Tree::new();
    let page = t.image("Strana", 600, 400);
    let crops: Vec<i64> = (0..2).map(|_| t.image("Výřez", 300, 60)).collect();
    let a = t.person("Jan", &[page, crops[0]], &[frame(page)], false);
    let b = t.person("Petr", &[crops[1], page], &[], false);
    let plan = t.s.crop_plan().unwrap();
    assert_eq!(plan.records.len(), 2);
    let first = &plan.records[0];
    assert_eq!(first.way, CropWay::Keep);
    assert_eq!(first.uses[0].name, "Jan Zkušební");
    assert_eq!(
        first.images.iter().map(|i| i.role).collect::<Vec<_>>(),
        [ImageRole::Page, ImageRole::Crop]
    );
    assert_eq!(first.images[0].elsewhere[0].name, "Petr Zkušební");

    let order = |i: usize| CropOrder {
        record: plan.records[i].record,
        remove: vec![page],
        cut: vec![],
    };
    assert_eq!(t.s.keep_crops(&[order(0)]).unwrap(), 1);
    // stranu má ještě Petr
    assert!(t.exists(page));
    let left = t.citation(a);
    assert_eq!((left.images, left.frames.len()), (vec![crops[0]], 0));
    assert_eq!(left.note, "Přepis");
    assert_eq!(t.citation(b).images, [crops[1], page]);

    assert_eq!(t.s.keep_crops(&[order(1)]).unwrap(), 1);
    assert!(!t.exists(page));
    assert_eq!(t.citation(b).images, [crops[1]]);
    assert!(t.s.crop_plan().unwrap().records.is_empty());
    // podruhé už není co dělat a do historie nic nepřibude
    let changes = t.s.change_count();
    assert_eq!(t.s.keep_crops(&[order(0), order(1)]).unwrap(), 0);
    assert_eq!(t.s.change_count(), changes);

    t.s.undo().unwrap();
    assert!(t.exists(page));
    t.s.undo().unwrap();
    assert_eq!(t.citation(a).images, [page, crops[0]]);
    assert_eq!(t.citation(a).frames, [frame(page)]);
}

#[test]
fn crop_is_cut_by_the_frame() {
    let mut t = Tree::new();
    let page = t.image("Tábor, fol. 5, celá strana", 600, 400);
    let p = t.person("Jan", &[page], &[frame(page)], false);
    let plan = t.s.crop_plan().unwrap();
    assert_eq!(plan.records[0].way, CropWay::Cut);
    let order = CropOrder {
        record: plan.records[0].record,
        remove: vec![],
        cut: vec![page],
    };
    assert_eq!(t.s.keep_crops(&[order]).unwrap(), 1);
    assert!(!t.exists(page));
    let c = t.citation(p);
    assert!(c.frames.is_empty());
    let new = c.images[0];
    assert_ne!(new, page);
    assert_eq!(
        t.s.media_item(new).unwrap().unwrap().title,
        "Tábor, fol. 5, výřez"
    );
    let data = &t.s.stored_media(&[new]).unwrap()[0];
    let size = imagesize::blob_size(data).unwrap();
    assert_eq!((size.width, size.height), (300, 40));
    // levá půlka výřezu je tmavá, pravá světlá
    let image = image::load_from_memory(data).unwrap().into_luma8();
    assert!(image.get_pixel(20, 20)[0] < 30 && image.get_pixel(280, 20)[0] > 180);
    t.s.undo().unwrap();
    assert_eq!(t.citation(p).images, [page]);
    assert_eq!(t.citation(p).frames, [frame(page)]);
}

#[test]
fn one_page_cut_for_two_records() {
    let mut t = Tree::new();
    let page = t.image("Strana", 600, 400);
    let a = t.person("Jan", &[page], &[frame(page)], false);
    let mut other = frame(page);
    other.top = 700_000;
    let b = t.person("Petr", &[page], &[other], false);
    let orders: Vec<CropOrder> =
        t.s.crop_plan()
            .unwrap()
            .records
            .iter()
            .map(|r| CropOrder {
                record: r.record,
                remove: vec![],
                cut: vec![page],
            })
            .collect();
    assert_eq!(t.s.keep_crops(&orders).unwrap(), 2);
    assert!(!t.exists(page));
    assert_ne!(t.citation(a).images, t.citation(b).images);
}

#[test]
fn doubt_page_only_and_locked_are_left_alone() {
    let mut t = Tree::new();
    let (one, two) = (t.image("A", 600, 400), t.image("B", 600, 400));
    let single = t.image("C", 600, 400);
    let (page, crop) = (t.image("D", 600, 400), t.image("E", 300, 60));
    let unsure = t.person("Jan", &[one, two], &[], false);
    t.person("Petr", &[single], &[], false);
    t.person("Josef", &[page, crop], &[], true);
    let plan = t.s.crop_plan().unwrap();
    assert_eq!(plan.records.len(), 1);
    assert_eq!(plan.records[0].way, CropWay::Unsure);
    assert_eq!(plan.pages_only.len(), 1);
    assert_eq!(plan.locked, 1);
    let record = plan.records[0].record;
    // zápis nikdy nepřijde o všechny snímky
    let order = |remove: Vec<i64>| CropOrder {
        record,
        remove,
        cut: vec![],
    };
    assert_eq!(t.s.keep_crops(&[order(vec![one, two])]).unwrap(), 0);
    assert_eq!(t.s.keep_crops(&[order(vec![one])]).unwrap(), 1);
    assert_eq!(t.citation(unsure).images, [two]);
}

#[test]
fn page_with_a_person_stays_in_the_tree() {
    let mut t = Tree::new();
    let (page, crop) = (t.image("Strana", 600, 400), t.image("Výřez", 300, 60));
    let p = t.person("Jan", &[page, crop], &[], false);
    t.s.assign_media(&[page], &[p]).unwrap();
    let plan = t.s.crop_plan().unwrap();
    assert_eq!(plan.records[0].images[0].elsewhere.len(), 1);
    let order = CropOrder {
        record: plan.records[0].record,
        remove: vec![page],
        cut: vec![],
    };
    t.s.keep_crops(&[order]).unwrap();
    assert!(t.exists(page));
    assert_eq!(t.citation(p).images, [crop]);
}

#[test]
fn draft_of_one_record() {
    let mut t = Tree::new();
    let (page, crop) = (t.image("Strana", 600, 400), t.image("Výřez", 300, 60));
    assert!(t.s.crop_possible(&[page, crop], &[]).unwrap());
    assert!(!t.s.crop_possible(&[page], &[]).unwrap());
    let kept = t.s.crop_draft(&[page, crop], &[frame(page)]).unwrap();
    assert_eq!((kept.images, kept.frames.len()), (vec![crop], 0));
    // bez uložení zápisu se nic nesmaže
    assert!(t.exists(page));
    let cut = t.s.crop_draft(&[page], &[frame(page)]).unwrap();
    assert_eq!((cut.images.len(), cut.frames.len()), (1, 0));
    assert_ne!(cut.images[0], page);
    assert!(t.exists(cut.images[0]));
}
