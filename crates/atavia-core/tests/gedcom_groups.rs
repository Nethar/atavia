//! Export GEDCOM jen pro vybrané skupiny osob: v souboru nesmí zůstat nic o ostatních.
//! Data jsou syntetická, soubory vznikají v kódu.

use atavia_core::gedcom::{self, GedcomExportOptions, GedcomImportOptions, GedcomVersion};
use atavia_core::web::Selection;

// Jan (Větev) a Marie (Větev, Skrytí) mají syna Petra (Větev); Janův otec Karel, jeho kmotr
// Tomáš a Petrova manželka Eva ve skupině nejsou.
const FILE: &str = "0 HEAD
1 GEDC
2 VERS 5.5.1
1 CHAR UTF-8
0 @I1@ INDI
1 NAME Jan /Novák/
1 BIRT
2 DATE 1 MAY 1850
2 ASSO @I5@
3 RELA godparent
2 SOUR @S1@
3 PAGE 11
3 OBJE @O1@
1 _GROUP Větev
1 FAMC @F1@
1 FAMS @F2@
0 @I2@ INDI
1 NAME Marie /Malá/
1 _GROUP Větev
1 _GROUP Skrytí
1 FAMS @F2@
0 @I3@ INDI
1 NAME Petr /Novák/
1 _GROUP Větev
1 FAMC @F2@
1 FAMS @F3@
0 @I4@ INDI
1 NAME Karel /Tajný/
1 OBJE @O3@
1 DEAT
2 DATE 2 JUN 1890
2 PLAC Tajnov
2 SOUR @S2@
3 PAGE 22
3 OBJE @O2@
1 FAMS @F1@
0 @I5@ INDI
1 NAME Tomáš /Kmotr/
0 @I6@ INDI
1 NAME Eva /Cizí/
1 FAMS @F3@
0 @F1@ FAM
1 HUSB @I4@
1 CHIL @I1@
0 @F2@ FAM
1 HUSB @I1@
1 WIFE @I2@
1 CHIL @I3@
0 @F3@ FAM
1 HUSB @I3@
1 WIFE @I6@
1 MARR
2 DATE 3 JUL 1901
0 @S1@ SOUR
1 TITL Matrika větve
0 @S2@ SOUR
1 TITL Matrika cizích
0 @O1@ OBJE
1 FILE jan.jpg
2 FORM jpg
0 @O2@ OBJE
1 FILE karel.jpg
2 FORM jpg
0 @O3@ OBJE
1 FILE portret.jpg
2 FORM jpg
0 @O4@ OBJE
1 FILE volny.jpg
2 FORM jpg
0 TRLR
";

fn only(groups: &[&str], hide: &[&str]) -> Selection {
    let list = |x: &[&str]| x.iter().map(|g| g.to_string()).collect();
    Selection {
        groups_only: list(groups),
        groups_hide: list(hide),
    }
}

