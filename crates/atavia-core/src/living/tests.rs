//! Odhad „žijící“ u nového příbuzného (syntetická data).

use super::*;
use crate::edit::{EventData, PersonData, RelativeSource};

fn person(sex: Sex, events: &[(&str, &str)]) -> PersonData {
    PersonData {
        sex: Some(sex),
        living: true,
        events: events
            .iter()
            .map(|(kind, date)| EventData {
                kind: (*kind).into(),
                date: (*date).into(),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

fn born_by(s: &Store, anchor: PersonId, relative: Relative) -> Option<i64> {
    born_in(s, anchor, relative, None)
}

fn born_in(
    s: &Store,
    anchor: PersonId,
    relative: Relative,
    family: Option<FamilyId>,
) -> Option<i64> {
    Estimate::new(s, CheckLimits::default())
        .relative_born_by(anchor, relative, family)
        .unwrap()
        .map(|b| b.year)
}

fn add(s: &mut Store, anchor: PersonId, relative: Relative, data: PersonData) -> PersonId {
    s.add_relative(anchor, relative, &RelativeSource::New(data))
        .unwrap()
}

const CHILD: Relative = Relative::Child { family: None };

#[test]
fn parent_partner_child_and_sibling_of_dated_person() {
    let mut s = Store::in_memory().unwrap();
    let marie = s
        .create_person(&person(Sex::Female, &[("birth", "3.5.1899")]))
        .unwrap();
    assert_eq!(born_by(&s, marie, Relative::Parent), Some(1887));
    assert_eq!(born_by(&s, marie, Relative::Partner), Some(1924));
    assert_eq!(born_by(&s, marie, Relative::Sibling), Some(1924));
    assert_eq!(born_by(&s, marie, CHILD), Some(1954));
    assert!(
        s.relative_lived_long_ago(marie, Relative::Parent, None)
            .unwrap()
    );
    assert!(!s.relative_lived_long_ago(marie, CHILD, None).unwrap());
}

#[test]
fn ancestors_without_dates_follow_the_descendant() {
    let mut s = Store::in_memory().unwrap();
    let child = s
        .create_person(&person(Sex::Male, &[("baptism", "1899")]))
        .unwrap();
    let father = add(&mut s, child, Relative::Parent, person(Sex::Male, &[]));
    let grandfather = add(&mut s, father, Relative::Parent, person(Sex::Male, &[]));
    assert_eq!(born_by(&s, father, Relative::Parent), Some(1875));
    assert_eq!(born_by(&s, grandfather, Relative::Parent), Some(1863));
    // matka k otci bez dat: podle společného dítěte
    assert_eq!(born_by(&s, child, Relative::Parent), Some(1887));
    // sourozenec otce: podle prarodičů i podle otce
    assert_eq!(born_by(&s, father, Relative::Sibling), Some(1912));
}

#[test]
fn unknown_or_open_dates_stay_living() {
    let mut s = Store::in_memory().unwrap();
    let a = s.create_person(&person(Sex::Male, &[])).unwrap();
    let b = s
        .create_person(&person(Sex::Male, &[("birth", "po 1850")]))
        .unwrap();
    for id in [a, b] {
        for r in [
            Relative::Parent,
            Relative::Partner,
            Relative::Sibling,
            CHILD,
        ] {
            assert_eq!(born_by(&s, id, r), None);
            assert!(!s.relative_lived_long_ago(id, r, None).unwrap());
        }
    }
}

#[test]
fn other_events_and_recent_family() {
    let mut s = Store::in_memory().unwrap();
    // bez narození: v roce úmrtí nebo od začátku bydliště už osoba žila
    let a = s
        .create_person(&person(
            Sex::Male,
            &[("death", "1890"), ("residence", "od 1860 do 1880")],
        ))
        .unwrap();
    assert_eq!(born_by(&s, a, Relative::Parent), Some(1848));
    let b = s
        .create_person(&person(Sex::Male, &[("birth", "1960")]))
        .unwrap();
    assert!(
        !s.relative_lived_long_ago(b, Relative::Parent, None)
            .unwrap()
    );
}

#[test]
fn partner_added_to_union_follows_its_children() {
    let mut s = Store::in_memory().unwrap();
    let mother = s.create_person(&person(Sex::Female, &[])).unwrap();
    add(
        &mut s,
        mother,
        CHILD,
        person(Sex::Male, &[("birth", "1870")]),
    );
    let family = s.person_card(mother).unwrap().unwrap().unions[0].family_id;
    let by = born_in(&s, mother, Relative::Partner, Some(family));
    assert_eq!(by, Some(1858));
    // další dítě v téže rodině: podle sourozence i podle matky (narozené nejpozději 1858)
    let child = Relative::Child {
        family: Some(family),
    };
    assert_eq!(born_by(&s, mother, child), Some(1895));
}

#[test]
fn parent_of_a_dead_person_needs_less_age() {
    let this_year: i64 = crate::edit::now_iso()[..4].parse().unwrap();
    let mut s = Store::in_memory().unwrap();
    // rodiči vychází nejméně 105 let
    let birth = (this_year - 93).to_string();
    let mut ask = |living: bool| {
        let mut data = person(Sex::Male, &[("birth", &birth)]);
        data.living = living;
        let id = s.create_person(&data).unwrap();
        s.relative_lived_long_ago(id, Relative::Parent, None)
            .unwrap()
    };
    assert!(ask(false));
    assert!(!ask(true));
}

fn named(sex: Sex, given: &str, events: &[(&str, &str)]) -> PersonData {
    let mut p = person(sex, events);
    p.names = vec![crate::model::Name {
        kind: crate::model::NameKind::Primary,
        given: given.into(),
        surname: "Testovací".into(),
        ..Default::default()
    }];
    p
}

/// Kdo je v kontrole celého rodokmenu jako „asi už nežije“ a proč.
fn suspects(s: &Store) -> Vec<(PersonId, String)> {
    s.check_tree()
        .unwrap()
        .into_iter()
        .filter(|i| i.kind == "living")
        .map(|i| (i.person.id, i.message))
        .collect()
}

#[test]
fn undated_ancestors_marked_living_are_found_and_fixed_in_one_step() {
    let mut s = Store::in_memory().unwrap();
    let mut data = named(Sex::Male, "Josef", &[("birth", "3.5.1871")]);
    data.living = false;
    let josef = s.create_person(&data).unwrap();
    let father = add(
        &mut s,
        josef,
        Relative::Parent,
        named(Sex::Male, "Jan", &[]),
    );
    let grandmother = add(
        &mut s,
        father,
        Relative::Parent,
        named(Sex::Female, "Eva", &[]),
    );
    let old = s
        .create_person(&named(Sex::Male, "Václav", &[("birth", "okolo 1820")]))
        .unwrap();
    let locked = add(
        &mut s,
        josef,
        Relative::Partner,
        named(Sex::Female, "Anna", &[]),
    );
    s.set_locked(locked, true).unwrap();

    let found = suspects(&s);
    let message = |id| {
        let hit = found.iter().find(|(p, _)| *p == id);
        hit.map(|(_, m)| m.as_str()).unwrap_or_default()
    };
    assert_eq!(found.len(), 4, "{found:?}");
    assert_eq!(
        message(father),
        "Označen jako žijící, ale syn Josef Testovací se narodil 1871."
    );
    assert_eq!(
        message(grandmother),
        "Označena jako žijící, ale vnuk Josef Testovací se narodil 1871."
    );
    assert!(message(old).contains("narodila se před více než 110 lety"));
    assert!(message(locked).contains(" Josef Testovací se narodil 1871."));

    let ids: Vec<_> = found.iter().map(|(p, _)| *p).collect();
    let report = s.mark_not_living(&ids).unwrap();
    assert_eq!((report.changed, report.skipped_locked), (3, 1));
    assert_eq!(suspects(&s).len(), 1);
    s.undo().unwrap();
    assert_eq!(suspects(&s).len(), 4);
}

#[test]
fn recent_or_unknown_people_stay_unsuspected() {
    let this_year: i64 = crate::edit::now_iso()[..4].parse().unwrap();
    let mut s = Store::in_memory().unwrap();
    let child = s
        .create_person(&named(
            Sex::Male,
            "Petr",
            &[("birth", &(this_year - 60).to_string())],
        ))
        .unwrap();
    add(
        &mut s,
        child,
        Relative::Parent,
        named(Sex::Male, "Jan", &[]),
    );
    s.create_person(&named(Sex::Female, "Eva", &[])).unwrap();
    // vlastní narození má přednost před daty příbuzných
    let old = s
        .create_person(&named(Sex::Male, "Karel", &[("birth", "1870")]))
        .unwrap();
    let recent = (this_year - 50).to_string();
    let wife = named(Sex::Female, "Marie", &[("birth", &recent)]);
    let wife = add(&mut s, old, Relative::Partner, wife);
    assert!(suspects(&s).iter().all(|(id, _)| *id == old));
    assert!(suspects(&s).iter().any(|(id, _)| *id == old));
    assert_ne!(wife, old);
}

#[test]
fn form_warns_by_relatives_and_by_unsaved_events() {
    let mut s = Store::in_memory().unwrap();
    let child = s
        .create_person(&named(Sex::Female, "Anna", &[("baptism", "okolo 1871")]))
        .unwrap();
    let mother = add(
        &mut s,
        child,
        Relative::Parent,
        named(Sex::Female, "Eva", &[]),
    );
    let check = |data: &PersonData| {
        let w = s.check_person(Some(mother), data, None).unwrap();
        w.into_iter().map(|w| w.message).collect::<Vec<_>>()
    };
    let mut data = named(Sex::Female, "Eva", &[]);
    assert_eq!(
        check(&data),
        ["Asi už nežije: označena jako žijící, ale dcera Anna Testovací byla pokřtěna okolo 1871."]
    );
    // dřívější vlastní událost je přednější důvod
    let with_home = named(Sex::Female, "Eva", &[("residence", "1840")]);
    assert_eq!(
        check(&with_home),
        ["Asi už nežije: označena jako žijící, ale má událost „Bydliště“ (1840)."]
    );
    data.living = false;
    assert!(check(&data).is_empty());
}

#[test]
fn adopted_child_says_nothing_about_age() {
    let mut s = Store::in_memory().unwrap();
    let child = s
        .create_person(&named(Sex::Male, "Josef", &[("birth", "1871")]))
        .unwrap();
    let father = add(
        &mut s,
        child,
        Relative::Parent,
        named(Sex::Male, "Jan", &[]),
    );
    s.conn
        .execute("UPDATE family_child SET relation = 'adopted'", [])
        .unwrap();
    assert!(suspects(&s).iter().all(|(id, _)| *id != father));
}
