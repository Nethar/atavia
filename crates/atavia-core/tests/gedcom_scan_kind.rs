//! GEDCOM: obrázek u zápisu z pramene je dokument, neuvádí-li soubor jeho druh.
//! Data jsou syntetická, soubory vznikají v kódu.

use atavia_core::gedcom::{self, GedcomImportOptions};

#[test]
fn image_of_a_record_is_a_document() {
    let dir = std::env::temp_dir().join(format!("atavia-scan-kind-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["strana", "fotka", "obojí", "jan"] {
        let data = format!("\u{1}{name}");
        std::fs::write(dir.join(format!("{name}.jpg")), data).unwrap();
    }
    let path = dir.join("rodina.ged");
    std::fs::write(
        &path,
        "0 HEAD
1 SOUR SKRIPT
1 GEDC
2 VERS 5.5.1
1 CHAR UTF-8
0 @I1@ INDI
1 NAME Jan /Zkušební/
1 BIRT
2 DATE 1850
2 SOUR @S1@
3 PAGE 5
3 OBJE
4 FILE strana.jpg
4 TITL strana
3 OBJE
4 FILE fotka.jpg
5 FORM jpg
6 TYPE photo
4 TITL fotka
3 OBJE
4 FILE obojí.jpg
4 TITL obojí
1 OBJE
2 FILE obojí.jpg
1 OBJE
2 FILE jan.jpg
2 TITL jan
0 @S1@ SOUR
1 TITL Matrika Tábor
0 TRLR
",
    )
    .unwrap();
    let (store, _) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
    let mut kinds: Vec<(String, String)> = store
        .all_media()
        .unwrap()
        .into_iter()
        .map(|m| (m.title, m.kind))
        .collect();
    kinds.sort();
    let expected = [
        ("fotka", "photo"),
        ("jan", "photo"),
        ("obojí", "photo"),
        ("strana", "document"),
    ];
    assert_eq!(kinds, expected.map(|(t, k)| (t.into(), k.into())));
    std::fs::remove_dir_all(dir).ok();
}
