//! Ukládání výřezů jako JPG a zmenšení už vložených obrázků. Jen vymyšlená data.

use atavia_core::media::shrink::{
    FIT_SIDE, ShrinkGroup, file_saving, fit_photo, recompress, to_jpeg, to_jpegs,
};
use atavia_core::media::{NewMedia, PortraitChange};
use atavia_core::safety::Backups;
use atavia_core::sources::{Citation, ImageFrame, SourceData};
use atavia_core::{EventData, PersonData};
use atavia_core::{Store, StoreError};

/// Zrnitá „stránka matriky“: v PNG velká, v JPG malá.
fn pixels(width: u32, height: u32, seed: u32) -> Vec<u8> {
    let mut noise = seed.wrapping_mul(2_654_435_761) | 1;
    (0..width * height)
        .flat_map(|i| {
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            let (x, y) = (i % width, i / width);
            let base = 190 + (x * 30 / width) as u8 + (y * 20 / height) as u8;
            let grain = (noise % 9) as u8;
            [base + grain, base - 10 + grain, base - 40 + grain]
        })
        .collect()
}

fn png(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(color);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(data).unwrap();
    writer.finish().unwrap();
    out
}

fn page(seed: u32) -> Vec<u8> {
    png(400, 300, png::ColorType::Rgb, &pixels(400, 300, seed))
}

