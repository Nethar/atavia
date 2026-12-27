//! Hledání fotek, na které odkazuje GEDCOM, v balíčku GEDZIP i na disku. Data jsou smyšlená.

use std::io::Write;
use std::path::{Path, PathBuf};

use atavia_core::Store;
use atavia_core::gedcom::{GedcomExportOptions, GedcomImportOptions, GedcomVersion, import_file};
use atavia_core::media::merge::load_other;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("atavia-gf-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn write(&self, rel: &str, data: &[u8]) -> PathBuf {
        let path = self.0.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, data).unwrap();
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// GEDCOM s jednou osobou a záznamem OBJE pro každou skupinu řádků.
fn ged(version: &str, objects: &[&str]) -> String {
    let mut s = format!(
        "0 HEAD\n1 GEDC\n2 VERS {version}\n1 CHAR UTF-8\n0 @I1@ INDI\n1 NAME Jan /Novák/\n"
    );
    for i in 0..objects.len() {
        s += &format!("1 OBJE @M{i}@\n");
    }
    for (i, lines) in objects.iter().enumerate() {
        s += &format!("0 @M{i}@ OBJE\n{lines}\n");
    }
    s + "0 TRLR\n"
}

fn file(path: &str) -> String {
    format!("1 FILE {path}\n2 FORM image/jpeg")
}

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(&mut buf);
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, data) in files {
        zip.start_file(*name, opts).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap();
    buf.into_inner()
}

/// Obsahy vložených souborů v pořadí; `None` = zůstal jen odkaz.
fn contents(store: &Store) -> Vec<Option<String>> {
    let mut media = store.person_card(1).unwrap().unwrap().media;
    media.sort_by_key(|m| m.id);
    media
        .iter()
        .map(|m| {
            store
                .media_content(m.id)
                .unwrap()
                .map(|d| String::from_utf8(d.data).unwrap())
        })
        .collect()
}

fn links(store: &Store) -> Vec<String> {
    let mut media = store.person_card(1).unwrap().unwrap().media;
    media.sort_by_key(|m| m.id);
    media.into_iter().filter_map(|m| m.linked_path).collect()
}

/// První fotka nemá být portrét, aby byly všechny pohromadě.
fn options() -> GedcomImportOptions {
    GedcomImportOptions {
        guess_portrait: false,
        ..Default::default()
    }
}

fn load(path: &Path) -> (Store, Vec<String>) {
    let (store, report) = import_file(path, &options()).unwrap();
    (store, report.warnings)
}

fn all(names: &[&str]) -> Vec<Option<String>> {
    names.iter().map(|n| Some(n.to_string())).collect()
}

/// Odkazy v různých podobách a soubory, na které vedou (název v balíčku, obsah).
const PATHS: &[(&str, &str, &str)] = &[
    (
        "media/Na%20zahrad%C4%9B.jpg",
        "media/Na zahradě.jpg",
        "zahrada",
    ),
    ("media/svatba 1.jpg", "media/svatba 1.jpg", "svatba"),
    (
        "file:///G:/A_Genea/Media/%C5%98eka%202.jpg",
        "media/Řeka 2.jpg",
        "řeka",
    ),
    (r"G:\A_Genea\Media\Dům.jpg", "media/Dům.jpg", "dům"),
    // soubor má v názvu opravdu znaky %20
    (
        "media/les%20u%20vody.jpg",
        "media/les%20u%20vody.jpg",
        "les",
    ),
    // háček jako samostatný znak a jiná velikost písmen
    ("media/c%CC%8Cáp.JPG", "media/čáp.jpg", "čáp"),
    ("media/Zima.jpg", "media/zima.JPG", "zima"),
];

fn paths_ged() -> String {
    let objects: Vec<String> = PATHS.iter().map(|(p, _, _)| file(p)).collect();
    ged(
        "7.0",
        &objects.iter().map(String::as_str).collect::<Vec<_>>(),
    )
}

