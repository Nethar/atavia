//! Soubory `.rod` z verzí 1.0.17 a 1.0.18 (posunuté znaky) a soubory, ze kterých se nenačte
//! žádná osoba. Vše je smyšlené a vzniká v kódu.

use std::path::{Path, PathBuf};

use atavia_core::legacy::LegacyError;
use atavia_core::media::merge::load_other;
use atavia_core::{ImportError, import_legacy_file};

const BODY: &str = "<obecne>\r\n[aktivni]\r\n2\r\n[nazev]\r\nŘehořovi\r\n[autor]\r\nTest\r\n\
[fotky]\r\n1\r\n0\r\nPřed domem\r\n1925\r\n1\r\nvlevo švagr\r\n[skupiny]\r\n1\r\nLinie\r\n1\r\n1\r\n\
<osoba>\r\n[cislo]\r\n1\r\n[identifikator]\r\n1\r\n[jmeno]\r\nJiří\r\n[prijmeni]\r\nŘehoř\r\n[pohlavi]\r\n1\r\n[zije]\r\n0\r\n\
[narozDen]\r\n12\r\n[narozMesic]\r\n3\r\n[narozRok]\r\n1890\r\n[narozAsi]\r\n0\r\n[hlava]\r\n1\r\n[foto]\r\n1\r\n0\r\n\
<osoba>\r\n[cislo]\r\n2\r\n[jmeno]\r\nŽofie\r\n[prijmeni]\r\nŘehořová\r\n[pohlavi]\r\n0\r\n[zije]\r\n0\r\n\
<osoba>\r\n[cislo]\r\n3\r\n[jmeno]\r\nPetr\r\n[pohlavi]\r\n1\r\n[otec]\r\n1\r\n[matka]\r\n2\r\n\
<svatba>\r\n[partner1]\r\n1\r\n[partner2]\r\n2\r\n[tag1]\r\n0\r\n[tag2]\r\n0\r\n[typ]\r\n1\r\n\
[obradDen]\r\n?\r\n[obradMesic]\r\n?\r\n[obradRok]\r\n1915\r\n[svatbaAsi]\r\n1\r\n[svatbaMisto]\r\nBrno\r\n";

fn cp1250(text: &str) -> Vec<u8> {
    encoding_rs::WINDOWS_1250.encode(text).0.into_owned()
}

fn header(version: &str) -> Vec<u8> {
    cp1250(&format!(
        "Ancestry - ulozeny stav - nemente!\r\nAutor\r\nverze {version}\r\n\r\n"
    ))
}

fn shifted(version: &str, body: &str) -> Vec<u8> {
    let mut out = header(version);
    out.extend(cp1250(body).iter().map(|b| b.wrapping_add(1)));
    out
}

fn write(name: &str, bytes: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("atavia-shifted-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn cleanup(path: &Path) {
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn imports_shifted_files() {
    for version in ["1.0.17", "1.0.17e", "1.0.18", "1.0.18b"] {
        let path = write(&format!("rodina-{version}.rod"), &shifted(version, BODY));
        let media = path.with_extension("");
        for (dir, name) in [("foto", "foto0.jpg"), ("hlavy", "hlava1.jpg")] {
            std::fs::create_dir_all(media.join(dir)).unwrap();
            std::fs::write(media.join(dir).join(name), b"OBRAZEK").unwrap();
        }
        let (store, report) = import_legacy_file(&path, None).unwrap();
        assert_eq!(report.saved_by, version);
        assert_eq!((report.people, report.families), (3, 1), "{version}");
        assert_eq!(report.groups, 1);
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        assert_eq!(store.meta("name").unwrap().as_deref(), Some("Řehořovi"));
        let people = store.person_summaries().unwrap();
        let jiri = people.iter().find(|p| p.given == "Jiří").unwrap();
        assert_eq!(jiri.surname, "Řehoř");
        assert_eq!(jiri.birth.as_deref(), Some("12.3.1890"));
        let card = store.person_card(jiri.id).unwrap().unwrap();
        assert_eq!(card.unions[0].children.len(), 1);
        let wedding = &card.unions[0].events[0];
        assert_eq!(wedding.date, "okolo 1915");
        cleanup(&path);
    }
}

#[test]
fn reports_file_without_people() {
    let rodx = "<?xml version=\"1.0\"?><Ancestry><Version><MajorVersion>1</MajorVersion>\
<MinorVersion>0</MinorVersion><Release>21</Release><Build>86</Build></Version><People/></Ancestry>";
    let unknown = [header("1.0.18b"), b"necitelny obsah".to_vec()].concat();
    for (name, bytes, version) in [
        ("necitelny.rod", unknown, "1.0.18b"),
        (
            "bez-osob.rod",
            shifted("1.0.18", "<obecne>\r\n[aktivni]\r\n0\r\n"),
            "1.0.18",
        ),
        ("prazdny.rod", Vec::new(), ""),
        ("bez-osob.rodx", rodx.as_bytes().to_vec(), "1.0.21.86"),
    ] {
        let path = write(name, &bytes);
        let error = import_legacy_file(&path, None).err().expect(name);
        assert!(
            matches!(&error, ImportError::Legacy(LegacyError::NoPeople(v)) if v == version),
            "{name}: {error:?}"
        );
        let text = error.to_string();
        assert!(text.contains(version) && !text.contains('{'), "{text}");
        // stejně při přidávání do otevřeného rodokmenu
        assert!(load_other(&path, None, false).is_err());
        cleanup(&path);
    }
}
