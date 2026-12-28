//! Záloha do složky: soubory srovnané po pramenech a osobách, GEDCOM s odkazy na ně,
//! opakovaná záloha přepíše jen změny a smaže jen své staré soubory.
//! Data jsou syntetická, soubory vznikají v kódu.

use std::path::{Path, PathBuf};

use atavia_core::gedcom::{self, GedcomExportOptions, GedcomImportOptions};
use atavia_core::media::NewMedia;
use atavia_core::sources::record::RecordTarget;
use atavia_core::sources::{Citation, SourceData};
use atavia_core::{EventData, Name, NameKind, PersonData, Sex, Store};

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("atavia-folder-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn person(given: &str, surname: &str, birth: &str, death: &str) -> PersonData {
    let mut events = vec![EventData {
        kind: "birth".into(),
        date: birth.into(),
        place: "Mirotice".into(),
        ..Default::default()
    }];
    if !death.is_empty() {
        events.push(EventData {
            kind: "death".into(),
            date: death.into(),
            ..Default::default()
        });
    }
    PersonData {
        sex: Some(Sex::Male),
        living: false,
        names: vec![Name {
            kind: NameKind::Primary,
            given: given.into(),
            surname: surname.into(),
            prefix_title: String::new(),
            suffix_title: String::new(),
        }],
        events,
        ..Default::default()
    }
}

fn media(s: &mut Store, dir: &Path, who: Option<i64>, file: &str, title: &str) -> i64 {
    let path = dir.join(file);
    std::fs::write(&path, format!("\u{FF}obsah {file}")).unwrap();
    s.add_media(
        who,
        &[NewMedia {
            path: path.to_string_lossy().into(),
            kind: "photo".into(),
            title: title.into(),
            year: String::new(),
            comment: String::new(),
            link: false,
            shrink: false,
            fit: false,
        }],
    )
    .unwrap()[0]
}

/// Jan s fotkou a výřezem z matriky u narození, Josef na společné fotce, soubor bez osoby.
fn sample(files: &Path) -> (Store, i64) {
    let mut s = Store::in_memory().unwrap();
    let jan = s
        .create_person(&person("Jan", "Novák", "3.3.1850", "1920"))
        .unwrap();
    let josef = s
        .create_person(&person("Josef", "Novák", "1852", ""))
        .unwrap();
    let src = s
        .create_source(&SourceData {
            title: "Matrika N Mirotice 1840–1860".into(),
            ..Default::default()
        })
        .unwrap();
    let birth = s.person_card(jan).unwrap().unwrap().events[0].id;
    let cut = media(&mut s, files, None, "vyrez.png", "Výřez");
    s.cite_with_media(jan, Some(birth), src, "fol. 12", cut)
        .unwrap();
    media(&mut s, files, Some(jan), "jan.jpg", "Portrét Jana");
    let group = media(&mut s, files, Some(jan), "spolu.jpg", "Bratři");
    s.assign_media(&[group], &[josef]).unwrap();
    media(&mut s, files, None, "nic.pdf", "Nevím čí");
    (s, jan)
}

fn read(dir: &Path, rel: &str) -> String {
    String::from_utf8_lossy(&std::fs::read(dir.join(rel)).unwrap_or_default()).into_owned()
}

