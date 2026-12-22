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
    s.relative_born_by(anchor, relative, None, &CheckLimits::default())
        .unwrap()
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
    let by = s
        .relative_born_by(
            mother,
            Relative::Partner,
            Some(family),
            &CheckLimits::default(),
        )
        .unwrap();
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
