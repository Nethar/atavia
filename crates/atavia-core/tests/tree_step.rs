//! Skok o generaci dolů ve stromu předků: které dítě se nabídne (syntetická data).

use atavia_core::tree::TreeLine;
use atavia_core::{
    ChildRelation, Name, NameKind, PersonData, Relative, RelativeSource, Sex, Store,
};

fn person(given: &str, sex: Sex) -> PersonData {
    PersonData {
        sex: Some(sex),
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

fn child(s: &mut Store, father: i64, given: &str) -> i64 {
    let card = s.person_card(father).unwrap().unwrap();
    let family = card.unions.first().map(|u| u.family_id);
    add(s, father, Relative::Child { family }, given, Sex::Male)
}

/// Nabídnuté děti a vybrané z nich.
fn step(s: &Store, root: i64, trail: &[i64], line: TreeLine) -> (Vec<i64>, Option<i64>) {
    let d = s.tree_step_down(root, trail, line).unwrap();
    (d.children.iter().map(|c| c.id).collect(), d.pick)
}

/// Karel a Marie, jejich synové Adam a Bohumil, vnuk Cyril (syn Bohumila).
fn sample() -> (Store, [i64; 5]) {
    let mut s = Store::in_memory().unwrap();
    let karel = s.create_person(&person("Karel", Sex::Male)).unwrap();
    let marie = add(&mut s, karel, Relative::Partner, "Marie", Sex::Female);
    let adam = child(&mut s, karel, "Adam");
    let bohumil = child(&mut s, karel, "Bohumil");
    let cyril = child(&mut s, bohumil, "Cyril");
    (s, [karel, marie, adam, bohumil, cyril])
}

#[test]
fn only_child_is_offered_and_childless_person_has_none() {
    let (s, [_, _, adam, bohumil, cyril]) = sample();
    assert_eq!(
        step(&s, bohumil, &[], TreeLine::All),
        (vec![cyril], Some(cyril))
    );
    assert_eq!(step(&s, adam, &[], TreeLine::All), (vec![], None));
}

#[test]
fn more_children_follow_the_trail_then_home_then_its_partner() {
    let (mut s, [karel, _, adam, bohumil, cyril]) = sample();
    let all = vec![adam, bohumil];
    // nikam to nevede: vybere uživatel
    assert_eq!(step(&s, karel, &[], TreeLine::All), (all.clone(), None));

    // k partnerovi domovské osoby
    let wife = add(&mut s, cyril, Relative::Partner, "Dana", Sex::Female);
    s.set_meta("home_person", &wife.to_string()).unwrap();
    assert_eq!(
        step(&s, karel, &[], TreeLine::All),
        (all.clone(), Some(bohumil))
    );

    // domovská osoba má přednost před partnerem, cesta zpátky před domovskou osobou
    s.set_meta("home_person", &adam.to_string()).unwrap();
    assert_eq!(
        step(&s, karel, &[], TreeLine::All),
        (all.clone(), Some(adam))
    );
    let d = s
        .tree_step_down(karel, &[wife, cyril], TreeLine::All)
        .unwrap();
    assert_eq!((d.pick, d.from), (Some(bohumil), Some(cyril)));
}

#[test]
fn line_offers_children_only_below_its_own_parent() {
    let (s, [karel, marie, adam, bohumil, _]) = sample();
    let all = vec![adam, bohumil];
    assert_eq!(step(&s, karel, &[], TreeLine::Agnatic).0, all);
    assert_eq!(step(&s, marie, &[], TreeLine::Agnatic).0, Vec::<i64>::new());
    assert_eq!(step(&s, marie, &[], TreeLine::Cognatic).0, all);
    // odkud uživatel přišel, se pamatuje i tam, kde se tlačítko neukáže
    let d = s
        .tree_step_down(marie, &[bohumil], TreeLine::Agnatic)
        .unwrap();
    assert_eq!((d.pick, d.from), (None, Some(bohumil)));
}

#[test]
fn adopted_child_is_left_out() {
    let (mut s, [karel, marie, adam, bohumil, _]) = sample();
    let family = s.person_card(adam).unwrap().unwrap().parents[0].family_id;
    for parent in [karel, marie] {
        s.set_child_relation(adam, family, parent, ChildRelation::Adopted)
            .unwrap();
    }
    assert_eq!(
        step(&s, karel, &[], TreeLine::All),
        (vec![bohumil], Some(bohumil))
    );
}
