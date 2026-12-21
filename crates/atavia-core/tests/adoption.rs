//! Adoptivní, nevlastní a pěstounští rodiče (syntetická data).

use atavia_core::gedcom::{self, GedcomExportOptions, GedcomImportOptions, GedcomVersion};
use atavia_core::{
    ChildRelation, Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store, TreeOptions,
};

fn person(given: &str, sex: Sex, birth: &str) -> PersonData {
    PersonData {
        sex: Some(sex),
        names: vec![Name {
            given: given.into(),
            surname: "Zkušební".into(),
            kind: NameKind::Primary,
            ..Default::default()
        }],
        events: vec![atavia_core::EventData {
            kind: "birth".into(),
            date: birth.into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn add(s: &mut Store, anchor: i64, rel: Relative, given: &str, sex: Sex, birth: &str) -> i64 {
    s.add_relative(anchor, rel, &RelativeSource::New(person(given, sex, birth)))
        .unwrap()
}

/// Rodiny rodičů: vztah, otec, matka.
fn families(s: &Store, id: i64) -> Vec<(String, Option<i64>, Option<i64>)> {
    let card = s.person_card(id).unwrap().unwrap();
    card.parents
        .iter()
        .map(|f| {
            (
                f.relation.clone(),
                f.father.as_ref().map(|p| p.id),
                f.mother.as_ref().map(|p| p.id),
            )
        })
        .collect()
}

fn family_of(s: &Store, id: i64, relation: &str) -> i64 {
    let card = s.person_card(id).unwrap().unwrap();
    card.parents
        .iter()
        .find(|f| f.relation == relation)
        .unwrap()
        .family_id
}

/// Dítě Petr s rodiči Janem a Marií; Jan má otce Karla.
fn sample(s: &mut Store) -> (i64, i64, i64, i64) {
    let child = s.create_person(&person("Petr", Sex::Male, "1950")).unwrap();
    let father = add(s, child, Relative::Parent, "Jan", Sex::Male, "1920");
    let mother = add(s, child, Relative::Parent, "Marie", Sex::Female, "1925");
    let grandfather = add(s, father, Relative::Parent, "Karel", Sex::Male, "1890");
    (child, father, mother, grandfather)
}

fn tree_people(s: &Store, root: i64, up: u32, down: u32) -> Vec<i64> {
    let g = s
        .tree_graph(root, up, down, &TreeOptions::default())
        .unwrap()
        .unwrap();
    g.people.iter().map(|p| p.id).collect()
}

#[test]
fn adoptive_parents_are_not_ancestors() {
    let mut s = Store::in_memory().unwrap();
    let (child, father, mother, _) = sample(&mut s);
    assert_eq!(tree_people(&s, child, 5, 0).len(), 4);

    let fam = family_of(&s, child, "birth");
    s.set_child_relation(child, fam, ChildRelation::Adopted)
        .unwrap();
    assert_eq!(
        families(&s, child),
        [("adopted".to_string(), Some(father), Some(mother))]
    );
    assert_eq!(tree_people(&s, child, 5, 0), [child]);
    let fan = s.fan_chart(child, 4).unwrap().unwrap();
    assert!(fan.slots.iter().all(|x| x.number <= 1));
    // u adoptivních rodičů dítě mezi potomky zůstává
    assert!(tree_people(&s, father, 0, 3).contains(&child));

    s.undo().unwrap();
    assert_eq!(tree_people(&s, child, 5, 0).len(), 4);
}

#[test]
fn birth_and_adoptive_parents_together() {
    let mut s = Store::in_memory().unwrap();
    let (child, father, mother, grandfather) = sample(&mut s);
    let a = add(
        &mut s,
        child,
        Relative::OtherParents,
        "Josef",
        Sex::Male,
        "1945",
    );
    let family = family_of(&s, child, "adopted");
    let b = add(
        &mut s,
        child,
        Relative::ParentIn { family },
        "Anna",
        Sex::Female,
        "1946",
    );
    assert_eq!(
        families(&s, child),
        [
            ("birth".to_string(), Some(father), Some(mother)),
            ("adopted".to_string(), Some(a), Some(b)),
        ]
    );
    let mut up = tree_people(&s, child, 5, 0);
    up.sort_unstable();
    assert_eq!(up, [child, father, mother, grandfather]);
    // věk adoptivních rodičů se nehlídá
    let issues = s.check_tree().unwrap();
    assert!(issues.iter().all(|i| i.kind != "parents"), "{issues:?}");

    // vlastní rodiče jsou jen jedni: vztahy se prohodí
    s.set_child_relation(child, family, ChildRelation::Birth)
        .unwrap();
    assert_eq!(
        families(&s, child),
        [
            ("birth".to_string(), Some(a), Some(b)),
            ("adopted".to_string(), Some(father), Some(mother)),
        ]
    );
}

#[test]
fn own_parents_can_be_added_to_an_adopted_child() {
    let mut s = Store::in_memory().unwrap();
    let (child, father, mother, _) = sample(&mut s);
    let fam = family_of(&s, child, "birth");
    s.set_child_relation(child, fam, ChildRelation::Foster)
        .unwrap();
    let own = add(
        &mut s,
        child,
        Relative::OtherParents,
        "Eva",
        Sex::Female,
        "1930",
    );
    assert_eq!(
        families(&s, child),
        [
            ("birth".to_string(), None, Some(own)),
            ("foster".to_string(), Some(father), Some(mother)),
        ]
    );
    // vlastní otec může být neznámý, i když pěstoun je zapsaný
    s.set_father_unknown(child, true).unwrap();
    assert!(s.person_card(child).unwrap().unwrap().father_unknown);

    // připojení jako dítě k vlastní matce nechá pěstouny být
    let mut t = Store::in_memory().unwrap();
    let (child, father, mother, _) = sample(&mut t);
    let fam = family_of(&t, child, "birth");
    t.set_child_relation(child, fam, ChildRelation::Foster)
        .unwrap();
    let eva = t
        .create_person(&person("Eva", Sex::Female, "1930"))
        .unwrap();
    t.add_relative(
        eva,
        Relative::Child { family: None },
        &RelativeSource::Existing(child),
    )
    .unwrap();
    assert_eq!(
        families(&t, child),
        [
            ("birth".to_string(), None, Some(eva)),
            ("foster".to_string(), Some(father), Some(mother)),
        ]
    );
}

#[test]
fn child_of_mother_and_stepfather_is_drawn_once() {
    let mut s = Store::in_memory().unwrap();
    let (child, _, mother, _) = sample(&mut s);
    let step = add(
        &mut s,
        child,
        Relative::OtherParents,
        "Otto",
        Sex::Male,
        "1922",
    );
    let family = family_of(&s, child, "adopted");
    s.set_child_relation(child, family, ChildRelation::Step)
        .unwrap();
    s.add_relative(
        child,
        Relative::ParentIn { family },
        &RelativeSource::Existing(mother),
    )
    .unwrap();
    assert_eq!(
        families(&s, child)[1],
        ("step".to_string(), Some(step), Some(mother))
    );
    let g = s
        .tree_graph(mother, 0, 3, &TreeOptions::default())
        .unwrap()
        .unwrap();
    let drawn = g.families.iter().filter(|f| f.children.contains(&child));
    assert_eq!(drawn.count(), 1);
    assert_eq!(g.families.len(), 2);
}

#[test]
fn relation_applies_to_one_sibling_and_respects_lock() {
    let mut s = Store::in_memory().unwrap();
    let (child, ..) = sample(&mut s);
    let sister = add(
        &mut s,
        child,
        Relative::Sibling,
        "Jana",
        Sex::Female,
        "1952",
    );
    let fam = family_of(&s, child, "birth");
    s.set_child_relation(child, fam, ChildRelation::Adopted)
        .unwrap();
    assert_eq!(families(&s, sister)[0].0, "birth");
    s.set_locked(child, true).unwrap();
    assert!(
        s.set_child_relation(child, fam, ChildRelation::Birth)
            .is_err()
    );
}

#[test]
fn relation_survives_gedcom() {
    for version in [GedcomVersion::V551, GedcomVersion::V70] {
        for relation in [
            ChildRelation::Adopted,
            ChildRelation::Step,
            ChildRelation::Foster,
        ] {
            let mut s = Store::in_memory().unwrap();
            let (child, ..) = sample(&mut s);
            add(
                &mut s,
                child,
                Relative::OtherParents,
                "Josef",
                Sex::Male,
                "1900",
            );
            let family = family_of(&s, child, "adopted");
            s.set_child_relation(child, family, relation).unwrap();
            let out = s
                .export_gedcom(&GedcomExportOptions {
                    version,
                    ..Default::default()
                })
                .unwrap();
            let path = std::env::temp_dir().join(format!(
                "atavia-adoption-{}-{version:?}-{}.ged",
                std::process::id(),
                relation.code()
            ));
            std::fs::write(&path, out.bytes()).unwrap();
            let imported = gedcom::import_file(&path, &GedcomImportOptions::default());
            std::fs::remove_file(&path).unwrap();
            let (copy, _) = imported.unwrap();
            let petr = copy
                .person_summaries()
                .unwrap()
                .into_iter()
                .find(|p| p.given == "Petr")
                .unwrap()
                .id;
            let relations: Vec<String> = families(&copy, petr).into_iter().map(|f| f.0).collect();
            assert_eq!(relations, ["birth", relation.code()], "{version:?}");
        }
    }
}
