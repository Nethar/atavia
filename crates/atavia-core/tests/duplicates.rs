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