#[test]
fn backup_folder_layout_and_reexport() {
    let files = temp_dir("src");
    let out = temp_dir("out");
    let (mut s, jan) = sample(&files);

    let r = s.export_folder(&out, "Novákovi").unwrap();
    assert_eq!(r.people, 2);
    assert!(r.missing.is_empty());
    // výřez z matriky po pramenech, pojmenovaný podle osoby, události a strany
    let cut = "Prameny/Matrika N Mirotice 1840–1860/Novák Jan – narození 1850 – fol. 12.png";
    assert!(read(&out, cut).contains("vyrez.png"), "{cut}");
    // fotky po osobách, společná fotka u obou
    assert!(read(&out, "Osoby/Novák Jan (1850–1920)/Portrét Jana.jpg").contains("jan.jpg"));
    assert!(read(&out, "Osoby/Novák Jan (1850–1920)/Bratři.jpg").contains("spolu.jpg"));
    assert!(read(&out, "Osoby/Novák Josef (1852–)/Bratři.jpg").contains("spolu.jpg"));
    assert!(read(&out, "Ostatní soubory/Nevím čí.pdf").contains("nic.pdf"));
    assert_eq!(r.media_files, 5);
    // GEDCOM odkazuje na uložené soubory, tabulky a popis jsou vedle
    let ged = read(&out, "Novákovi.ged");
    assert!(ged.contains(&format!("1 FILE {cut}")), "{ged}");
    assert!(read(&out, "osoby.csv").contains("Josef"));
    assert!(read(&out, "citace pramenů.csv").contains("fol. 12"));
    assert!(read(&out, "soubory.csv").contains("Nevím čí"));
    assert!(read(&out, "Co je v této složce.txt").contains("Novákovi.ged"));
    let copy = Store::open(out.join("Novákovi.atavia")).unwrap();
    assert_eq!(copy.stats().unwrap().people, 2);
    drop(copy);

    // GEDCOM ze zálohy jde načíst i se všemi soubory
    let (back, _) =
        gedcom::import_file(out.join("Novákovi.ged"), &GedcomImportOptions::default()).unwrap();
    assert_eq!(back.stats().unwrap().media, 4);

    // cizí soubor ve složce zůstane; beze změn se nepřepíše nic
    std::fs::write(out.join("moje poznámky.txt"), "nechat").unwrap();
    let r = s.export_folder(&out, "Novákovi").unwrap();
    assert_eq!((r.written, r.removed), (0, 0));

    // jiný den: datum v hlavičce GEDCOM se kvůli záloze beze změn nepřepisuje
    let ged = out.join("Novákovi.ged");
    let text = std::fs::read_to_string(&ged).unwrap();
    let date = text.lines().find(|l| l.starts_with("1 DATE ")).unwrap();
    let older = text.replacen(date, "1 DATE 1 JAN 2020", 1);
    std::fs::write(&ged, &older).unwrap();
    assert_eq!(s.export_folder(&out, "Novákovi").unwrap().written, 0);
    assert_eq!(std::fs::read_to_string(&ged).unwrap(), older);
    // skutečná změna se zapíše i s novým datem
    std::fs::write(&ged, older.replace("Mirotice", "Jinde")).unwrap();
    assert_eq!(s.export_folder(&out, "Novákovi").unwrap().written, 1);
    assert_eq!(std::fs::read_to_string(&ged).unwrap(), text);

    // přejmenovaná osoba: nová složka, stará zmizí
    s.update_person(jan, &person("Johann", "Novák", "3.3.1850", "1920"))
        .unwrap();
    let r = s.export_folder(&out, "Novákovi").unwrap();
    assert!(r.removed >= 2, "{r:?}");
    assert!(!out.join("Osoby/Novák Jan (1850–1920)").exists());
    assert!(
        out.join("Osoby/Novák Johann (1850–1920)/Bratři.jpg")
            .is_file()
    );
    assert_eq!(read(&out, "moje poznámky.txt"), "nechat");

    // do složky s cizími soubory (bez dřívější zálohy) jde záloha do podsložky
    let busy = temp_dir("busy");
    std::fs::write(busy.join("dokument.txt"), "x").unwrap();
    let target = atavia_core::folder_export::target_dir(&busy, "Novákovi");
    assert_eq!(target, busy.join("Novákovi – záloha"));
    assert_eq!(
        atavia_core::folder_export::target_dir(&out, "Novákovi"),
        out
    );
    let empty = temp_dir("empty");
    assert_eq!(atavia_core::folder_export::target_dir(&empty, "x"), empty);

    for d in [files, out, busy, empty] {
        std::fs::remove_dir_all(d).ok();
    }
}

/// Běžný export GEDCOM ukládá soubory také srovnané (každý jen jednou), u ochrany
/// soukromí žijících ale bez jmen v cestách.
#[test]
fn gedcom_export_sorts_files_into_folders() {
    let files = temp_dir("ged");
    let (s, _) = sample(&files);
    let export = s
        .export_gedcom(&GedcomExportOptions {
            media_dir: "soubory".into(),
            ..Default::default()
        })
        .unwrap();
    let mut paths: Vec<&str> = export.files.iter().map(|(p, _)| p.as_str()).collect();
    paths.sort();
    assert_eq!(
        paths,
        [
            "soubory/Osoby/Novák Jan (1850–1920)/Bratři.jpg",
            "soubory/Osoby/Novák Jan (1850–1920)/Portrét Jana.jpg",
            "soubory/Ostatní soubory/Nevím čí.pdf",
            "soubory/Prameny/Matrika N Mirotice 1840–1860/Novák Jan – narození 1850 – fol. 12.png",
        ]
    );
    let private = s
        .export_gedcom(&GedcomExportOptions {
            media_dir: "soubory".into(),
            private_living: true,
            ..Default::default()
        })
        .unwrap();
    assert!(private.files.iter().all(|(p, _)| !p.contains("Osoby")));
    std::fs::remove_dir_all(files).ok();
}

