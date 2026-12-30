//! Hledání možných duplicit a sloučení dvou osob jednoho rodokmenu (syntetická data).

use atavia_core::media::merge::MergeChoices;
use std::collections::HashMap;

use atavia_core::{
    EventData, Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store, UnionKind,
};

fn person(given: &str, surname: &str, sex: Sex, birth: &str, place: &str) -> PersonData {
    PersonData {
        sex: Some(sex),
        living: false,
        names: vec![Name {
            given: given.into(),
            surname: surname.into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events: vec![EventData {
            kind: "birth".into(),
            date: birth.into(),
            place: place.into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// Rodiče Josef + Anna → Jan (1850) a Johann (1850, totéž dítě zapsané podruhé).
/// Jan má manželku Marii, Johann tutéž Marii zapsanou znovu jako jinou osobu
/// a dítě Václava. Samostatně Jana Nováková (žena) a Petr Svoboda.
struct Tree {
    s: Store,
    jan: i64,
    johann: i64,
    josef: i64,
    marie: i64,
    marie2: i64,
    vaclav: i64,
    jana: i64,
}

fn tree() -> Tree {
    let mut s = Store::in_memory().unwrap();
    let josef = s
        .create_person(&person("Josef", "Novák", Sex::Male, "1820", "Třebíč"))
        .unwrap();
    let anna = s
        .add_relative(
            josef,
            Relative::Partner,
            &RelativeSource::New(person("Anna", "Nováková", Sex::Female, "1825", "")),
        )
        .unwrap();
    let _ = anna;
    let fam = s.person_card(josef).unwrap().unwrap().unions[0].family_id;
    let child = |s: &mut Store, p: PersonData| {
        s.add_relative(
            josef,
            Relative::Child { family: Some(fam) },
            &RelativeSource::New(p),
        )
        .unwrap()
    };
    let jan = child(
        &mut s,
        person("Jan", "Novák", Sex::Male, "3.4.1850", "Třebíč"),
    );
    let mut jo = person("Johann", "Nowak", Sex::Male, "3.4.1850", "Třebíč");
    jo.events.push(EventData {
        kind: "death".into(),
        date: "1910".into(),
        place: "Brno".into(),
        ..Default::default()
    });
    let johann = child(&mut s, jo);
    let marie = s
        .add_relative(
            jan,
            Relative::Partner,
            &RelativeSource::New(person("Marie", "Nováková", Sex::Female, "1855", "")),
        )
        .unwrap();
    let marie2 = s
        .add_relative(
            johann,
            Relative::Partner,
            &RelativeSource::New(person("Maria", "Nowak", Sex::Female, "1855", "")),
        )
        .unwrap();
    let fam_j = s.person_card(johann).unwrap().unwrap().unions[0].family_id;
    s.update_family(
        fam_j,
        UnionKind::Married,
        &[EventData {
            kind: "marriage".into(),
            date: "1878".into(),
            place: "Jihlava".into(),
            ..Default::default()
        }],
    )
    .unwrap();
    let vaclav = s
        .add_relative(
            johann,
            Relative::Child {
                family: Some(fam_j),
            },
            &RelativeSource::New(person("Václav", "Novák", Sex::Male, "1880", "Brno")),
        )
        .unwrap();
    let jana = s
        .create_person(&person("Jana", "Nováková", Sex::Female, "1850", "Třebíč"))
        .unwrap();
    s.create_person(&person("Petr", "Svoboda", Sex::Male, "1850", "Třebíč"))
        .unwrap();
    Tree {
        s,
        jan,
        johann,
        josef,
        marie,
        marie2,
        vaclav,
        jana,
    }
}

fn pairs(s: &Store) -> Vec<(i64, i64)> {
    s.find_duplicates()
        .unwrap()
        .iter()
        .map(|p| (p.a.id, p.b.id))
        .collect()
}

#[test]
fn finds_name_variants_with_same_dates_and_parents() {
    let t = tree();
    let found = t.s.find_duplicates().unwrap();
    let first = found
        .iter()
        .find(|p| (p.a.id, p.b.id) == (t.jan, t.johann))
        .expect("Jan a Johann se mají nabídnout");
    assert!(first.score >= 80, "skóre {}", first.score);
    assert!(
        first
            .reasons
            .iter()
            .any(|r| r.contains("Jan") && r.contains("Johann"))
    );
    assert!(first.reasons.iter().any(|r| r.contains("rodiče")));
    // Marie / Maria Nowak: stejný rok narození, manželka „stejné“ osoby
    assert!(pairs(&t.s).contains(&(t.marie, t.marie2)));
    // Jana je žena, Josef je otec → nikdy
    let p = pairs(&t.s);
    assert!(!p.iter().any(|&(a, b)| a == t.jana || b == t.jana));
    assert!(!p.iter().any(|&(a, b)| a == t.josef || b == t.josef));
    assert!(!p.iter().any(|&(a, b)| (a, b) == (t.jan, t.vaclav)));
}

#[test]
fn not_duplicate_is_remembered_and_undoable() {
    let mut t = tree();
    t.s.mark_not_duplicate(t.johann, t.jan).unwrap();
    assert!(!pairs(&t.s).contains(&(t.jan, t.johann)));
    t.s.undo().unwrap();
    assert!(pairs(&t.s).contains(&(t.jan, t.johann)));
}

#[test]
fn merge_combines_data_families_and_undo_restores() {
    let mut t = tree();
    let before = t.s.person_card(t.johann).unwrap().unwrap();
    let preview = t.s.person_merge_preview(t.jan, t.johann).unwrap();
    assert_eq!(preview.keep.person.id, t.jan);
    // příjmení se liší (Novák / Nowak) → volba
    assert!(!preview.conflicts.is_empty());
    assert!(t.s.person_merge_preview(t.jan, t.jan).is_err());

    t.s.merge_persons(t.jan, t.johann, &HashMap::new()).unwrap();
    assert!(t.s.person_card(t.johann).unwrap().is_none());
    let card = t.s.person_card(t.jan).unwrap().unwrap();
    // úmrtí převzato od Johanna, narození jen jednou
    let kinds: Vec<&str> = card.events.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(kinds.iter().filter(|k| **k == "birth").count(), 1);
    assert!(kinds.contains(&"death"));
    // rodiče zůstali, dítě je u rodiny jen jednou
    assert_eq!(card.parents.len(), 1);
    assert_eq!(card.parents[0].father.as_ref().map(|p| p.id), Some(t.josef));
    assert!(card.parents[0].siblings.iter().all(|p| p.id != t.johann));
    let josef = t.s.person_card(t.josef).unwrap().unwrap();
    let kids: Vec<i64> = josef.unions[0].children.iter().map(|c| c.id).collect();
    assert_eq!(kids.iter().filter(|&&k| k == t.jan).count(), 1);
    assert!(!kids.contains(&t.johann));
    // svazek s Maria Nowak a dítě Václav přešly k Janovi
    assert_eq!(card.unions.len(), 2);
    assert!(
        card.unions
            .iter()
            .any(|u| u.children.iter().any(|c| c.id == t.vaclav))
    );

    // jeden krok Zpět vrátí obě osoby
    t.s.undo().unwrap();
    let back = t.s.person_card(t.johann).unwrap().unwrap();
    assert_eq!(back, before);
    assert_eq!(t.s.person_card(t.jan).unwrap().unwrap().unions.len(), 1);
}

#[test]
fn merging_spouses_joins_their_unions() {
    let mut t = tree();
    t.s.merge_persons(t.jan, t.johann, &HashMap::new()).unwrap();
    // teď má Jan dvě manželky, které jsou tatáž osoba → sloučit i je
    t.s.merge_persons(t.marie, t.marie2, &HashMap::new())
        .unwrap();
    let card = t.s.person_card(t.jan).unwrap().unwrap();
    assert_eq!(
        card.unions.len(),
        1,
        "svazky se stejnou partnerkou se spojily"
    );
    let u = &card.unions[0];
    assert_eq!(u.partner.as_ref().map(|p| p.id), Some(t.marie));
    assert!(u.children.iter().any(|c| c.id == t.vaclav));
    assert!(u.events.iter().any(|e| e.kind == "marriage"));
}

#[test]
fn choices_take_other_values() {
    let mut t = tree();
    let preview = t.s.person_merge_preview(t.jan, t.johann).unwrap();
    let choices: MergeChoices = preview
        .conflicts
        .iter()
        .map(|c| (c.key.clone(), true.into()))
        .collect();
    t.s.merge_persons(t.jan, t.johann, &choices).unwrap();
    let card = t.s.person_card(t.jan).unwrap().unwrap();
    assert!(
        card.names.iter().any(|n| n.surname == "Nowak"),
        "zvolené příjmení: {:?}",
        card.names
    );
}

#[test]
fn children_of_joined_unions_are_sorted_by_birth() {
    let mut s = Store::in_memory().unwrap();
    let jan = s
        .create_person(&person("Jan", "Novák", Sex::Male, "1850", ""))
        .unwrap();
    let couple = |s: &mut Store, eva: &str, births: [&str; 2]| {
        let wife = s
            .add_relative(
                jan,
                Relative::Partner,
                &RelativeSource::New(person(eva, "Nováková", Sex::Female, "1855", "")),
            )
            .unwrap();
        let family = s.person_card(wife).unwrap().unwrap().unions[0].family_id;
        for birth in births {
            s.add_relative(
                wife,
                Relative::Child {
                    family: Some(family),
                },
                &RelativeSource::New(person(birth, "Novák", Sex::Male, birth, "")),
            )
            .unwrap();
        }
        wife
    };
    let eva = couple(&mut s, "Eva", ["1880", "1886"]);
    let eva2 = couple(&mut s, "Eva", ["1878", "1883"]);
    s.merge_persons(eva, eva2, &MergeChoices::new()).unwrap();
    let card = s.person_card(eva).unwrap().unwrap();
    assert_eq!(card.unions.len(), 1);
    let order: Vec<String> = card.unions[0]
        .children
        .iter()
        .map(|c| s.person_card(c.id).unwrap().unwrap().names[0].given.clone())
        .collect();
    assert_eq!(order, ["1878", "1880", "1883", "1886"]);
}

/// Rodič nebo dítě: (křestní jméno, příjmení, rodné příjmení). Prázdné křestní jméno = nezapsaný.
type Names<'a> = (&'a str, &'a str, &'a str);

const NOBODY: Names = ("", "", "");

/// Jan Novák s rodiči zapsaný do rodokmenu.
fn add_jan(s: &mut Store, birth: &str, father: Names, mother: Names) -> i64 {
    let jan = s
        .create_person(&person("Jan", "Novák", Sex::Male, birth, ""))
        .unwrap();
    for (relative, sex, (given, surname, maiden)) in [
        (Relative::Parent, Sex::Male, father),
        (Relative::Parent, Sex::Female, mother),
    ] {
        if given.is_empty() {
            continue;
        }
        let mut p = person(given, surname, sex, "", "");
        p.events.clear();
        if !maiden.is_empty() {
            p.names.push(Name {
                surname: maiden.into(),
                kind: NameKind::Birth,
                ..Default::default()
            });
        }
        s.add_relative(jan, relative, &RelativeSource::New(p))
            .unwrap();
    }
    jan
}

/// Míra shody a důvody u dvou Janů Nováků s danými narozeními a rodiči.
fn two_jans(births: [&str; 2], a: [Names; 2], b: [Names; 2]) -> Option<(u32, Vec<String>)> {
    let mut s = Store::in_memory().unwrap();
    let first = add_jan(&mut s, births[0], a[0], a[1]);
    let second = add_jan(&mut s, births[1], b[0], b[1]);
    s.find_duplicates()
        .unwrap()
        .into_iter()
        .find(|p| (p.a.id, p.b.id) == (first, second))
        .map(|p| (p.score, p.reasons))
}

const YEAR: [&str; 2] = ["1798", "1798"];
const JOSEF: Names = ("Josef", "Novák", "");
const ANNA: Names = ("Anna", "Nováková", "Dvořáková");

#[track_caller]
fn assert_reason(found: Option<(u32, Vec<String>)>, score: u32, reason: &str) {
    let (s, reasons) = found.expect("dvojice se má nabídnout");
    assert_eq!(s, score, "{reasons:?}");
    let parents: Vec<&String> = reasons
        .iter()
        .filter(|r| r.contains("stejného jména"))
        .collect();
    if reason.is_empty() {
        assert!(parents.is_empty(), "{reasons:?}");
    } else {
        assert_eq!(parents, [reason], "{reasons:?}");
    }
}

#[test]
fn name_and_birth_year_give_at_most_70() {
    let none = [NOBODY; 2];
    assert_reason(two_jans(YEAR, none, none), 70, "");
    // období není celé datum, i když je zapsané stejně
    let period = ["1795-1800"; 2];
    assert!(two_jans(period, none, none).is_none_or(|p| p.0 <= 70));
    assert!(two_jans(["3.1798"; 2], none, none).unwrap().0 <= 70);
    assert_reason(two_jans(["3.4.1798"; 2], none, none), 90, "");
}

#[test]
fn parents_have_the_same_name_only_when_both_do() {
    let both = [JOSEF, ANNA];
    assert_reason(two_jans(YEAR, both, both), 80, "rodiče stejného jména");
    assert_reason(
        two_jans(YEAR, both, [JOSEF, NOBODY]),
        75,
        "otec stejného jména",
    );
    assert_reason(
        two_jans(YEAR, both, [NOBODY, ANNA]),
        75,
        "matka stejného jména",
    );
}

#[test]
fn differently_named_parents_rule_the_pair_out() {
    let both = [JOSEF, ANNA];
    let marie = ("Marie", "Nováková", "Dvořáková");
    for other in [
        // jeden rodič se shoduje, druhý ne
        [JOSEF, marie],
        [("Karel", "Novák", ""), ANNA],
        // křestní jméno otce je stejné, příjmení jiné
        [("Josef", "Svoboda", ""), NOBODY],
        // stejné křestní jméno matky, ale jiné rodné příjmení
        [JOSEF, ("Anna", "Nováková", "Svobodová")],
        [("Karel", "Novák", ""), NOBODY],
    ] {
        assert_eq!(two_jans(YEAR, both, other), None, "{other:?}");
    }
    // stejný den narození a jeden stejný rodič: u druhého je spíš chyba v zápisu
    let day = ["3.4.1798"; 2];
    assert_reason(
        two_jans(day, both, [JOSEF, marie]),
        95,
        "otec stejného jména",
    );
    assert_eq!(two_jans(day, both, [("Karel", "Novák", ""), marie]), None);
}

#[test]
fn another_spelling_of_a_parent_keeps_the_pair() {
    let both = [JOSEF, ANNA];
    for (other, score, reason) in [
        // německý a latinský zápis
        (
            [("Joseph", "Nowak", ""), ("Anna", "Nowak", "Dworzak")],
            80,
            "rodiče stejného jména",
        ),
        // matka jen pod rodným příjmením
        (
            [JOSEF, ("Anna", "Dvořáková", "")],
            80,
            "rodiče stejného jména",
        ),
        // matka jen pod příjmením po sňatku, i když zapsaným jako rodné
        (
            [JOSEF, ("Anna", "Nováková", "")],
            80,
            "rodiče stejného jména",
        ),
        (
            [JOSEF, ("Anna", "Nováková", "Nováková")],
            80,
            "rodiče stejného jména",
        ),
        // příjmení rodiče chybí
        ([("Josef", "", ""), ANNA], 75, "matka stejného jména"),
        ([JOSEF, ("Anna", "", "")], 75, "otec stejného jména"),
        // vlastní značky ve jménu i příjmení
        (
            [("Josef %", "/Novák/", ""), ("Anna %", "//", "Dvořáková")],
            80,
            "rodiče stejného jména",
        ),
        // zkratka, překlep a neznámé jméno
        ([("J.", "Novák", ""), ANNA], 75, "matka stejného jména"),
        ([("Josev", "Novák", ""), ANNA], 75, "matka stejného jména"),
        ([JOSEF, ("neznámá", "", "")], 75, "otec stejného jména"),
        ([JOSEF, ("N.", "", "")], 75, "otec stejného jména"),
    ] {
        assert_reason(two_jans(YEAR, both, other), score, reason);
        assert_reason(two_jans(YEAR, other, both), score, reason);
    }
    // jednou jen rodné příjmení, podruhé jen příjmení po sňatku
    assert_reason(
        two_jans(
            YEAR,
            [JOSEF, ("Anna", "Dvořáková", "")],
            [JOSEF, ("Anna", "Nováková", "")],
        ),
        75,
        "otec stejného jména",
    );
}

/// Dva sourozenci s danými jmény (křestní, příjmení) a daty narození; vrátí míru shody.
fn two_siblings(a: (&str, &str, &str), b: (&str, &str, &str)) -> Option<u32> {
    let mut s = Store::in_memory().unwrap();
    let father = s
        .create_person(&person("Josef", "Novák", Sex::Male, "1820", ""))
        .unwrap();
    let mut family = None;
    let mut ids = Vec::new();
    for (given, surname, birth) in [a, b] {
        let mut p = person(given, surname, Sex::Male, birth, "");
        if birth.is_empty() {
            p.events.clear();
        }
        ids.push(
            s.add_relative(father, Relative::Child { family }, &RelativeSource::New(p))
                .unwrap(),
        );
        family = Some(s.person_card(father).unwrap().unwrap().unions[0].family_id);
    }
    s.find_duplicates()
        .unwrap()
        .into_iter()
        .find(|p| (p.a.id, p.b.id) == (ids[0], ids[1]))
        .map(|p| p.score)
}

#[test]
fn unnamed_siblings_without_dates_are_not_offered() {
    for given in [
        "",
        "?",
        "???",
        "N.",
        "N. N.",
        "NN",
        "neznámý",
        "Neznámé",
        "syn",
        "Syn 2",
    ] {
        for surname in ["Novák", "", "?"] {
            let sibling = (given, surname, "");
            assert_eq!(two_siblings(sibling, sibling), None, "{sibling:?}");
        }
        // datum zná jen jeden z nich
        assert_eq!(
            two_siblings((given, "Novák", "3.4.1850"), (given, "Novák", "")),
            None,
            "{given}"
        );
    }
    assert_eq!(
        two_siblings(("syn 1", "Novák", ""), ("?", "Novák", "")),
        None
    );
    assert_eq!(two_siblings(("?", "Novák", ""), ("Jan", "Novák", "")), None);
}

#[test]
fn unnamed_siblings_born_the_same_day_stay() {
    let day = "3.4.1850";
    assert_eq!(
        two_siblings(("?", "Novák", day), ("neznámý", "Novák", day)),
        Some(85)
    );
}

#[test]
fn missing_surname_adds_nothing() {
    let day = "3.4.1850";
    let full = two_siblings(("Jan", "Novák", day), ("Jan", "Novák", day));
    assert_eq!(full, Some(100));
    for missing in ["", "?", "neznámé"] {
        let jan = ("Jan", missing, day);
        assert_eq!(two_siblings(("Jan", "Novák", day), jan), Some(85));
        assert_eq!(two_siblings(jan, jan), Some(85));
    }
}

/// Dva Janové Hakové se stejnými rodiči a místem narození; data (narození, úmrtí).
fn two_haks(a: (&str, &str), b: (&str, &str)) -> Option<(u32, Vec<String>)> {
    let mut s = Store::in_memory().unwrap();
    let father = s
        .create_person(&person("Josef", "Hak", Sex::Male, "1770", ""))
        .unwrap();
    let mut family = None;
    let mut ids = Vec::new();
    for (birth, death) in [a, b] {
        let mut p = person("Jan", "Hak", Sex::Male, birth, "Třebíč");
        if !death.is_empty() {
            p.events.push(EventData {
                kind: "death".into(),
                date: death.into(),
                ..Default::default()
            });
        }
        ids.push(
            s.add_relative(father, Relative::Child { family }, &RelativeSource::New(p))
                .unwrap(),
        );
        family = Some(s.person_card(father).unwrap().unwrap().unions[0].family_id);
    }
    s.find_duplicates()
        .unwrap()
        .into_iter()
        .find(|p| (p.a.id, p.b.id) == (ids[0], ids[1]))
        .map(|p| (p.score, p.reasons))
}

#[test]
fn child_named_after_a_dead_sibling_is_someone_else() {
    let first = ("18.8.1802", "11.10.1802");
    let second = ("29.12.1803", "19.8.1804");
    assert_eq!(two_haks(first, second), None);
    assert_eq!(two_haks(second, first), None);
    // druhý žil dál, jeho úmrtí není zapsané
    assert_eq!(two_haks(first, ("29.12.1803", "")), None);
    // bez přesného data úmrtí nebo narození jistota není
    assert!(two_haks(("18.8.1802", "1802"), ("29.12.1803", "")).is_some());
    assert!(two_haks(first, ("1803", "")).is_some());
}

#[test]
fn two_different_exact_dates_are_not_a_match() {
    let around = |found: Option<(u32, Vec<String>)>| {
        let (score, reasons) = found.expect("dvojice se má nabídnout");
        let around: Vec<String> = reasons
            .into_iter()
            .filter(|r| r.contains("kolem roku"))
            .collect();
        (score, around)
    };
    // stejní rodiče a místo dvojici udrží, data k ní nepřidají nic
    assert_eq!(
        around(two_haks(("3.4.1802", "5.6.1870"), ("4.4.1802", "6.6.1870"))),
        (95, vec![])
    );
    // stačí, že jedno z dat přesné není
    assert_eq!(
        around(two_haks(("3.4.1802", ""), ("1802", ""))),
        (100, vec!["narození kolem roku 1802".to_string()])
    );
    // jméno a různá přesná data v témže roce na nabídnutí nestačí
    let none = [NOBODY; 2];
    assert_eq!(two_jans(["3.4.1798", "17.9.1798"], none, none), None);
}

#[test]
fn own_marks_in_names_are_not_a_match() {
    // „%“ u křestního jména a „//“ místo příjmení po sňatku mají všichni
    let josef = ("Josef %", "Novák", "");
    let anna = ("Anna %", "//", "Dvořáková");
    let vaclav = ("Václav %", "Novák", "");
    let ruzena = ("Růžena %", "//", "Bokrová");
    assert_reason(
        two_jans(YEAR, [josef, anna], [josef, anna]),
        80,
        "rodiče stejného jména",
    );
    assert_eq!(two_jans(YEAR, [josef, anna], [vaclav, ruzena]), None);

    let mut s = Store::in_memory().unwrap();
    for birth_surname in ["Škarecká", "Vaculíková"] {
        let mut p = person("Marie %", "//", Sex::Female, "1919", "");
        p.names.push(Name {
            surname: birth_surname.into(),
            kind: NameKind::Birth,
            ..Default::default()
        });
        s.create_person(&p).unwrap();
    }
    assert_eq!(pairs(&s), []);
}

/// Dvě Anny Novákové se stejným manželem Josefem Novákem a danými rodnými příjmeními.
fn two_wives(birth_surnames: [&str; 2]) -> Option<u32> {
    let mut s = Store::in_memory().unwrap();
    let josef = s
        .create_person(&person("Josef", "Novák", Sex::Male, "1700", ""))
        .unwrap();
    let ids = birth_surnames.map(|birth_surname| {
        let mut p = person("Anna", "Nováková", Sex::Female, "", "");
        p.events.clear();
        if !birth_surname.is_empty() {
            p.names.push(Name {
                surname: birth_surname.into(),
                kind: NameKind::Birth,
                ..Default::default()
            });
        }
        s.add_relative(josef, Relative::Partner, &RelativeSource::New(p))
            .unwrap()
    });
    s.find_duplicates()
        .unwrap()
        .into_iter()
        .find(|p| (p.a.id, p.b.id) == (ids[0], ids[1]))
        .map(|p| p.score)
}

#[test]
fn wives_with_different_birth_surnames_are_not_offered() {
    assert_eq!(two_wives(["Hrušková", "Balcarová"]), None);
    assert_eq!(two_wives(["Botková", "Kuběnská?"]), None);
    for same in [
        ["Botková", "Botková"],
        // jiný pravopis
        ["Botková", "Bodková"],
        ["Dvořáková", "/Dworzak/"],
        // jedno rodné příjmení chybí nebo je po manželovi
        ["Botková", ""],
        ["Botková", "?"],
        ["Botková", "Nováková"],
    ] {
        assert_eq!(two_wives(same), Some(85), "{same:?}");
    }
}
