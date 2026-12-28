//! Nejstarší tvar `.rod` (verze 1.0.13 až 1.0.16). Soubory jsou smyšlené, vznikají v kódu.

use std::path::PathBuf;

use atavia_core::legacy::LegacyError;
use atavia_core::media::merge::load_other;
use atavia_core::{ImportError, import_legacy_file};

/// Údaje ve tvaru `<značka>`, hodnota, `</značka>`.
fn tags(list: &[(&str, &str)]) -> String {
    list.iter()
        .map(|(tag, value)| format!("<{tag}>\r\n{value}\r\n</{tag}>\r\n"))
        .collect()
}

fn person(fields: &[(&str, &str)], weddings: &[&[(&str, &str)]]) -> String {
    let weddings: String = weddings
        .iter()
        .map(|w| format!("<svatba>\r\n{}</svatba>\r\n", tags(w)))
        .collect();
    format!(
        "<osoba>\r\n{}<svatby>\r\n{weddings}</svatby>\r\n</osoba>\r\n",
        tags(fields)
    )
}

fn file(version: &str, people: &str) -> String {
    format!(
        "Rodokmen - ulozeny stav - nemente!\r\nAutor\r\nverze {version}\r\n\r\nNovákovi\r\n<=start>\r\n{}<osoby>\r\n{people}</osoby>\r\n",
        tags(&[("autor", "Test"), ("username1", "Přezdívka")])
    )
}

fn sample() -> String {
    let alive = [("smrt_den", "X"), ("smrt_mesic", "X"), ("smrt_rok", "X")];
    let jan = person(
        &[
            ("cislo", "1"),
            ("pohlavi", "1"),
            ("jmeno", "Jan"),
            ("prijm", "Novák"),
            ("naroz_den", "12"),
            ("naroz_mesic", "3"),
            ("naroz_rok", "1890"),
            ("naroz_misto", "Brno"),
            ("smrt_den", "?"),
            ("smrt_mesic", "?"),
            ("smrt_rok", "1950"),
            ("smrt_pricina", "stáří"),
            ("povolani", "pekař"),
            ("bydliste", ""),
            ("user1", "Honza"),
            ("vlozeni", "38277,5"),
            ("fotky", "2"),
            ("dok", "1"),
            ("zv", "1"),
        ],
        &[
            &[
                ("sv_den", "5"),
                ("sv_mesic", "5"),
                ("sv_rok", "1915"),
                ("sv_misto", "Brno"),
                ("sv_xden", "X"),
                ("sv_xmesic", "X"),
                ("sv_xrok", "X"),
                ("partner", "2"),
            ],
            // rozvedené druhé manželství
            &[
                ("sv_den", "?"),
                ("sv_mesic", "?"),
                ("sv_rok", "1930"),
                ("sv_xden", "?"),
                ("sv_xmesic", "?"),
                ("sv_xrok", "1935"),
                ("partner", "4"),
            ],
        ],
    );
    let marie = person(
        &[
            ("cislo", "2"),
            ("pohlavi", "0"),
            ("jmeno", "Marie"),
            ("prijm", "Nováková"),
            ("rodprijm", "Dvořáková"),
            ("smrt_den", "?"),
            ("smrt_mesic", "?"),
            ("smrt_rok", "?"),
        ],
        &[&[
            ("sv_den", "5"),
            ("sv_mesic", "5"),
            ("sv_rok", "1915"),
            ("sv_misto", "Brno"),
            ("sv_xden", "X"),
            ("sv_xmesic", "X"),
            ("sv_xrok", "X"),
            ("partner", "1"),
        ]],
    );
    let unmarried = |partner: &'static str| {
        [
            ("sv_den", "X"),
            ("sv_mesic", "X"),
            ("sv_rok", "X"),
            ("sv_xden", "X"),
            ("sv_xmesic", "X"),
            ("sv_xrok", "X"),
            ("partner", partner),
        ]
    };
    let petr = [
        ("cislo", "3"),
        ("pohlavi", "1"),
        ("jmeno", "Petr"),
        ("prijm", "Novák"),
        ("naroz_den", "?"),
        ("naroz_mesic", "?"),
        ("naroz_rok", "1920"),
        ("otec", "1"),
        ("matka", "2"),
    ];
    let petr = person(&[&petr[..], &alive].concat(), &[&unmarried("5")]);
    let anna = person(
        &[("cislo", "4"), ("pohlavi", "0"), ("jmeno", "Anna")],
        &[&[("sv_rok", "1930"), ("sv_xrok", "1935"), ("partner", "1")]],
    );
    let eva = [
        ("cislo", "5"),
        ("pohlavi", "0"),
        ("jmeno", "Eva"),
        ("otec", "-1"),
    ];
    let eva = person(&[&eva[..], &alive].concat(), &[&unmarried("3")]);
    file("1.0.13", &[jan, marie, petr, anna, eva].concat())
}

fn write(name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("atavia-rod-tags-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Rod.rod");
    std::fs::write(&path, encoding_rs::WINDOWS_1250.encode(text).0).unwrap();
    path
}

