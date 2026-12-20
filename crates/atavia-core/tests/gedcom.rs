//! GEDCOM: import souborů z různých programů a export s návratem zpět.
//! Všechna data jsou syntetická, soubory vznikají v kódu.

use atavia_core::Store;
use atavia_core::gedcom::{
    self, GedcomExportOptions, GedcomImportOptions, GedcomVersion, MediaSource, parse::parse,
};

/// Soubor ve stylu jiných programů: záznamy poznámek a pramenů, _MARNM,
/// druhé jméno po sňatku, adresa místo místa, adopce, kmotři přes ASSO,
/// fotky jako záznamy OBJE, vlastní údaje FACT, neznámé značky.
const OTHER_PROGRAM: &str = "0 HEAD
1 SOUR OTHERPROG
2 NAME Jiný program
2 VERS 9.1
1 GEDC
2 VERS 5.5.1
2 FORM LINEAGE-LINKED
1 CHAR UTF-8
1 SUBM @SUB1@
0 @SUB1@ SUBM
1 NAME Autor Rodokmenu
0 @I1@ INDI
1 NAME Josef /Dvořák/
2 NPFX Ing.
2 NICK Pepa
1 SEX M
1 BIRT
2 DATE ABT 1850
2 PLAC Tábor, Jihočeský kraj
2 SOUR @S1@
3 PAGE fol. 12
1 CHR
2 DATE 3 MAR 1850
2 PLAC Tábor
2 ASSO @I4@
3 RELA godparent
1 OCCU kovář
2 DATE FROM 1870 TO 1900
1 RESI
2 ADDR Hlavní 1
3 CITY Písek
2 EMAIL josef@example.com
1 DEAT
2 DATE BET 1910 AND 1912
2 CAUS stáří
1 FACT 172 cm
2 TYPE Výška
1 NOTE @N1@
1 OBJE @O1@
1 _ZNAMKA neznámá značka
1 FAMS @F1@
1 CHAN
2 DATE 2 JAN 2020
3 TIME 10:11:12
0 @I2@ INDI
1 NAME Marie /Nová/
2 _MARNM Dvořáková
1 SEX F
1 BIRT
2 DATE 12 MAY 1855
1 DEAT Y
1 FAMS @F1@
0 @I3@ INDI
1 NAME Karel /Dvořák/
1 SEX M
1 BIRT
2 DATE 1880
1 FAMC @F1@
2 PEDI adopted
0 @I4@ INDI
1 NAME Anna /Kmotrová/
1 NAME Anna /Svobodová/
2 TYPE married
1 SEX F
1 BIRT
2 DATE 1830
0 @F1@ FAM
1 HUSB @I1@
1 WIFE @I2@
1 CHIL @I3@
1 CHIL @I99@
1 MARR
2 DATE 4 FEB 1878
2 PLAC Písek
2 ASSO @I4@
3 RELA witness
1 _ZNAMKA2 x
0 @N1@ NOTE První řádek
1 CONT druhý řádek
1 CONC  pokračuje
0 @S1@ SOUR
1 TITL Matrika narozených
1 AUTH Fara Tábor
0 @O1@ OBJE
1 FILE portret.jpg
2 FORM jpg
2 TITL Portrét
1 _PRIM Y
0 TRLR
";

