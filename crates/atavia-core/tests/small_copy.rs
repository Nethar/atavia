//! Zmenšená kopie rodokmenu. Jen vymyšlená data.

use std::path::{Path, PathBuf};

use atavia_core::media::NewMedia;
use atavia_core::media::small_copy::{self, CopyGroup, CopyStep};
use atavia_core::progress::Progress;
use atavia_core::sources::{Citation, SourceData};
use atavia_core::{EventData, PersonData, Store, StoreError};

/// Zrnité JPG, aby něco vážilo.
fn jpeg(width: u16, height: u16) -> Vec<u8> {
    let mut noise = 1u32;
    let pixels: Vec<u8> = (0..u32::from(width) * u32::from(height) * 3)
        .map(|i| {
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            (i / 3 % u32::from(width) / 20) as u8 + (noise % 20) as u8
        })
        .collect();
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 95)
        .encode(&pixels, width, height, jpeg_encoder::ColorType::Rgb)
        .unwrap();
    out
}

fn longest(data: &[u8]) -> usize {
    let size = imagesize::blob_size(data).unwrap();
    size.width.max(size.height)
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("atavia-smallcopy-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Osoba s fotkou, dokumentem PDF a snímkem u zápisu o narození.
fn tree(dir: &Path) -> (Store, [i64; 3]) {
    let mut store = Store::in_memory().unwrap();
    let page = store
        .add_citation_image("Strana 12", "jpg", &jpeg(3200, 2400))
        .unwrap();
    let source = store
        .create_source(&SourceData {
            title: "Matrika N Zhoř".into(),
            ..Default::default()
        })
        .unwrap();
    let person = store
        .create_person(&PersonData {
            events: vec![EventData {
                kind: "birth".into(),
                date: "3.2.1860".into(),
                citations: Some(vec![Citation {
                    source,
                    images: vec![page],
                    ..Default::default()
                }]),
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap();
    let mut add = |name: &str, data: &[u8]| {
        let path = dir.join(name);
        std::fs::write(&path, data).unwrap();
        let file = NewMedia {
            path: path.to_string_lossy().into_owned(),
            ..Default::default()
        };
        store.add_media(Some(person), &[file]).unwrap()[0]
    };
    let photo = add("fotka.jpg", &jpeg(3000, 2000));
    let file = add("list.pdf", &[b'x'; 300_000]);
    (store, [photo, page, file])
}

fn save(
    store: &Store,
    target: &Path,
    leave_out: &[CopyGroup],
    progress: &Progress<CopyStep>,
) -> Result<(), StoreError> {
    let password = store.password().map(str::to_string);
    small_copy::save(
        target,
        password.as_deref(),
        leave_out,
        "2026-12-28",
        progress,
        |tmp| store.export_whole(tmp),
    )
}

#[test]
fn copy_is_smaller_and_original_stays() {
    let dir = temp("whole");
    let (store, ids) = tree(&dir);
    let before = store.stored_media(&ids).unwrap();
    let target = dir.join("kopie.atavia");
    save(&store, &target, &[], &Progress::none()).unwrap();

    let copy = Store::open(&target).unwrap();
    let small = copy.stored_media(&ids).unwrap();
    assert_eq!(longest(&small[0]), 1600);
    assert_eq!(longest(&small[1]), 2560);
    assert_eq!(small[2], before[2]);
    assert_eq!(copy.small_copy_date().unwrap().unwrap(), "2026-12-28");
    assert_eq!(store.stored_media(&ids).unwrap(), before);
    assert_eq!(store.small_copy_date().unwrap(), None);

    // odhad odpovídá skutečné velikosti kopie
    let plan = store.small_copy_plan().unwrap();
    let sizes = small_copy::sizes(&plan, |ids| store.stored_media(ids)).unwrap();
    assert_eq!(sizes.iter().map(|s| s.count).collect::<Vec<_>>(), [1, 1, 1]);
    let guess = plan.data + sizes.iter().map(|s| s.after).sum::<u64>();
    let real = std::fs::metadata(&target).unwrap().len();
    assert!(guess.abs_diff(real) < real / 10, "{guess} × {real}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn left_out_files_keep_their_record() {
    let dir = temp("out");
    let (mut store, [photo, page, file]) = tree(&dir);
    store.set_password(None, Some("tajné")).unwrap();
    let target = dir.join("kopie.atavia");
    let all = [CopyGroup::Photo, CopyGroup::Source, CopyGroup::File];
    save(&store, &target, &all, &Progress::none()).unwrap();

    assert!(Store::open(&target).is_err(), "kopie má mít heslo");
    let copy = Store::open_with_password(&target, Some("tajné")).unwrap();
    let item = |id| copy.media_item(id).unwrap().unwrap();
    assert!(item(page).missing && item(file).missing);
    assert_eq!(
        (item(page).title.as_str(), item(page).citations),
        ("Strana 12", 1)
    );
    // fotky se nevynechávají
    assert!(!item(photo).missing);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn cancelled_copy_leaves_nothing() {
    let dir = temp("cancel");
    let (store, _) = tree(&dir);
    let target = dir.join("kopie.atavia");
    std::fs::write(&target, "starší kopie").unwrap();
    let go_on = |step: CopyStep, _: f64| step == CopyStep::Copy;
    let progress = Progress::new(&CopyStep::ALL, &go_on);
    assert!(save(&store, &target, &[], &progress).is_err());
    assert_eq!(std::fs::read(&target).unwrap(), "starší kopie".as_bytes());
    let tmp = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|f| f.file_name().to_string_lossy().ends_with(".tmp"));
    assert_eq!(tmp.count(), 0);
    std::fs::remove_dir_all(dir).ok();
}
