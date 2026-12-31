//! GEDCOM bez údaje o příjmení po sňatku: jediné příjmení vdané ženy je rodné.
//! Data jsou syntetická, soubory vznikají v kódu.

use std::sync::atomic::{AtomicUsize, Ordering};

use atavia_core::Store;
use atavia_core::gedcom::{self, GedcomImportOptions};
use atavia_core::media::merge::{MatchOptions, MergePairs, load_other};
use atavia_core::model::NameKind;

static N: AtomicUsize = AtomicUsize::new(0);

fn write(source: &str, records: &str) -> std::path::PathBuf {
    let n = N.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("atavia-maiden-{}-{n}.ged", std::process::id()));
    let head = format!("0 HEAD\n1 SOUR {source}\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n");
    std::fs::write(&path, format!("{head}{records}0 TRLR\n")).unwrap();
    path
}

fn load(source: &str, records: &str, opts: &GedcomImportOptions) -> (Store, Vec<String>) {
    let path = write(source, records);
    let (store, report) = gedcom::import_file(&path, opts).unwrap();
    std::fs::remove_file(path).ok();
    (store, report.warnings)
}

fn on() -> GedcomImportOptions {
    GedcomImportOptions {
        married_surnames: true,
        ..Default::default()
    }
}

/// Příjmení a rodné příjmení osoby s daným křestním jménem.
fn surnames(store: &Store, given: &str) -> (String, String) {
    for id in store.person_ids().unwrap() {
        let names = store.person_card(id).unwrap().unwrap().names;
        if names[0].given == given {
            let birth = names.iter().find(|n| n.kind == NameKind::Birth);
            assert_eq!(names[0].kind, NameKind::Primary);
            return (
                names[0].surname.clone(),
                birth.map(|n| n.surname.clone()).unwrap_or_default(),
            );
        }
    }
    panic!("{given} v rodokmenu není");
}

fn pair(primary: &str, birth: &str) -> (String, String) {
    (primary.into(), birth.into())
}

fn person(id: &str, name: &str, sex: &str, more: &str) -> String {
    format!("0 @{id}@ INDI\n1 NAME {name}\n{more}1 SEX {sex}\n")
}

fn family(id: &str, man: &str, woman: &str, more: &str) -> String {
    format!("0 @{id}@ FAM\n1 HUSB @{man}@\n1 WIFE @{woman}@\n{more}")
}

#[test]
fn only_surname_of_a_wife_is_her_birth_surname() {
    let records = [
        person("I1", "Jan /Novák/", "M", ""),
        person("I2", "Marie /Dvořáková/", "F", ""),
        person("I3", "Eva /Nováková/", "F", ""),
        person("I4", "Karel /Veselý/", "M", ""),
        person("I5", "Anna /Malá/", "F", ""),
        person("I6", "Petr //", "M", ""),
        person("I7", "Olga /Tichá/", "F", ""),
        family("F1", "I1", "I2", "1 MARR\n2 DATE 1900\n1 CHIL @I3@\n"),
        // bez sňatku
        family("F2", "I4", "I5", ""),
        // manžel bez příjmení
        family("F3", "I6", "I7", "1 MARR Y\n"),
    ]
    .concat();
    let (store, warnings) = load("JINY", &records, &on());
    assert_eq!(surnames(&store, "Marie"), pair("Nováková", "Dvořáková"));
    assert_eq!(surnames(&store, "Eva"), pair("Nováková", ""));
    assert_eq!(surnames(&store, "Anna"), pair("Malá", ""));
    assert_eq!(surnames(&store, "Olga"), pair("Tichá", ""));
    assert_eq!(surnames(&store, "Jan"), pair("Novák", ""));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("U 1 vdané ženy"), "{warnings:?}");

    // vypnutá volba a soubor z Atavie: beze změny
    let off = GedcomImportOptions::default();
    for (source, opts) in [("JINY", off), ("ATAVIA", on()), ("ANCESTRY", on())] {
        let (store, warnings) = load(source, &records, &opts);
        assert_eq!(surnames(&store, "Marie"), pair("Dvořáková", ""), "{source}");
        assert!(warnings.is_empty(), "{warnings:?}");
    }
}

