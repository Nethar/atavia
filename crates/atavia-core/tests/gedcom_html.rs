//! GEDCOM: poznámky uložené jiným programem v HTML se načtou jako čistý text.
//! Data jsou syntetická, soubory vznikají v kódu.

use atavia_core::gedcom::{self, GedcomImportOptions};

const BODY: &str = "0 @I1@ INDI
1 NAME Jan /Novák/
1 NOTE <p>Narozen v&nbsp;Brně.</p><p>Druhý odsta
2 CONC vec<br>nový ř&aacu
2 CONC te;dek</p>
1 NOTE @N1@
1 NOTE Novák & syn, 3 < 5
1 BIRT
2 DATE 1900
2 NOTE <b>U&nbsp;kostela</b>
0 @N1@ NOTE <div>první</div>
1 CONT <div>druhý</div>
0 TRLR
";

fn import(program: &str) -> (Vec<String>, String) {
    let path =
        std::env::temp_dir().join(format!("atavia-html-{program}-{}.ged", std::process::id()));
    let head = format!("0 HEAD\n1 SOUR {program}\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n");
    std::fs::write(&path, head + BODY).unwrap();
    let (store, _) = gedcom::import_file(&path, &GedcomImportOptions::default()).unwrap();
    std::fs::remove_file(&path).ok();
    let id = store.person_summaries().unwrap()[0].id;
    let card = store.person_card(id).unwrap().unwrap();
    let birth = card.events.iter().find(|e| e.kind == "birth").unwrap();
    (
        card.notes.iter().map(|n| n.text.clone()).collect(),
        birth.description.clone(),
    )
}

#[test]
fn html_notes_become_plain_text() {
    let (notes, birth) = import("MYHERITAGE");
    let all = notes.join("\n--\n");
    let first = "Narozen v Brně.\n\nDruhý odstavec\nnový řádek";
    assert!(all.contains(first), "{all}");
    assert!(all.contains("první\ndruhý"), "{all}");
    assert!(all.contains("Novák & syn, 3 < 5"), "{all}");
    assert_eq!(birth, "U kostela");
}

#[test]
fn own_export_is_not_changed() {
    let (notes, birth) = import("ATAVIA");
    assert!(notes.join("\n").contains("<p>Narozen v&nbsp;Brně.</p>"));
    assert_eq!(birth, "<b>U&nbsp;kostela</b>");
}
