//! Neověřený otec nebo matka (syntetická data).

use std::collections::HashMap;

use atavia_core::gedcom::{self, GedcomExportOptions, GedcomImportOptions, GedcomVersion};
use atavia_core::media::merge::MergePairs;
use atavia_core::{
    ChildRelation, Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store,
};

fn person(given: &str, sex: Sex) -> PersonData {
    PersonData {
        sex: Some(sex),
        living: true,
        names: vec![Name {
            given: given.into(),
            surname: "Zkušební".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn add(s: &mut Store, anchor: i64, rel: Relative, given: &str, sex: Sex) -> i64 {
    s.add_relative(anchor, rel, &RelativeSource::New(person(given, sex)))
        .unwrap()
}

struct Family {
    store: Store,
    petr: i64,
    pavel: i64,
    jan: i64,
    marie: i64,
}

/// Petr a jeho bratr Pavel, otec Jan, matka Marie.
fn family() -> Family {
    let mut store = Store::in_memory().unwrap();
    let petr = store.create_person(&person("Petr", Sex::Male)).unwrap();
    let jan = add(&mut store, petr, Relative::Parent, "Jan", Sex::Male);
    let marie = add(&mut store, petr, Relative::Parent, "Marie", Sex::Female);
    let pavel = add(&mut store, petr, Relative::Sibling, "Pavel", Sex::Male);
    Family {
        store,
        petr,
        pavel,
        jan,
        marie,
    }
}

/// Neověřený otec a matka v první rodině rodičů.
fn marks(s: &Store, id: i64) -> (bool, bool) {
    let card = s.person_card(id).unwrap().unwrap();
    let f = &card.parents[0];
    (f.father_unverified, f.mother_unverified)
}

fn by_name(s: &Store, given: &str) -> i64 {
    s.person_summaries()
        .unwrap()
        .into_iter()
        .find(|p| p.given == given)
        .unwrap()
        .id
}

fn text(s: &Store, version: GedcomVersion, private_living: bool) -> String {
    let export = s
        .export_gedcom(&GedcomExportOptions {
            version,
            private_living,
            ..Default::default()
        })
        .unwrap();
    String::from_utf8(export.bytes().to_vec()).unwrap()
}

fn import(text: &str) -> Store {
    let dir = std::env::temp_dir().join(format!(
        "atavia-neovereny-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("t.ged");
    std::fs::write(&path, text).unwrap();
    let store = gedcom::import_file(&path, &GedcomImportOptions::default())
        .unwrap()
        .0;
    std::fs::remove_dir_all(&dir).unwrap();
    store
}

#[test]
fn each_parent_is_marked_alone_and_only_for_the_child() {
    let mut f = family();
    let s = &mut f.store;
    s.set_parent_unverified(f.petr, f.jan, true).unwrap();
    assert_eq!(marks(s, f.petr), (true, false));
    assert_eq!(marks(s, f.pavel), (false, false));
    s.set_parent_unverified(f.petr, f.marie, true).unwrap();
    assert_eq!(marks(s, f.petr), (true, true));
    s.undo().unwrap();
    assert_eq!(marks(s, f.petr), (true, false));
    s.set_parent_unverified(f.petr, f.jan, false).unwrap();
    assert_eq!(marks(s, f.petr), (false, false));
    s.undo().unwrap();
    assert_eq!(marks(s, f.petr), (true, false));
    // kdo není rodičem, označit nejde
    assert!(s.set_parent_unverified(f.petr, f.pavel, true).is_err());
}

#[test]
fn mark_stays_with_the_relation_and_goes_with_the_parent() {
    let mut f = family();
    let s = &mut f.store;
    s.set_parent_unverified(f.petr, f.jan, true).unwrap();
    let fam = s.person_card(f.petr).unwrap().unwrap().parents[0].family_id;
    s.set_child_relation(f.petr, fam, f.jan, ChildRelation::Adopted)
        .unwrap();
    assert_eq!(marks(s, f.petr), (true, false));

    // odpojený a znovu připojený otec už označený není; Zpět značku vrátí
    s.remove_parent_of(f.petr, fam, f.jan).unwrap();
    s.add_relative(f.petr, Relative::Parent, &RelativeSource::Existing(f.jan))
        .unwrap();
    assert_eq!(marks(s, f.petr), (false, false));
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(marks(s, f.petr), (true, false));

    s.delete_person(f.jan).unwrap();
    assert_eq!(marks(s, f.petr), (false, false));
}

#[test]
fn gedcom_keeps_which_parent_is_unverified() {
    let mut f = family();
    for (jan, marie, tag) in [
        (true, false, "HUSB"),
        (false, true, "WIFE"),
        (true, true, "BOTH"),
    ] {
        let s = &mut f.store;
        s.set_parent_unverified(f.petr, f.jan, jan).unwrap();
        s.set_parent_unverified(f.petr, f.marie, marie).unwrap();
        for (version, stat) in [
            (GedcomVersion::V551, "challenged"),
            (GedcomVersion::V70, "CHALLENGED"),
        ] {
            let ged = text(s, version, false);
            assert_eq!(ged.matches(&format!("2 STAT {stat}")).count(), 1, "{ged}");
            assert!(ged.contains(&format!("2 _UNVERIFIED {tag}")), "{ged}");
            let copy = import(&ged);
            assert_eq!(marks(&copy, by_name(&copy, "Petr")), (jan, marie));
            assert_eq!(marks(&copy, by_name(&copy, "Pavel")), (false, false));
        }
        // žijící skryté kvůli soukromí
        assert!(!text(s, GedcomVersion::V551, true).contains("challenged"));
    }
}

#[test]
fn status_from_other_programs_means_both_parents() {
    let ged = |stat: &str| {
        format!(
            "0 HEAD\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n\
             0 @I1@ INDI\n1 NAME Petr /Zkušební/\n1 FAMC @F1@\n2 STAT {stat}\n\
             0 @I2@ INDI\n1 NAME Jan /Zkušební/\n1 SEX M\n1 FAMS @F1@\n\
             0 @I3@ INDI\n1 NAME Marie /Zkušební/\n1 SEX F\n1 FAMS @F1@\n\
             0 @F1@ FAM\n1 HUSB @I2@\n1 WIFE @I3@\n1 CHIL @I1@\n0 TRLR\n"
        )
    };
    let s = import(&ged("Challenged"));
    assert_eq!(marks(&s, by_name(&s, "Petr")), (true, true));
    let s = import(&ged("proven"));
    assert_eq!(marks(&s, by_name(&s, "Petr")), (false, false));
}

#[test]
fn merging_trees_brings_marks_of_new_parents_only() {
    // Vzniká první: spojení přebírá starší datum založení osoby, takže kdyby druhý rodokmen
    // vznikl o vteřinu dřív, byla by to změna.
    let mut f = family();
    let mut other = family();
    other
        .store
        .set_parent_unverified(other.petr, other.jan, true)
        .unwrap();
    let merge = |s: &mut Store, pairs: MergePairs| {
        s.merge_from(&other.store, &pairs, &HashMap::new(), "zkouška")
            .unwrap()
    };

    // rodokmen jen s Petrem: rodiče přibudou i se značkou
    let mut s = Store::in_memory().unwrap();
    let petr = s.create_person(&person("Petr", Sex::Male)).unwrap();
    merge(&mut s, [(other.petr, petr)].into_iter().collect());
    assert_eq!(marks(&s, petr), (true, false));

    // rodokmen s toutéž rodinou bez značky: nic se nezmění
    let pairs = [
        (other.petr, f.petr),
        (other.pavel, f.pavel),
        (other.jan, f.jan),
        (other.marie, f.marie),
    ];
    let pairs: MergePairs = pairs.into_iter().collect();
    let report = merge(&mut f.store, pairs);
    assert_eq!(marks(&f.store, f.petr), (false, false));
    assert!(!report.changed);
}

#[test]
fn merging_persons_keeps_the_mark() {
    // dvojník má neověřeného otce, ponechaná osoba rodiče nemá
    let mut f = family();
    let s = &mut f.store;
    s.set_parent_unverified(f.petr, f.jan, true).unwrap();
    let keep = s.create_person(&person("Petr", Sex::Male)).unwrap();
    s.merge_persons(keep, f.petr, &HashMap::new()).unwrap();
    assert_eq!(marks(s, keep), (true, false));

    // sourozenec s týmiž ověřenými rodiči: značka se nepřenese
    let mut f = family();
    let s = &mut f.store;
    s.set_parent_unverified(f.petr, f.jan, true).unwrap();
    s.merge_persons(f.pavel, f.petr, &HashMap::new()).unwrap();
    assert_eq!(marks(s, f.pavel), (false, false));
}

#[test]
fn file_from_an_older_version_opens_and_can_be_marked() {
    let path = std::env::temp_dir().join(format!("atavia-neovereny-{}.atavia", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let f = family();
    f.store.save_as(&path).unwrap();
    drop(f.store);
    let version = |c: &rusqlite::Connection| -> i64 {
        c.query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap()
    };
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch("DROP TABLE parent_unverified").unwrap();
    let before = version(&conn);
    drop(conn);
    let mut s = Store::open(&path).unwrap();
    assert_eq!(marks(&s, f.petr), (false, false));
    s.set_parent_unverified(f.petr, f.marie, true).unwrap();
    assert_eq!(marks(&s, f.petr), (false, true));
    drop(s);
    assert_eq!(version(&rusqlite::Connection::open(&path).unwrap()), before);
    std::fs::remove_file(&path).unwrap();
}