#[test]
fn surname_after_wedding_in_the_file_wins() {
    let records = [
        person("I1", "Jan /Novák/", "M", ""),
        person("I2", "Marie /Dvořáková/", "F", "2 _MARNM Horáková\n"),
        person(
            "I3",
            "Eva /Malá/",
            "F",
            "1 NAME Eva /Zemanová/\n2 TYPE married\n",
        ),
        // už je zapsaná příjmením manžela
        person("I4", "Anna /Nováková/", "F", ""),
        // druhé jméno s příjmením: soubor o ní ví víc
        person(
            "I5",
            "Olga /Tichá/",
            "F",
            "1 NAME Olga /Nováková/\n2 TYPE aka\n",
        ),
        family("F1", "I1", "I2", "1 MARR\n"),
        family("F2", "I1", "I3", "1 MARR\n"),
        family("F3", "I1", "I4", "1 MARR\n"),
        family("F4", "I1", "I5", "1 MARR\n"),
    ]
    .concat();
    let (store, warnings) = load("JINY", &records, &on());
    assert_eq!(surnames(&store, "Marie"), pair("Horáková", "Dvořáková"));
    assert_eq!(surnames(&store, "Eva"), pair("Zemanová", "Malá"));
    assert_eq!(surnames(&store, "Anna"), pair("Nováková", ""));
    assert_eq!(surnames(&store, "Olga"), pair("Tichá", ""));
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn last_wedding_gives_the_surname() {
    let people = [
        person("I1", "Jan /Novák/", "M", ""),
        person("I2", "Karel /Veselý/", "M", ""),
    ]
    .concat();
    let wife = person("I3", "Marie /Dvořáková/", "F", "1 FAMS @F2@\n1 FAMS @F1@\n");
    let dated = [
        people.clone(),
        wife.clone(),
        family("F1", "I1", "I3", "1 MARR\n2 DATE 1900\n"),
        family("F2", "I2", "I3", "1 MARR\n2 DATE 1910\n"),
    ]
    .concat();
    let (store, _) = load("JINY", &dated, &on());
    assert_eq!(surnames(&store, "Marie"), pair("Veselá", "Dvořáková"));
    // bez data rozhoduje pořadí svazků u ženy
    let undated = [
        people,
        wife,
        family("F1", "I1", "I3", "1 MARR\n"),
        family("F2", "I2", "I3", "1 MARR\n2 DATE 1910\n"),
    ]
    .concat();
    let (store, _) = load("JINY", &undated, &on());
    assert_eq!(surnames(&store, "Marie"), pair("Nováková", "Dvořáková"));
}

#[test]
fn feminine_form_only_where_it_belongs() {
    let english = [
        person("I1", "John /Smith/", "M", ""),
        person("I2", "Mary /Jones/", "F", ""),
        family("F1", "I1", "I2", "1 MARR\n"),
    ]
    .concat();
    let (store, _) = load("JINY", &english, &on());
    assert_eq!(surnames(&store, "Mary"), pair("Smith", "Jones"));

    let czech = [
        person("I1", "Jan /Novák/", "M", ""),
        person("I2", "Marie /Dvořáková/", "F", ""),
        family("F1", "I1", "I2", "1 MARR\n"),
    ]
    .concat();
    let opts = GedcomImportOptions {
        female_forms: false,
        ..on()
    };
    let (store, _) = load("JINY", &czech, &opts);
    assert_eq!(surnames(&store, "Marie"), pair("Novák", "Dvořáková"));
}

/// Soubor, který vdané ženy zapisuje příjmením po manželovi, nemá rodná příjmení: jiné
/// příjmení je nejspíš po dřívějším manželovi, který v něm chybí. Výslovné „birth“ platí vždy.
#[test]
fn file_with_married_surnames_is_left_alone() {
    let records = [
        person("I1", "Jan /Novák/", "M", ""),
        person("I2", "Marie /Nováková/", "F", ""),
        person("I3", "Karel /Veselý/", "M", ""),
        person("I4", "Eva /Veselá/", "F", ""),
        person("I5", "Petr /Havel/", "M", ""),
        person("I6", "Anna /Horáková/", "F", ""),
        person("I7", "Olga /Tichá/", "F", "2 TYPE birth\n"),
        family("F1", "I1", "I2", "1 MARR\n"),
        family("F2", "I3", "I4", "1 MARR\n"),
        person("I8", "Ida /Havlová/", "F", ""),
        family("F3", "I5", "I6", "1 MARR\n"),
        family("F4", "I5", "I7", "1 MARR\n"),
        family("F5", "I5", "I8", "1 MARR\n"),
    ]
    .concat();
    let (store, _) = load("JINY", &records, &on());
    assert_eq!(surnames(&store, "Anna"), pair("Horáková", ""));
    assert_eq!(surnames(&store, "Olga"), pair("Havlová", "Tichá"));
}

/// Přidání do otevřeného rodokmenu příjmení nedoplňuje a správně vyplněná nemění.
#[test]
fn adding_to_a_tree_keeps_surnames() {
    let base = [
        person("I1", "Jan /Novák/", "M", "1 REFN 1\n"),
        person(
            "I2",
            "Marie /Dvořáková/",
            "F",
            "2 _MARNM Horáková\n1 REFN 2\n",
        ),
        family("F1", "I1", "I2", "1 MARR\n2 DATE 1900\n"),
    ]
    .concat();
    let (mut store, _) = load("JINY", &base, &on());
    assert_eq!(surnames(&store, "Marie"), pair("Horáková", "Dvořáková"));
    let changes = [
        person("I1", "Jan /Novák/", "M", "1 REFN 1\n"),
        person("I2", "Marie /Dvořáková/", "F", "1 REFN 2\n"),
        family("F1", "I1", "I2", "1 MARR\n2 DATE 1900\n"),
    ]
    .concat();
    let path = write("SKRIPT", &changes);
    let other = load_other(&path, None, false).unwrap();
    std::fs::remove_file(path).ok();
    assert_eq!(surnames(&other.store, "Marie"), pair("Dvořáková", ""));
    assert!(other.warnings.is_empty(), "{:?}", other.warnings);

    let options = MatchOptions { same_ident: true };
    let proposal = store.merge_proposal(&other.store, options).unwrap();
    let pairs: MergePairs = proposal
        .persons
        .iter()
        .filter_map(|p| Some((p.id, p.matched?)))
        .collect();
    assert_eq!(pairs.len(), 2);
    let choices = Default::default();
    store
        .merge_from(&other.store, &pairs, &choices, "foto")
        .unwrap();
    assert_eq!(surnames(&store, "Marie"), pair("Horáková", "Dvořáková"));
}

/// Polský soubor: manželka Kowalského je Kowalska, příjmení Nowak se nemění.
#[test]
fn polish_surnames_after_husband() {
    let ged = [
        person("I1", "Jan /Kowalski/", "M", ""),
        person("I2", "Zofia /Wolna/", "F", ""),
        person("I3", "Piotr /Nowak/", "M", ""),
        person("I4", "Maria /Kowalska/", "F", ""),
        family("F1", "I1", "I2", "1 MARR\n2 DATE 1900\n"),
        family("F2", "I3", "I4", "1 MARR\n2 DATE 1925\n"),
    ]
    .concat();
    let (store, _) = load("POLSKY", &ged, &on());
    assert_eq!(surnames(&store, "Zofia"), pair("Kowalska", "Wolna"));
    assert_eq!(surnames(&store, "Maria"), pair("Nowak", "Kowalska"));
}