/// Záloha na pozadí jde z kopie souboru: kopie má všechno a složka se pozná jako záloha.
#[test]
fn export_from_copy_of_open_tree() {
    for password in [None, Some("tajné")] {
        let dir = temp_dir(if password.is_some() {
            "kopie-heslo"
        } else {
            "kopie"
        });
        let (s, _) = sample(&dir);
        let file = dir.join("Rod.atavia");
        s.save_as(&file).unwrap();
        let mut open = Store::open(&file).unwrap();
        open.set_password(Some(&file), password).unwrap();

        let copy = dir.join("kopie.atavia");
        atavia_core::safety::copy_tree_file(&file, password, &copy).unwrap();
        // otevřený rodokmen se dá dál upravovat a kopie se tím nezmění
        open.create_person(&person("Pozdní", "Novák", "1900", ""))
            .unwrap();

        let out = dir.join("záloha");
        assert!(!atavia_core::folder_export::has_backup(&out));
        let report = Store::open_with_password(&copy, password)
            .unwrap()
            .export_folder(&out, "Rod")
            .unwrap();
        assert!(atavia_core::folder_export::has_backup(&out));
        assert_eq!(report.people, 2);
        // druhá záloha beze změny nezapíše nic, ani kopii rodokmenu (zaheslovaná je pokaždé
        // jinak zašifrovaná)
        std::fs::remove_file(&copy).unwrap();
        atavia_core::safety::copy_tree_file(&file, password, &copy).unwrap();
        let s2 = Store::open_with_password(&copy, password).unwrap();
        let again = s2.export_folder(&out, "Rod").unwrap();
        // pozdní osoba změnila rodokmen, GEDCOM a tabulku osob
        assert_eq!(again.written, 3);
        let third = s2.export_folder(&out, "Rod").unwrap();
        assert_eq!(third.written, usize::from(password.is_some()));
        drop(s2);
        std::fs::remove_file(&copy).unwrap();
        atavia_core::safety::copy_tree_file(&file, password, &copy).unwrap();
        let fresh_copy = Store::open_with_password(&copy, password)
            .unwrap()
            .export_folder(&out, "Rod")
            .unwrap();
        assert_eq!(fresh_copy.written, usize::from(password.is_some()));
        assert_eq!(
            report.media_files,
            s.export_folder(&dir.join("přímo"), "Rod")
                .unwrap()
                .media_files
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Zápis u víc událostí: snímek je v záloze jednou, pojmenovaný podle hlavní události.
#[test]
fn shared_record_is_saved_once_under_its_main_event() {
    let files = temp_dir("shared-src");
    let out = temp_dir("shared-out");
    let mut s = Store::in_memory().unwrap();
    let jan = s
        .create_person(&person("Jan", "Novák", "okolo 1754", "1826"))
        .unwrap();
    let book = s
        .create_source(&SourceData {
            title: "Matrika NOZ".into(),
            ..Default::default()
        })
        .unwrap();
    let image = media(&mut s, &files, None, "strana.png", "Strana");
    let id = |s: &Store, at: usize| s.person_card(jan).unwrap().unwrap().events[at].id;
    let (birth, death) = (id(&s, 0), id(&s, 1));
    s.cite_with_media(jan, Some(death), book, "str. 47", image)
        .unwrap();
    let names = |s: &Store| {
        s.export_folder(&out, "Novákovi").unwrap();
        let mut list: Vec<String> = std::fs::read_dir(out.join("Prameny/Matrika NOZ"))
            .unwrap()
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .collect();
        list.sort();
        list
    };
    let (by_death, by_birth) = (
        ["Novák Jan – úmrtí 1826 – str. 47.png"],
        ["Novák Jan – narození 1754 – str. 47.png"],
    );
    assert_eq!(names(&s), by_death);

    // připojení k dřívější události název nezmění
    let record = |s: &Store| {
        let card = s.person_card(jan).unwrap().unwrap();
        card.events[1].citations[0].clone()
    };
    let c: Citation = record(&s);
    s.save_record(&Citation {
        link: vec![RecordTarget {
            event: Some(birth),
            person: None,
        }],
        ..c
    })
    .unwrap();
    assert_eq!(names(&s), by_death);
    let path = format!("Prameny/Matrika NOZ/{}", by_death[0]);
    assert!(read(&out, "Novákovi.ged").contains(&format!("1 FILE {path}")));
    // v tabulce je soubor u obou událostí, dřívější je první
    let table = read(&out, "citace pramenů.csv");
    let rows: Vec<&str> = table.lines().filter(|l| l.contains(&path)).collect();
    assert_eq!(rows.len(), 2, "{table}");
    assert!(rows[0].contains("1754"));

    // jiná volba snímek přejmenuje a starý smaže
    let c = record(&s);
    s.save_record(&Citation {
        main: false,
        main_at: Some(birth),
        ..c
    })
    .unwrap();
    assert_eq!(names(&s), by_birth);
    for d in [files, out] {
        std::fs::remove_dir_all(d).ok();
    }
}