fn cleanup(path: &std::path::Path) {
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn imports_people_unions_and_attachments() {
    let path = write("cely", &sample());
    let media = path.with_extension("");
    let jan_dir = media.join("osoba1");
    std::fs::create_dir_all(&jan_dir).unwrap();
    std::fs::create_dir_all(media.join("obecne")).unwrap();
    let cp1250 = |s: &str| encoding_rs::WINDOWS_1250.encode(s).0.into_owned();
    std::fs::write(jan_dir.join("Foto1.JPG"), b"FOTO").unwrap();
    std::fs::write(
        jan_dir.join("popisek11.rdk"),
        cp1250("Před domem\r\n1925\r\n"),
    )
    .unwrap();
    std::fs::write(jan_dir.join("popisek21.rdk"), cp1250("vlevo švagr\r\n")).unwrap();
    std::fs::write(jan_dir.join("dok1.jpg"), b"DOK").unwrap();
    std::fs::write(jan_dir.join("zvuk1.wav"), b"ZVUK").unwrap();
    std::fs::write(jan_dir.join("hlava.jpg"), b"HLAVA").unwrap();
    std::fs::write(jan_dir.join("texty.rdk"), cp1250("měl krám\r\n")).unwrap();
    std::fs::write(media.join("obecne/info.rdk"), cp1250("sepsáno doma\r\n")).unwrap();

    let (store, report) = import_legacy_file(&path, None).unwrap();
    assert_eq!(report.saved_by, "1.0.13");
    assert_eq!(report.people, 5);
    assert_eq!(report.families, 3);
    // chybí jen druhá fotka, která v adresáři není
    assert_eq!(report.warnings.len(), 1, "{:?}", report.warnings);
    assert!(report.warnings[0].contains("osoba1/foto2.jpg"));
    assert_eq!(store.meta("name").unwrap().as_deref(), Some("Novákovi"));
    assert_eq!(
        store.meta("custom1_label").unwrap().as_deref(),
        Some("Přezdívka")
    );
    // fotka, dokument, zvuk a portrét
    assert_eq!(store.stats().unwrap().media, 4);

    let people = store.person_summaries().unwrap();
    let find = |given: &str| people.iter().find(|p| p.given == given).unwrap();
    assert_eq!(find("Jan").birth.as_deref(), Some("12.3.1890"));
    assert_eq!(find("Jan").death.as_deref(), Some("1950"));
    assert_eq!(find("Marie").birth_surname, "Dvořáková");
    assert!(!find("Marie").living);
    assert!(find("Petr").living);
    assert_eq!(find("Petr").death, None);
    // bez údajů o úmrtí se osoba bere jako žijící
    assert!(find("Anna").living);

    let jan = store.person_card(find("Jan").id).unwrap().unwrap();
    let kinds: Vec<_> = jan.unions.iter().map(|u| u.kind.as_str()).collect();
    assert_eq!(kinds, ["married", "divorced"]);
    assert_eq!(jan.unions[0].children.len(), 1);
    let wedding = &jan.unions[0].events[0];
    assert_eq!(
        (wedding.date.as_str(), wedding.place.as_str()),
        ("5.5.1915", "Brno")
    );
    let divorce = jan.unions[1].events.iter().find(|e| e.kind == "divorce");
    assert_eq!(divorce.unwrap().date, "1935");
    assert!(jan.person.portrait.is_some());
    assert_eq!(jan.media.len(), 3);
    assert!(jan.media.iter().any(|m| m.title == "Před domem"));

    let petr = store.person_card(find("Petr").id).unwrap().unwrap();
    assert_eq!(petr.parents[0].father.as_ref().unwrap().id, find("Jan").id);
    assert_eq!(petr.unions[0].kind, "partners");
    assert!(petr.unions[0].events.is_empty());
    let eva = store.person_card(find("Eva").id).unwrap().unwrap();
    assert!(eva.parents.is_empty());
    cleanup(&path);
}

/// Přidat z rodokmenu čte soubor stejně jako otevření.
#[test]
fn loads_for_merging() {
    let path = write("spojeni", &sample());
    let other = load_other(&path, None, false).unwrap();
    assert_eq!(other.store.person_summaries().unwrap().len(), 5);
    cleanup(&path);
}

#[test]
fn damaged_file_keeps_what_it_can() {
    // osoba bez čísla, chybějící hodnota i konec souboru uprostřed osoby
    let text = "Rodokmen\nAutor\nverze 1.0.16\n\nRod\n<=start>\n<osoby>\n\
<osoba>\n<jmeno>\nJan\n</jmeno>\n<prijm>\n</prijm>\n<krest>\n\n</krest>\n</osoba>\n\n\
<osoba>\n<cislo>\n7\n</cislo>\n<jmeno>\nPetr\n</jmeno>\n<fotky>\n";
    let path = write("poskozeny", text);
    let (store, report) = import_legacy_file(&path, None).unwrap();
    assert_eq!(report.people, 2);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let mut given: Vec<_> = store
        .person_summaries()
        .unwrap()
        .into_iter()
        .map(|p| p.given)
        .collect();
    given.sort();
    assert_eq!(given, ["Jan", "Petr"]);
    cleanup(&path);
}

#[test]
fn refuses_versions_before_1_0_13() {
    let path = write("prastary", &file("1.0.12", ""));
    match import_legacy_file(&path, None) {
        Err(ImportError::Legacy(LegacyError::TooOld(v))) => assert_eq!(v, "1.0.12"),
        other => panic!("{:?}", other.map(|r| r.1)),
    }
    cleanup(&path);
}