fn snapshot(s: &Store) -> String {
    let mut out = format!("{:?}\n", s.person_summaries().unwrap());
    for id in s.person_ids().unwrap() {
        let mut card = s.person_card(id).unwrap().unwrap();
        for e in card.events.iter_mut() {
            e.id = 0;
        }
        for u in card.unions.iter_mut() {
            for e in u.events.iter_mut() {
                e.id = 0;
            }
        }
        out += &format!("{card:?}\n");
    }
    out
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("atavia-gedcom-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn imports_file_from_other_program() {
    let dir = temp_dir("other");
    std::fs::write(dir.join("portret.jpg"), b"\xFF\xD8\xFFsynteticky obrazek").unwrap();
    let path = dir.join("rodina.ged");
    std::fs::write(&path, OTHER_PROGRAM).unwrap();
    let (store, report) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
    assert_eq!(report.people, 4);
    assert_eq!(report.families, 1);
    assert_eq!(report.format, "GEDCOM 5.5.1");
    assert_eq!(report.saved_by, "Jiný program 9.1");
    let warnings = report.warnings.join("\n");
    assert!(warnings.contains("@I99@"), "{warnings}");
    assert!(warnings.contains("_ZNAMKA (1×)"), "{warnings}");
    assert!(warnings.contains("_ZNAMKA2 (1×)"), "{warnings}");
    assert_eq!(store.meta("name").unwrap().as_deref(), Some("rodina"));
    assert_eq!(
        store.meta("author").unwrap().as_deref(),
        Some("Autor Rodokmenu")
    );
    assert_eq!(
        store.meta("custom1_label").unwrap().as_deref(),
        Some("Výška")
    );

    let people = store.person_summaries().unwrap();
    let id = |given: &str| people.iter().find(|p| p.given == given).unwrap().id;

    let josef = store.person_card(id("Josef")).unwrap().unwrap();
    assert_eq!(josef.names[0].prefix_title, "Ing.");
    assert!(josef.names.iter().any(|n| n.given == "Pepa"));
    assert!(!josef.person.living);
    let ev = |kind: &str| josef.events.iter().find(|e| e.kind == kind).unwrap();
    assert_eq!(ev("birth").date, "okolo 1850");
    assert_eq!(ev("birth").place, "Tábor, Jihočeský kraj");
    // pramen se převede na pramen rodokmenu a citaci se stranou
    let citation = &ev("birth").citations[0];
    assert_eq!(citation.page, "fol. 12");
    let source = store
        .sources()
        .unwrap()
        .into_iter()
        .find(|s| s.id == citation.source)
        .unwrap();
    assert_eq!(source.data.title, "Matrika narozených");
    assert_eq!(source.data.author, "Fara Tábor");
    // kmotr zadaný odkazem je propojený s osobou
    assert_eq!(ev("baptism").details[0].kind, "godparent");
    assert_eq!(ev("baptism").details[0].value, "Anna Kmotrová");
    assert_eq!(ev("baptism").details[0].person, Some(id("Anna")));
    assert_eq!(ev("occupation").description, "kovář");
    assert_eq!(ev("occupation").date, "1870 – 1900");
    assert_eq!(ev("residence").place, "Hlavní 1, Písek");
    assert_eq!(ev("death").date, "mezi 1910 a 1912");
    assert_eq!(ev("death").details[0].value, "stáří");
    assert!(
        josef
            .attributes
            .iter()
            .any(|a| a.kind == "email" && a.value == "josef@example.com")
    );
    assert!(
        josef
            .attributes
            .iter()
            .any(|a| a.kind == "custom1" && a.value == "172 cm")
    );
    assert_eq!(josef.notes[0].text, "První řádek\ndruhý řádek pokračuje");
    assert_eq!(josef.changed_at.as_deref(), Some("2020-01-02T10:11:12"));
    // portrét se vložil do rodokmenu
    let portrait = josef.person.portrait.expect("portrét");
    assert!(store.media_content(portrait).unwrap().is_some());

    let marie = store.person_card(id("Marie")).unwrap().unwrap();
    assert_eq!(marie.names[0].surname, "Dvořáková");
    assert_eq!(marie.names[1].surname, "Nová");
    assert!(!marie.person.living, "1 DEAT Y znamená zesnulou");
    assert!(marie.events.iter().all(|e| e.kind != "death"));
    let union = &marie.unions[0];
    assert_eq!(union.kind, "married");
    assert_eq!(union.events[0].date, "4.2.1878");
    // svědek zadaný odkazem: samostatný svědek propojený s osobou
    assert_eq!(union.events[0].details[0].kind, "witness");
    assert_eq!(union.events[0].details[0].person, Some(id("Anna")));
    assert_eq!(union.children.len(), 1);

    let anna = store.person_card(id("Anna")).unwrap().unwrap();
    assert_eq!(anna.names[0].surname, "Svobodová");
    assert_eq!(anna.names[1].surname, "Kmotrová");
    assert!(!anna.person.living, "narozena před více než 110 lety");

    let karel = store.person_card(id("Karel")).unwrap().unwrap();
    assert_eq!(karel.parents[0].relation, "adopted");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn keeps_identifiers_from_file() {
    let (store, _) = {
        let dir = temp_dir("ids");
        let path = dir.join("a.ged");
        std::fs::write(
            &path,
            "0 HEAD\n0 @CL15@ INDI\n1 NAME A /B/\n0 @X7@ INDI\n1 NAME C /D/\n1 REFN R-1\n0 TRLR\n",
        )
        .unwrap();
        gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap()
    };
    let mut ids: Vec<String> = store
        .person_summaries()
        .unwrap()
        .into_iter()
        .map(|p| p.ident)
        .collect();
    ids.sort();
    assert_eq!(ids, ["15", "R-1"]);
}

#[test]
fn rejects_non_gedcom() {
    let dir = temp_dir("bad");
    let path = dir.join("x.ged");
    std::fs::write(&path, "toto není GEDCOM").unwrap();
    assert!(gedcom::import_file(&path, &GedcomImportOptions::default()).is_err());
}

/// Bohatý rodokmen projde exportem do 5.5.1 i 7.0 a zpět beze ztráty.
#[test]
fn rich_tree_roundtrips_in_both_versions_and_gedzip() {
    let dir = temp_dir("rich");
    std::fs::write(dir.join("portret.jpg"), b"\xFF\xD8\xFFsynteticky obrazek").unwrap();
    let path = dir.join("rodina.ged");
    std::fs::write(&path, OTHER_PROGRAM).unwrap();
    let (store, _) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
    let expected = snapshot(&store);

    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let export = store
            .export_gedcom(&GedcomExportOptions {
                version,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(export.files.len(), 1, "portrét jako soubor");
        assert!(export.text.contains(if version == GedcomVersion::V70 {
            "2 VERS 7.0"
        } else {
            "1 CHAR UTF-8"
        }));
        // GEDCOM 7 začíná značkou BOM (Gramps jinak rozbije diakritiku), 5.5.1 ne
        assert_eq!(
            export.bytes().starts_with("\u{feff}".as_bytes()),
            version == GedcomVersion::V70
        );
        let ged = dir.join(format!("rodina-{version:?}.ged"));
        std::fs::write(&ged, export.bytes()).unwrap();
        let (plain, _) = gedcom::import_file(&ged, &GedcomImportOptions::default()).unwrap();
        same(&snapshot(&plain), &expected, &format!("{version:?} .ged"));
        // GEDZIP: GEDCOM i fotka v jednom souboru
        let gdz = dir.join(format!("rodina-{version:?}.gdz"));
        std::fs::write(&gdz, export.to_gedzip().unwrap()).unwrap();
        let (copy, report) = gedcom::import_file(&gdz, &GedcomImportOptions::default()).unwrap();
        assert!(
            report.warnings.is_empty(),
            "{version:?}: {:?}",
            report.warnings
        );
        same(&snapshot(&copy), &expected, &format!("{version:?}"));
        let p = copy
            .person_summaries()
            .unwrap()
            .into_iter()
            .find(|p| p.given == "Josef")
            .unwrap();
        let portrait = copy
            .person_card(p.id)
            .unwrap()
            .unwrap()
            .person
            .portrait
            .unwrap();
        assert_eq!(
            copy.media_content(portrait).unwrap().unwrap().data,
            b"\xFF\xD8\xFFsynteticky obrazek"
        );
    }
    std::fs::remove_dir_all(dir).ok();
}

/// Ochrana soukromí: u žijících jen jméno a vazby.
#[test]
fn private_living_hides_details() {
    let file = parse(
        b"0 HEAD\n0 @I1@ INDI\n1 NAME Petr /Mlad\xc3\xbd/\n1 SEX M\n1 BIRT\n2 DATE 1 JAN 2000\n2 PLAC Brno\n1 NOTE tajn\xc3\xa9\n0 TRLR\n",
    );
    let mut store = Store::in_memory().unwrap();
    store
        .import_gedcom(
            &file,
            "x",
            MediaSource::None,
            &GedcomImportOptions::default(),
        )
        .unwrap();
    let text = store
        .export_gedcom(&GedcomExportOptions {
            private_living: true,
            ..Default::default()
        })
        .unwrap()
        .text;
    assert!(text.contains("1 NAME Petr /Mladý/"));
    assert!(!text.contains("BIRT"));
    assert!(!text.contains("tajné"));
}

/// Dlouhé a víceřádkové texty a zavináče podle pravidel obou verzí.
#[test]
fn long_texts_and_at_signs() {
    let long = "x".repeat(500);
    let ged = format!(
        "0 HEAD\n0 @I1@ INDI\n1 NAME A /B/\n1 NOTE {long}\n2 CONT e-mail a@@b.cz\n2 CONT @@začátek\n0 TRLR\n"
    );
    let mut store = Store::in_memory().unwrap();
    store
        .import_gedcom(
            &parse(ged.as_bytes()),
            "x",
            MediaSource::None,
            &GedcomImportOptions::default(),
        )
        .unwrap();
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let text = store
            .export_gedcom(&GedcomExportOptions {
                version,
                ..Default::default()
            })
            .unwrap()
            .text;
        assert!(
            text.lines()
                .all(|l| l.chars().count() <= 255 || version == GedcomVersion::V70)
        );
        let mut copy = Store::in_memory().unwrap();
        copy.import_gedcom(
            &parse(text.as_bytes()),
            "x",
            MediaSource::None,
            &GedcomImportOptions::default(),
        )
        .unwrap();
        same(&snapshot(&copy), &snapshot(&store), &format!("{version:?}"));
    }
    let card = store.person_card(1).unwrap().unwrap();
    assert_eq!(
        card.notes[0].text,
        format!("{long}\ne-mail a@b.cz\n@začátek")
    );
}

/// Porovná dva stavy a ukáže místo první odchylky.
fn same(got: &str, expected: &str, label: &str) {
    if got == expected {
        return;
    }
    let i = got
        .bytes()
        .zip(expected.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    let i = got.floor_char_boundary(i.saturating_sub(120));
    let cut = |s: &str| s[i..].chars().take(300).collect::<String>();
    panic!(
        "{label}\nmáme:      …{}\nočekáváno: …{}",
        cut(got),
        cut(expected)
    );
}

/// Jen pro ruční ověření na skutečných rodokmenech (nikdy se necommitují):
/// `ATAVIA_REAL_DIR=/cesta cargo test --test gedcom -- --ignored`
/// Každý starý rodokmen ve složce převede, vyexportuje do GEDCOM a načte zpět.
#[test]
#[ignore]
fn real_files_roundtrip() {
    let Ok(dir) = std::env::var("ATAVIA_REAL_DIR") else {
        return;
    };
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !matches!(ext.as_str(), "rodz" | "rodx" | "rod") {
            continue;
        }
        let (store, _) = atavia_core::import_legacy_file(&path, None).unwrap();
        let expected = snapshot(&store);
        for version in [GedcomVersion::V551, GedcomVersion::V70] {
            let export = store
                .export_gedcom(&GedcomExportOptions {
                    version,
                    ..Default::default()
                })
                .unwrap();
            let file = parse(export.text.as_bytes());
            let files: std::collections::HashMap<String, Vec<u8>> =
                export.files.into_iter().collect();
            let mut copy = Store::in_memory().unwrap();
            let report = copy
                .import_gedcom(
                    &file,
                    "x",
                    MediaSource::Files(&files),
                    &GedcomImportOptions::default(),
                )
                .unwrap();
            println!(
                "{} {version:?}: {} osob, upozornění {:?}",
                path.file_name().unwrap().to_string_lossy().len(),
                report.people,
                report.warnings
            );
            // Ancestry 1 nezná hlavní událost; po převodu je hlavní první událost druhu
            // a v A1 mohla být osoba „žijící“ i s datem úmrtí; GEDCOM ji vrátí jako zemřelou
            let norm = |s: String| {
                s.replace("primary: true", "primary: false")
                    .replace("living: true", "living: false")
            };
            same(
                &norm(snapshot(&copy)),
                &norm(expected.clone()),
                &format!("{version:?}"),
            );
        }
    }
}

/// Souřadnice (MAP) a jiné názvy (TRAN) míst se načtou i zapíšou zpět.
#[test]
fn place_coordinates_and_other_names_roundtrip() {
    let dir = temp_dir("places");
    let path = dir.join("mista.ged");
    std::fs::write(
        &path,
        "0 HEAD
1 GEDC
2 VERS 7.0
0 @I1@ INDI
1 NAME Jan /Novák/
1 BIRT
2 DATE 1890
2 PLAC Brno
3 TRAN Brünn
4 LANG de
3 MAP
4 LATI N49.195
4 LONG E16.6068
1 DEAT
2 PLAC Brno
3 MAP
4 LATI N1
4 LONG E1
0 @I2@ INDI
1 NAME Eva /Nováková/
1 BIRT
2 PLAC Lisabon
3 _TRAN Lisboa
3 MAP
4 LATI N38.7167
4 LONG W9.1333
0 TRLR
",
    )
    .unwrap();
    let check = |s: &Store, label: &str| {
        let places = s.places_overview().unwrap();
        let get = |n: &str| &places.iter().find(|p| p.data.name == n).unwrap().data;
        let brno = get("Brno");
        // první souřadnice vyhrávají
        assert_eq!(
            (brno.lat, brno.lon),
            (Some(49.195), Some(16.6068)),
            "{label}"
        );
        assert_eq!(brno.names.len(), 1, "{label}");
        assert_eq!(
            (brno.names[0].name.as_str(), brno.names[0].lang.as_str()),
            ("Brünn", "de"),
            "{label}"
        );
        let lis = get("Lisabon");
        assert_eq!(
            (lis.lat, lis.lon),
            (Some(38.7167), Some(-9.1333)),
            "{label}"
        );
        assert_eq!(lis.names[0].name, "Lisboa", "{label}");
    };
    let (store, report) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    check(&store, "import");
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let export = store
            .export_gedcom(&GedcomExportOptions {
                version,
                ..Default::default()
            })
            .unwrap();
        assert!(export.text.contains("4 LONG W9.1333"), "{version:?}");
        assert!(export.text.contains(if version == GedcomVersion::V70 {
            "3 TRAN Brünn"
        } else {
            "3 _TRAN Brünn"
        }));
        let out = dir.join(format!("mista-{version:?}.ged"));
        std::fs::write(&out, &export.text).unwrap();
        let (copy, report) = gedcom::import_file(&out, &GedcomImportOptions::default()).unwrap();
        assert!(
            report.warnings.is_empty(),
            "{version:?}: {:?}",
            report.warnings
        );
        check(&copy, &format!("{version:?}"));
    }
    std::fs::remove_dir_all(dir).ok();
}

/// Rodné příjmení se v programu drží bez křestního jména, v GEDCOM je celé jméno.
#[test]
fn birth_surname_without_given_name() {
    let file = parse(
        "0 HEAD\n0 @I1@ INDI\n1 NAME Marie /Nováková/\n1 NAME Marie /Svobodová/\n2 TYPE birth\n1 SEX F\n0 TRLR\n"
            .as_bytes(),
    );
    let mut store = Store::in_memory().unwrap();
    store
        .import_gedcom(
            &file,
            "x",
            MediaSource::None,
            &GedcomImportOptions::default(),
        )
        .unwrap();
    let id = store.person_ids().unwrap()[0];
    let person = store.person(id).unwrap().unwrap();
    let birth = person
        .names
        .iter()
        .find(|n| n.kind == atavia_core::NameKind::Birth)
        .unwrap();
    assert_eq!(birth.surname, "Svobodová");
    assert_eq!(birth.given, "");
    let text = store
        .export_gedcom(&GedcomExportOptions::default())
        .unwrap()
        .text;
    assert!(text.contains("1 NAME Marie /Svobodová/"), "{text}");
}