fn bmp(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    image::codecs::bmp::BmpEncoder::new(&mut out)
        .encode(rgb, width, height, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

fn is_jpeg(data: &[u8]) -> bool {
    data.starts_with(&[0xFF, 0xD8, 0xFF])
}

/// Rodokmen s osobou, u jejíhož narození je zápis se snímkem a rámečkem.
fn cited(store: &mut Store, image: i64) -> i64 {
    let source = store
        .create_source(&SourceData {
            title: "Matrika N Zhoř".into(),
            ..Default::default()
        })
        .unwrap();
    store
        .create_person(&PersonData {
            events: vec![EventData {
                kind: "birth".into(),
                date: "3.2.1860".into(),
                citations: Some(vec![Citation {
                    source,
                    images: vec![image],
                    frames: vec![frame(image)],
                    ..Default::default()
                }]),
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap()
}

fn frame(media: i64) -> ImageFrame {
    ImageFrame {
        media,
        left: 100_000,
        top: 200_000,
        width: 300_000,
        height: 250_000,
    }
}

fn citation(store: &Store, person: i64) -> Citation {
    let card = store.person_card(person).unwrap().unwrap();
    card.events[0].citations[0].clone()
}

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("atavia-shrink-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn jpeg_keeps_size_and_colors() {
    let source = pixels(400, 300, 1);
    let png = png(400, 300, png::ColorType::Rgb, &source);
    let jpeg = to_jpeg(&png).unwrap();
    assert!(is_jpeg(&jpeg) && jpeg.len() * 2 < png.len());
    let size = imagesize::blob_size(&jpeg).unwrap();
    assert_eq!((size.width, size.height), (400, 300));
    // totéž z BMP
    assert_eq!(to_jpeg(&bmp(400, 300, &source)), Some(jpeg.clone()));
    assert_eq!(to_jpegs(&[png, Vec::new()]), [Some(jpeg), None]);
}

#[test]
fn transparency_gets_white_background() {
    // průhledné body mají v datech černou, ta se nesmí objevit
    let clear: Vec<u8> = pixels(400, 300, 2)
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .flat_map(|(i, p)| {
            if i % 400 < 200 {
                [0, 0, 0, 0]
            } else {
                [p[0], p[1], p[2], 255]
            }
        })
        .collect();
    let white: Vec<u8> = clear
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            if p[3] == 0 {
                [255; 3]
            } else {
                [p[0], p[1], p[2]]
            }
        })
        .collect();
    assert_eq!(
        to_jpeg(&png(400, 300, png::ColorType::Rgba, &clear)).unwrap(),
        to_jpeg(&bmp(400, 300, &white)).unwrap()
    );
}

/// PNG s vloženým blokem hned za hlavičkou.
fn with_chunk(png: &[u8], kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let body = [kind.as_slice(), data].concat();
    let mut crc = u32::MAX;
    for &byte in &body {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    let mut out = png[..33].to_vec();
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(body);
    out.extend((!crc).to_be_bytes());
    out.extend(&png[33..]);
    out
}

#[test]
fn screenshot_color_marks() {
    // výřez z macOS: barevný profil a vedle něj značka cICP (Display P3)
    let mut profile = vec![0; 200];
    profile[16..20].copy_from_slice(b"RGB ");
    let mut mac = Vec::new();
    let mut info = png::Info::with_size(400, 300);
    info.color_type = png::ColorType::Rgb;
    info.icc_profile = Some(profile.clone().into());
    let mut writer = png::Encoder::with_info(&mut mac, info)
        .unwrap()
        .write_header()
        .unwrap();
    writer.write_image_data(&pixels(400, 300, 40)).unwrap();
    writer.finish().unwrap();
    let jpeg = to_jpeg(&with_chunk(&mac, b"cICP", &[12, 13, 0, 1])).unwrap();
    assert!(jpeg.windows(profile.len()).any(|w| w == profile));
    // HDR ani jiný prostor bez profilu se nepřevádí, sRGB ano
    assert_eq!(to_jpeg(&with_chunk(&mac, b"cICP", &[9, 16, 0, 1])), None);
    assert_eq!(
        to_jpeg(&with_chunk(&page(41), b"cICP", &[12, 13, 0, 1])),
        None
    );
    assert!(to_jpeg(&with_chunk(&page(41), b"cICP", &[1, 13, 0, 1])).is_some());
    // otočení podle EXIF by se ztratilo
    let exif = b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
    assert_eq!(to_jpeg(&with_chunk(&page(42), b"eXIf", exif)), None);
}

#[test]
fn drawing_and_other_formats_stay() {
    // jednobarevná kresba je v PNG menší
    let flat = vec![200; 400 * 300 * 3];
    assert_eq!(to_jpeg(&png(400, 300, png::ColorType::Rgb, &flat)), None);
    assert_eq!(to_jpeg(b"\x89PNG nesmysl"), None);
    assert_eq!(to_jpeg(b"%PDF-1.4"), None);
    assert_eq!(to_jpeg(&to_jpeg(&page(3)).unwrap()), None);
}

#[test]
fn tiff_only_with_one_page() {
    use image::{ImageEncoder, codecs::tiff::TiffEncoder};
    let rgb = pixels(400, 300, 4);
    let mut out = std::io::Cursor::new(Vec::new());
    TiffEncoder::new(&mut out)
        .write_image(&rgb, 400, 300, image::ExtendedColorType::Rgb8)
        .unwrap();
    let mut tiff = out.into_inner();
    assert_eq!(to_jpeg(&tiff), to_jpeg(&bmp(400, 300, &rgb)));
    // odkaz na další stránku
    let page = u32::from_le_bytes(tiff[4..8].try_into().unwrap()) as usize;
    let entries = u16::from_le_bytes(tiff[page..page + 2].try_into().unwrap()) as usize;
    tiff[page + 2 + entries * 12] = 8;
    assert_eq!(to_jpeg(&tiff), None);
}

#[test]
fn pasted_image_is_stored_as_jpeg_and_recognized() {
    let mut s = Store::in_memory().unwrap();
    let image = page(5);
    let id = s.add_pasted_image("Výřez", "png", &image).unwrap();
    let item = s.media_item(id).unwrap().unwrap();
    assert_eq!(item.file_type, "jpg");
    assert!(is_jpeg(&s.stored_media(&[id]).unwrap()[0]));
    cited(&mut s, id);

    // tentýž výřez podruhé, ze schránky i ze souboru
    assert_eq!(s.check_citation_image(&image).unwrap().unwrap().item.id, id);
    assert_eq!(s.add_pasted_image("", "png", &image).unwrap(), id);
    let dir = temp("known");
    let path = dir.join("a.png").to_string_lossy().into_owned();
    std::fs::write(&path, &image).unwrap();
    let check = s.check_files(&[path], false, None).unwrap();
    assert_eq!(check[0].same.as_ref().unwrap().item.id, id);

    // soubor z disku se bez souhlasu nemění
    let kept = s.add_citation_image("Soubor", "png", &page(6)).unwrap();
    assert_eq!(s.media_item(kept).unwrap().unwrap().file_type, "png");
    assert_eq!(s.stored_media(&[kept]).unwrap()[0], page(6));
    let shrunk = s.add_shrunk_image("Soubor", "png", &page(7)).unwrap();
    assert_eq!(s.media_item(shrunk).unwrap().unwrap().file_type, "jpg");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn file_from_disk_can_be_stored_smaller() {
    let dir = temp("file");
    let path = dir.join("sken.bmp").to_string_lossy().into_owned();
    let data = bmp(800, 600, &pixels(800, 600, 8));
    std::fs::write(&path, &data).unwrap();
    let saving = file_saving(&path, false).unwrap();
    assert_eq!(saving.before, data.len() as u64);
    assert!(saving.after * 2 < saving.before);
    // malý soubor za otázku nestojí
    let small = dir.join("maly.png").to_string_lossy().into_owned();
    std::fs::write(&small, page(9)).unwrap();
    assert_eq!(file_saving(&small, false), None);

    let mut s = Store::in_memory().unwrap();
    let file = NewMedia {
        path: path.clone(),
        shrink: true,
        ..Default::default()
    };
    let id = s.add_media(None, std::slice::from_ref(&file)).unwrap()[0];
    let item = s.media_item(id).unwrap().unwrap();
    assert_eq!(
        (item.file_type.as_str(), item.size),
        ("jpg", Some(saving.after))
    );
    // soubor na disku zůstal a podruhé se pozná
    assert_eq!(std::fs::read(&path).unwrap(), data);
    assert_eq!(s.add_media(None, &[file]).unwrap(), [id]);

    let person = s.create_person(&PersonData::default()).unwrap();
    let change = PortraitChange::File {
        path: small,
        link: false,
        shrink: true,
    };
    s.set_portrait(person, &change).unwrap();
    let portrait = s
        .all_media()
        .unwrap()
        .into_iter()
        .find(|m| m.portraits == 1);
    assert_eq!(portrait.unwrap().file_type, "jpg");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn shrinks_whole_tree_and_can_be_undone() {
    let dir = temp("tree");
    let path = dir.join("Rodina.atavia");
    let mut s = Store::open(&path).unwrap();
    // snímky u pramene ze starší verze: PNG, u kterých se neví, odkud jsou
    let images: Vec<Vec<u8>> = (10..16).map(page).collect();
    let ids: Vec<i64> = images
        .iter()
        .map(|i| s.add_citation_image("Výřez", "png", i).unwrap())
        .collect();
    let people: Vec<i64> = ids.iter().map(|&id| cited(&mut s, id)).collect();
    drop(s);
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch("UPDATE citation_upload SET from_file = 0")
        .unwrap();
    let mut s = Store::open(&path).unwrap();
    let from_disk = s.add_citation_image("Soubor", "png", &page(20)).unwrap();
    let owner = cited(&mut s, from_disk);
    // obrázek jen u osoby
    let file = dir.join("portret.png");
    std::fs::write(&file, page(21)).unwrap();
    let photo = NewMedia {
        path: file.to_string_lossy().into_owned(),
        ..Default::default()
    };
    let photo = s.add_media(Some(owner), &[photo]).unwrap()[0];

    let plan = s.shrink_plan().unwrap();
    let group = |group: ShrinkGroup| -> Vec<i64> {
        let items = plan.items.iter().filter(|i| i.group == group);
        items.map(|i| i.id).collect()
    };
    let clippings = group(ShrinkGroup::Clipping);
    assert_eq!(plan.items.len(), 8);
    assert_eq!(clippings.len(), 6);
    assert_eq!(group(ShrinkGroup::Source), [from_disk]);
    assert_eq!(group(ShrinkGroup::Other), [photo]);
    let sizes: u64 = plan.items.iter().map(|i| i.size).sum();
    assert!(sizes + plan.free <= plan.total);
    assert_eq!((plan.stored, plan.stored_size), (8, sizes));
    let saving: u64 = to_jpegs(&s.stored_media(&clippings).unwrap())
        .iter()
        .zip(&images)
        .map(|(jpeg, image)| (image.len() - jpeg.as_ref().unwrap().len()) as u64)
        .sum();

    let backups = Backups::new(&dir.join("zalohy"), &path);
    backups
        .set_aside(&path, None, "před zmenšením snímků")
        .unwrap();
    let before = std::fs::metadata(&path).unwrap().len();
    assert_eq!(before, plan.total);
    assert_eq!(s.shrink_media(&clippings).unwrap(), 6);
    s.compact().unwrap();
    let after = std::fs::metadata(&path).unwrap().len();
    let png_size: u64 = images.iter().map(|i| i.len() as u64).sum();
    assert!(before - after > png_size / 2, "{before} -> {after}");
    // odhad z přehledu odpovídá skutečnosti (zaokrouhlení na stránky databáze)
    let expected = plan.total - plan.free - saving;
    println!("odhad {expected}, skutečnost {after}, před {before}");
    assert!(after.abs_diff(expected) < 64_000, "{expected} != {after}");
    assert_eq!(s.shrink_plan().unwrap().free, 0);

    // vazby a rámečky zůstaly, v rodokmenu je stejný snímek jako JPG
    for (&person, &id) in people.iter().zip(&ids) {
        let c = citation(&s, person);
        assert_eq!((c.images, c.frames), (vec![id], vec![frame(id)]));
        assert_eq!(s.media_item(id).unwrap().unwrap().file_type, "jpg");
    }
    assert_eq!(s.stored_media(&[from_disk]).unwrap()[0], page(20));
    assert_eq!(s.add_pasted_image("", "png", &images[0]).unwrap(), ids[0]);

    // Zpět vrátí původní soubory do posledního bajtu, Znovu je zase zmenší
    s.undo().unwrap();
    assert_eq!(s.stored_media(&ids).unwrap(), images);
    assert_eq!(s.media_item(ids[0]).unwrap().unwrap().file_type, "png");
    s.redo().unwrap();
    assert!(is_jpeg(&s.stored_media(&ids).unwrap()[0]));
    // zaškrtnuté všechny skupiny: převede se všechno a příště už není co
    assert_eq!(s.shrink_media(&[from_disk, photo]).unwrap(), 2);
    assert_eq!(s.shrink_plan().unwrap().items, []);
    s.undo().unwrap();
    drop(s);

    // záloha se sama nesmaže, ani když běžných přibude, a vrátí původní snímky
    for _ in 0..2 {
        backups.create_from_file(&path, None, 1, 1).unwrap();
    }
    let kept: Vec<_> = backups
        .list()
        .into_iter()
        .filter(|b| b.before_restore)
        .collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].label, "před zmenšením snímků");
    backups
        .restore(std::path::Path::new(&kept[0].path), &path, None)
        .unwrap();
    let s = Store::open(&path).unwrap();
    assert_eq!(s.stored_media(&ids).unwrap(), images);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn encrypted_tree_shrinks_too() {
    let dir = temp("password");
    let path = dir.join("Rodina.atavia");
    let mut s = Store::open(&path).unwrap();
    let id = s.add_citation_image("Výřez", "png", &page(30)).unwrap();
    cited(&mut s, id);
    s.set_password(Some(&path), Some("heslo")).unwrap();
    let before = std::fs::metadata(&path).unwrap().len();
    assert_eq!(s.shrink_media(&[id]).unwrap(), 1);
    s.compact().unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < before);
    drop(s);
    let s = Store::open_with_password(&path, Some("heslo")).unwrap();
    assert!(is_jpeg(&s.stored_media(&[id]).unwrap()[0]));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn locked_tree_stays_unchanged() {
    let mut store = Store::in_memory().unwrap();
    let data = page(1);
    let dir = temp("locked");
    let path = dir.join("stranka.png");
    std::fs::write(&path, &data).unwrap();
    let file = NewMedia {
        path: path.display().to_string(),
        ..Default::default()
    };
    let image = store.add_media(None, &[file]).unwrap()[0];
    store.lock(None).unwrap();
    assert!(matches!(
        store.shrink_media(&[image]),
        Err(StoreError::Locked)
    ));
    assert!(matches!(store.compact(), Err(StoreError::Locked)));
    assert_eq!(store.stored_media(&[image]).unwrap(), [data]);
    std::fs::remove_dir_all(dir).ok();
}

/// Hrubší zrno: velký obrázek je velký i jako JPG.
fn coarse(width: u32, height: u32, seed: u32) -> Vec<u8> {
    let mut noise = seed.wrapping_mul(2_654_435_761) | 1;
    (0..width * height)
        .flat_map(|_| {
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            let grain = 150 + (noise % 50) as u8;
            [grain, grain - 10, grain - 40]
        })
        .collect()
}

/// Velké JPG jako strana matriky, uložené ve zbytečně vysoké kvalitě, s natočením v EXIF
/// a s barevným profilem.
fn large_jpeg(seed: u32) -> Vec<u8> {
    let (w, h) = (1600, 1200);
    let mut out = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut out, 96);
    let mut profile = vec![7; 200];
    profile[16..20].copy_from_slice(b"RGB ");
    encoder.add_icc_profile(&profile).unwrap();
    encoder.add_app_segment(1, EXIF_TURNED.to_vec()).unwrap();
    encoder
        .encode(
            &coarse(w.into(), h.into(), seed),
            w,
            h,
            jpeg_encoder::ColorType::Rgb,
        )
        .unwrap();
    assert!(out.len() > 1_000_000, "{}", out.len());
    out
}

const EXIF_TURNED: &[u8] =
    b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";

fn contains(data: &[u8], part: &[u8]) -> bool {
    data.windows(part.len()).any(|w| w == part)
}

#[test]
fn large_jpeg_is_saved_smaller_only_once() {
    use image::ImageDecoder;
    let page = large_jpeg(40);
    let small = recompress(&page).unwrap();
    assert!(small.len() * 5 <= page.len() * 4);
    let mut decoder =
        image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(&small[..])).unwrap();
    assert_eq!(decoder.dimensions(), (1600, 1200));
    // natočení i barevný profil zůstaly
    assert_eq!(
        decoder.orientation().unwrap(),
        image::metadata::Orientation::Rotate90
    );
    assert_eq!(decoder.icc_profile().unwrap().unwrap().len(), 200);
    assert!(contains(&small, EXIF_TURNED));
    let new = image::DynamicImage::from_decoder(decoder)
        .unwrap()
        .into_rgb8();
    let old = coarse(1600, 1200, 40);
    let difference: u64 = new
        .iter()
        .zip(&old)
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    assert!(difference < 12 * old.len() as u64, "{difference}");

    // už zmenšený obrázek se podruhé nezhorší, ani kdyby byl velký
    assert_eq!(recompress(&small), None);
    let mut big = Vec::new();
    jpeg_encoder::Encoder::new(&mut big, 77)
        .encode(
            &coarse(4000, 4000, 41),
            4000,
            4000,
            jpeg_encoder::ColorType::Rgb,
        )
        .unwrap();
    assert!(big.len() > 1_000_000);
    assert_eq!(recompress(&big), None);

    // co by se převodem ztratilo nebo je poškozené, zůstane
    let video = [&page[..], b"ftypmp4"].concat();
    assert_eq!(recompress(&video), None);
    assert_eq!(recompress(&page[..page.len() - 1000]), None);
    let several = [&page[..2], b"\xff\xe2\0\x08MPF\0ab", &page[2..]].concat();
    assert_eq!(recompress(&several), None);
    assert_eq!(recompress(b"neni obrazek"), None);
}

#[test]
fn large_jpegs_in_tree_shrink_and_are_recognized() {
    let mut s = Store::in_memory().unwrap();
    let page = large_jpeg(50);
    let scan = s.add_citation_image("Strana", "jpg", &page).unwrap();
    let person = cited(&mut s, scan);
    let dir = temp("jpeg");
    let photo = dir.join("foto.JPEG");
    std::fs::write(&photo, large_jpeg(51)).unwrap();
    let photo = NewMedia {
        path: photo.to_string_lossy().into_owned(),
        ..Default::default()
    };
    let photo = s.add_media(Some(person), &[photo]).unwrap()[0];
    let groups = |s: &Store| -> Vec<(i64, ShrinkGroup)> {
        let mut items: Vec<_> = s
            .shrink_plan()
            .unwrap()
            .items
            .iter()
            .map(|i| (i.id, i.group))
            .collect();
        items.sort_by_key(|i| i.0);
        items
    };
    let all = [
        (scan, ShrinkGroup::SourceJpeg),
        (photo, ShrinkGroup::OtherJpeg),
    ];
    assert_eq!(groups(&s), all);

    assert_eq!(s.shrink_media(&[scan]).unwrap(), 1);
    let small = s.stored_media(&[scan]).unwrap().remove(0);
    assert!(small.len() < page.len());
    let c = citation(&s, person);
    assert_eq!((c.images, c.frames), (vec![scan], vec![frame(scan)]));
    // původní soubor se pozná a podruhé se nic nezmenší
    assert_eq!(s.add_citation_image("Strana", "jpg", &page).unwrap(), scan);
    assert_eq!(s.shrink_media(&[scan]).unwrap(), 0);
    assert_eq!(s.stored_media(&[scan]).unwrap(), [small]);
    s.undo().unwrap();
    assert_eq!(s.stored_media(&[scan]).unwrap(), [page]);
    std::fs::remove_dir_all(dir).ok();
}

/// PNG převedené na velké JPG a pak ještě zmenšené se dál pozná podle PNG, které je na disku.
#[test]
fn png_shrunk_twice_is_recognized() {
    let mut s = Store::in_memory().unwrap();
    let image = png(2400, 2000, png::ColorType::Rgb, &coarse(2400, 2000, 60));
    let id = s.add_pasted_image("Výřez", "png", &image).unwrap();
    cited(&mut s, id);
    let first = s.stored_media(&[id]).unwrap().remove(0);
    assert!(is_jpeg(&first));
    assert_eq!(s.shrink_media(&[id]).unwrap(), 1);
    assert!(s.stored_media(&[id]).unwrap()[0].len() < first.len());
    assert_eq!(s.add_pasted_image("", "png", &image).unwrap(), id);
}

/// Velká „fotka z telefonu“ s natočením a mapou jasu za obrázkem.
fn camera_photo(width: u16, height: u16, seed: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = jpeg_encoder::Encoder::new(&mut out, 95);
    encoder.add_app_segment(1, EXIF_TURNED.to_vec()).unwrap();
    encoder
        .encode(
            &coarse(width.into(), height.into(), seed),
            width,
            height,
            jpeg_encoder::ColorType::Rgb,
        )
        .unwrap();
    [&out[..2], b"\xff\xe2\0\x08MPF\0ab", &out[2..], b"dalsi"].concat()
}

#[test]
fn photo_fits_reasonable_size_but_document_stays() {
    use image::ImageDecoder;
    let photo = camera_photo(4000, 3000, 60);
    let small = fit_photo(&photo).unwrap();
    let mut decoder =
        image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(&small[..])).unwrap();
    assert_eq!(decoder.dimensions(), (FIT_SIDE, 1920));
    assert_eq!(
        decoder.orientation().unwrap(),
        image::metadata::Orientation::Rotate90
    );
    assert!(!contains(&small, b"MPF\0"));
    // podruhé se nezmenší, menší a poškozená fotka zůstane
    assert!(fit_photo(&small).is_none());
    assert!(fit_photo(&camera_photo(1600, 1200, 61)).is_none());
    assert!(fit_photo(&photo[..photo.len() / 2]).is_none());

    let dir = temp("fit");
    let path = dir.join("IMG_1.jpeg");
    std::fs::write(&path, &photo).unwrap();
    let file = path.to_string_lossy().into_owned();
    let saving = file_saving(&file, true).unwrap();
    assert_eq!(saving.before, photo.len() as u64);
    assert_eq!(saving.after, small.len() as u64);
    // u stránky matriky se zmenšení nenabízí
    assert!(file_saving(&file, false).is_none());
    let new = |kind: &str| NewMedia {
        path: path.to_string_lossy().into_owned(),
        kind: kind.into(),
        shrink: true,
        ..Default::default()
    };
    let mut s = Store::in_memory().unwrap();
    let id = s.add_media(None, &[new("photo")]).unwrap()[0];
    let stored = s.media_content(id).unwrap().unwrap();
    assert_eq!(stored.file_type, "jpg");
    assert!(stored.data == small);
    // stejná fotka se pozná podle původního souboru
    assert_eq!(s.add_media(None, &[new("photo")]).unwrap(), [id]);

    let mut s = Store::in_memory().unwrap();
    let id = s.add_media(None, &[new("document")]).unwrap()[0];
    assert!(s.media_content(id).unwrap().unwrap().data == photo);
}