#[test]
fn only_selected_groups_are_exported() {
    let dir = std::env::temp_dir().join(format!("atavia-gedcom-groups-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["jan", "karel", "portret", "volny"] {
        let data = [b"\xFF\xD8\xFF", name.as_bytes()].concat();
        std::fs::write(dir.join(format!("{name}.jpg")), data).unwrap();
    }
    let path = dir.join("rodina.ged");
    std::fs::write(&path, FILE).unwrap();
    let (store, _) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
    let before = store.stats().unwrap();
    assert_eq!((before.people, before.media), (6, 4));

    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        let export = |selection| {
            store.export_gedcom(&GedcomExportOptions {
                version,
                selection,
                ..Default::default()
            })
        };
        let all = export(Selection::default()).unwrap();
        assert_eq!((all.people, all.families, all.files.len()), (6, 3, 4));

        let part = export(only(&["Větev"], &[])).unwrap();
        // svazek s Karlem ani s Evou nezůstane, soubor má jen snímek Janova narození
        assert_eq!((part.people, part.families, part.files.len()), (3, 1, 1));
        assert!(part.files[0].1.ends_with(b"jan"), "{}", part.files[0].0);
        assert!(part.text.contains("Matrika větve"));
        for word in ["Karel", "Tajn", "Eva", "Cizí", "cizích", "1901", "volny"] {
            assert!(!part.text.contains(word), "{version:?}: zůstalo {word}");
        }
        // každý odkaz vede na záznam, který v souboru je
        let records: Vec<&str> = part
            .text
            .lines()
            .filter_map(|l| l.strip_prefix("0 @"))
            .filter_map(|l| l.split('@').next())
            .collect();
        for line in part.text.lines().filter(|l| !l.starts_with("0 ")) {
            let Some(id) = line.split(' ').nth(2).and_then(|v| v.strip_prefix('@')) else {
                continue;
            };
            let id = id.trim_end_matches('@');
            assert!(id == "VOID" || records.contains(&id), "{version:?}: {line}");
        }

        // čísla zůstávají, aby soubor při spojení patřil k původnímu rodokmenu
        let uids = |text: &str| -> Vec<String> {
            text.lines()
                .filter(|l| l.contains("UID ") || l.starts_with("1 _TREE"))
                .map(str::to_string)
                .collect()
        };
        let full = uids(&all.text);
        assert!(uids(&part.text).iter().all(|u| full.contains(u)));

        let without = export(only(&["Větev"], &["Skrytí"])).unwrap();
        assert_eq!(without.people, 2);
        assert!(!without.text.contains("Marie"));
        assert_eq!(export(only(&[], &["Skrytí"])).unwrap().people, 5);
        assert!(export(only(&["Neexistuje"], &[])).is_err());
    }
    // rodokmen se exportem nezmění
    assert_eq!(store.stats().unwrap(), before);
    std::fs::remove_dir_all(dir).ok();
}

/// „Nový rodokmen z vybraných osob“: prameny, snímky ani historie změn ostatních osob
/// nezůstanou v rodokmenu ani v uloženém souboru.
#[test]
fn extracted_tree_has_nothing_about_others() {
    let dir = std::env::temp_dir().join(format!("atavia-extract-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["jan", "karel", "portret", "volny"] {
        let data = [b"\xFF\xD8\xFFsnimek-", name.as_bytes()].concat();
        std::fs::write(dir.join(format!("{name}.jpg")), data).unwrap();
    }
    let path = dir.join("rodina.ged");
    std::fs::write(&path, FILE).unwrap();
    let (mut store, _) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
    let id = |s: &atavia_core::Store, given: &str| {
        let people = s.person_summaries().unwrap();
        people.iter().find(|p| p.given == given).unwrap().id
    };
    let (jan, eva) = (id(&store, "Jan"), id(&store, "Eva"));
    store.delete_persons(&[eva]).unwrap();
    assert!(store.history_state().undo.is_some());

    let part = store.extract(&[jan]).unwrap();
    let titles: Vec<String> = part
        .sources()
        .unwrap()
        .into_iter()
        .map(|s| s.data.title)
        .collect();
    assert_eq!(titles, ["Matrika větve"]);
    assert_eq!(part.stats().unwrap().media, 1);
    assert!(part.history_list().earlier.is_empty());

    let saved = dir.join("vetev.atavia");
    part.save_as(&saved).unwrap();
    let bytes = std::fs::read(&saved).unwrap();
    let has = |text: &str| bytes.windows(text.len()).any(|w| w == text.as_bytes());
    assert!(has("snimek-jan") && has("Matrika větve"));
    for other in ["snimek-karel", "snimek-portret", "Matrika cizích", "Cizí"] {
        assert!(!has(other), "v souboru zůstalo {other}");
    }
    // původní rodokmen se nemění
    assert_eq!(store.sources().unwrap().len(), 2);
    assert_eq!(store.stats().unwrap().media, 4);
    std::fs::remove_dir_all(dir).ok();
}