#[test]
fn package_finds_every_file() {
    let dir = TempDir::new("balicek");
    let text = paths_ged();
    let mut files = vec![("gedcom.ged", text.as_bytes())];
    files.extend(PATHS.iter().map(|(_, name, data)| (*name, data.as_bytes())));
    let (store, warnings) = load(&dir.write("rodina.gdz", &zip(&files)));
    let expected: Vec<&str> = PATHS.iter().map(|(_, _, d)| *d).collect();
    assert_eq!(contents(&store), all(&expected));
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn folder_finds_every_file_embedded_linked_and_merged() {
    let dir = TempDir::new("slozka");
    for (_, name, data) in PATHS {
        dir.write(name, data.as_bytes());
    }
    let path = dir.write("rodina.ged", paths_ged().as_bytes());
    let expected: Vec<&str> = PATHS.iter().map(|(_, _, d)| *d).collect();
    let (store, warnings) = load(&path);
    assert_eq!(contents(&store), all(&expected));
    assert!(warnings.is_empty(), "{warnings:?}");

    // jen odkazy: každý vede na skutečný soubor, i při přidání do jiného rodokmenu
    let opts = GedcomImportOptions {
        media_as_links: true,
        ..options()
    };
    let linked = import_file(&path, &opts).unwrap().0;
    let other = load_other(&path, None, true).unwrap();
    for store in [&linked, &other.store] {
        let read: Vec<String> = links(store)
            .iter()
            .map(|p| std::fs::read_to_string(p).unwrap())
            .collect();
        assert_eq!(read, expected);
    }
}

/// Stejný název ve víc složkách rozliší složka; když to nejde poznat, fotka se nezamění.
#[test]
fn same_names_are_not_mixed_up() {
    let dir = TempDir::new("stejne");
    let text = ged(
        "7.0",
        &[
            &file(r"D:\Foto\Jan\portret.jpg"),
            &file(r"D:\Foto\Eva\portret.jpg"),
            &file("jinde/portret.jpg"),
        ],
    );
    let bytes = zip(&[
        ("gedcom.ged", text.as_bytes()),
        ("media/eva/portret.jpg", b"eva"),
        ("media/jan/portret.jpg", b"jan"),
    ]);
    let (store, warnings) = load(&dir.write("rodina.gdz", &bytes));
    assert_eq!(
        contents(&store),
        [Some("jan".to_string()), Some("eva".to_string()), None]
    );
    assert_eq!(warnings.len(), 1, "{warnings:?}");
}

/// Balíček s názvy v kódování Windows nebo DOS, které to o sobě neuvádí.
#[test]
fn package_names_in_old_encodings() {
    let dir = TempDir::new("kodovani");
    let text = ged(
        "7.0",
        &[&file("media/%C5%99eka.jpg"), &file("media/žába.jpg")],
    );
    // stejně dlouhé názvy se v hotovém balíčku přepíšou bajty jiného kódování
    let mut bytes = zip(&[
        ("gedcom.ged", text.as_bytes()),
        ("media/1eka.jpg", b"cp852"),
        ("media/2.ba.jpg", b"cp1250"),
    ]);
    for (from, to) in [
        (&b"media/1eka.jpg"[..], &b"media/\xFDeka.jpg"[..]),
        (b"media/2.ba.jpg", b"media/\x9E\xE1ba.jpg"),
    ] {
        for i in 0..bytes.len() - from.len() {
            if &bytes[i..i + from.len()] == from {
                bytes[i..i + to.len()].copy_from_slice(to);
            }
        }
    }
    let (store, warnings) = load(&dir.write("rodina.zip", &bytes));
    assert_eq!(contents(&store), all(&["cp852", "cp1250"]));
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// Víc souborů v jednom záznamu a náhradní cesta `_ALTPATH`.
#[test]
fn more_files_in_one_record_and_alternative_path() {
    let dir = TempDir::new("vic");
    dir.write("a.jpg", b"a");
    dir.write("b.jpg", b"b");
    dir.write("obrazky/c.jpg", b"c");
    let two = format!("{}\n{}", file("a.jpg"), file("b.jpg"));
    let alt = format!("{}\n1 _ALTPATH .\\obrazky\\c.jpg", file(r"E:\Jinde\x.jpg"));
    let path = dir.write("rodina.ged", ged("5.5.1", &[&two, &alt]).as_bytes());
    let (store, warnings) = load(&path);
    assert_eq!(contents(&store), all(&["a", "b", "c"]));
    assert!(warnings.is_empty(), "{warnings:?}");
}

/// Co na disku není, zůstane čitelným odkazem a program na to upozorní.
#[test]
fn missing_files_are_reported() {
    let dir = TempDir::new("chybi");
    let text = ged(
        "7.0",
        &[
            &file("file:///G:/Media/U%20lesa.jpg"),
            &file("https://example.com/a%20b.jpg"),
        ],
    );
    let (store, warnings) = load(&dir.write("rodina.ged", text.as_bytes()));
    assert_eq!(
        links(&store),
        [r"G:\Media\U lesa.jpg", "https://example.com/a%20b.jpg"]
    );
    // upozornění ukáže tutéž cestu, jakou má odkaz; adresa na webu nechybí
    assert_eq!(
        warnings,
        [
            "1 soubor médií se nenašel; je uložený jako odkaz (najdete ho v Rodokmen → Fotky a soubory → Chybějící soubory):\nG:\\Media\\U lesa.jpg"
        ]
    );
}

/// Vypíše se nejvýš 5 chybějících souborů a kolik jich zbývá, i při přidávání do rodokmenu.
#[test]
fn only_first_missing_files_are_listed() {
    let dir = TempDir::new("chybi-hodne");
    let files: Vec<String> = (1..=11).map(|i| file(&format!("foto{i}.jpg"))).collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let path = dir.write("rodina.ged", ged("5.5.1", &files).as_bytes());
    let (_, warnings) = load(&path);
    let shown: Vec<&str> = warnings[0].lines().collect();
    assert_eq!(
        shown[1..],
        [
            "foto1.jpg",
            "foto2.jpg",
            "foto3.jpg",
            "foto4.jpg",
            "foto5.jpg",
            "… a dalších 6"
        ]
    );
    let other = atavia_core::media::merge::load_other(&path, None, false).unwrap();
    assert_eq!(other.warnings, warnings);
}

/// Export GEDCOM 7 píše `FILE` jako platnou adresu a načte se zpátky celý.
#[test]
fn export_writes_urls_and_reads_them_back() {
    let dir = TempDir::new("export");
    let titles = ["U řeky 100% #1", "a%20b"];
    let objects: Vec<String> = titles
        .iter()
        .enumerate()
        .map(|(i, t)| format!("1 FILE {i}.jpg\n2 FORM image/jpeg\n2 TITL {t}"))
        .chain([file("file:///C:/Fotky/d%C4%9Bda%201.jpg")])
        .collect();
    let text = ged(
        "7.0",
        &objects.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    dir.write("0.jpg", b"nula");
    dir.write("1.jpg", b"jedna");
    let (store, _) = load(&dir.write("rodina.ged", text.as_bytes()));
    let expected = [Some("nula".to_string()), Some("jedna".to_string()), None];
    assert_eq!(contents(&store), expected);

    for version in [GedcomVersion::V70, GedcomVersion::V551] {
        let v7 = version == GedcomVersion::V70;
        let export = store
            .export_gedcom(&GedcomExportOptions {
                version,
                ..Default::default()
            })
            .unwrap();
        let paths: Vec<&str> = export
            .text
            .lines()
            .filter_map(|l| l.trim_end().strip_prefix("1 FILE "))
            .collect();
        assert_eq!(paths.len(), 3);
        if v7 {
            assert!(
                paths.iter().all(|p| !p.contains([' ', '#', '\\'])),
                "{paths:?}"
            );
            assert!(
                paths.contains(&"file:///C:/Fotky/děda%201.jpg"),
                "{paths:?}"
            );
        } else {
            assert!(paths.contains(&r"C:\Fotky\děda 1.jpg"), "{paths:?}");
        }
        // v balíčku jsou názvy obyčejné, bez převodu
        assert!(export.files.iter().any(|(p, _)| p.contains("100% #1")));
        let path = dir.write("zpet/rodina.gdz", &export.to_gedzip().unwrap());
        let (back, _) = load(&path);
        assert_eq!(contents(&back), expected, "{version:?}");
        assert_eq!(links(&back), [r"C:\Fotky\děda 1.jpg"], "{version:?}");
    }
}
